use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use care_core::config::{StreamConfig, StreamMode};
use care_core::Frame;
use care_events::{EventBus, FrameEvent, HealthEvent};
use care_mux::build_flv_tags;
use care_record::Recorder;
use care_serve::{ServeHub, ServerConfig};
use care_source::{RtspSource, SourceConfig};
use tokio::sync::mpsc;

use crate::signal;

const CHANNEL_BUF: usize = 2;
const HEALTH_INTERVAL_SECS: u64 = 5;

pub struct Engine {
    pub stream_config: StreamConfig,
    pub no_serve: bool,
    pub recordings_dir: PathBuf,
}

impl Engine {
    pub async fn run(self) -> anyhow::Result<()> {
        let source_config = SourceConfig {
            url: self.stream_config.url.clone(),
            connect_timeout: std::time::Duration::from_secs(10),
            frame_timeout: std::time::Duration::from_secs(5),
        };

        let source = RtspSource::connect(source_config).await?;
        tracing::info!("RTSP source connected: {}", self.stream_config.url);

        let recorder = Recorder::new(self.recordings_dir.clone(), &self.stream_config.stream_id)
            .await?;
        tracing::info!(
            "Recorder initialized: {}/{}",
            self.recordings_dir.display(),
            self.stream_config.stream_id
        );

        let (source_tx, source_rx) = mpsc::channel::<Arc<Frame>>(CHANNEL_BUF);
        let (mux_tx, mut mux_rx) = mpsc::channel::<Vec<Vec<u8>>>(CHANNEL_BUF);

        let event_bus = EventBus::new(32);
        let frame_pub = event_bus.frame_publisher();
        let health_pub = event_bus.health_publisher();

        let serve = if !self.no_serve {
            let serve_config = ServerConfig {
                rtmp_port: self.stream_config.serve.rtmp_port,
                rtsp_port: self.stream_config.serve.rtsp_port,
                rtsp_path: self.stream_config.serve.rtsp_path.clone(),
            };
            let hub = ServeHub::start(serve_config.clone()).await?;
            let publisher = hub.publisher(&serve_config).await?;
            tracing::info!(
                "Serve ready: RTSP rtsp://localhost:{}{}, RTMP rtmp://localhost:{}/live/care",
                serve_config.rtsp_port,
                serve_config.rtsp_path,
                serve_config.rtmp_port
            );
            Some(publisher)
        } else {
            None
        };

        let stream_id = self.stream_config.stream_id.clone();
        let mode = match self.stream_config.mode {
            StreamMode::Passthrough => "passthrough",
            StreamMode::Processing => "processing",
        }
        .to_string();

        let fan_out_stream_id = stream_id.clone();
        let fan_out_mode = mode.clone();
        let fan_out_frame_pub = frame_pub.clone();
        let fan_out_task = {
            let mut source = source;
            let mut recorder = recorder;
            let source_tx = source_tx;
            tokio::spawn(async move {
                let mut seq: u64 = 0;
                loop {
                    match source.next_frame().await {
                        Ok(Some(frame)) => {
                            let seq_num = seq;
                            seq += 1;

                            let event = FrameEvent {
                                stream_id: fan_out_stream_id.clone(),
                                seq: seq_num,
                                pts_us: frame.meta.pts,
                                wall_clock_ns: frame.meta.wall_clock_ns,
                                is_keyframe: frame.meta.is_keyframe,
                                size_bytes: frame.data.len(),
                                mode: fan_out_mode.clone(),
                            };
                            let _ = fan_out_frame_pub.send(event);

                            if let Err(e) = recorder.record(&frame).await {
                                tracing::error!("Recorder error: {e}");
                            }

                            if source_tx.send(frame).await.is_err() {
                                tracing::info!("Muxer task ended, source fan-out stopping");
                                break;
                            }
                        }
                        Ok(None) => continue,
                        Err(e) => {
                            tracing::error!("Source error: {e}");
                            break;
                        }
                    }
                }
            })
        };

        let no_serve_inner = self.no_serve;
        let mux_task = tokio::spawn(async move {
            let mut source_rx = source_rx;
            let mut seq_sent = false;
            loop {
                match source_rx.recv().await {
                    Some(frame) => {
                        let include_seq = !seq_sent || frame.meta.has_new_params;
                        match build_flv_tags(&frame, include_seq) {
                            Ok(tags) => {
                                if include_seq {
                                    seq_sent = true;
                                }
                                let bufs: Vec<Vec<u8>> = tags
                                    .iter()
                                    .map(|t| t.to_bytes().to_vec())
                                    .collect();
                                if mux_tx.send(bufs).await.is_err() {
                                    tracing::info!("Serve task ended, muxer stopping");
                                    break;
                                }
                            }
                            Err(e) => {
                                tracing::error!("Muxer error: {e}");
                            }
                        }
                    }
                    None => {
                        tracing::info!("Source channel closed, muxer stopping");
                        break;
                    }
                }
            }
        });

        let start = Instant::now();
        let serve_stream_id = stream_id.clone();
        let serve_task = tokio::spawn(async move {
            if no_serve_inner {
                tracing::info!("Serve disabled (--no-serve), waiting for shutdown");
                signal::shutdown_signal().await;
                return;
            }

            let serve = serve.expect("serve must be Some when no_serve is false");
            let mut health_interval = tokio::time::interval(
                std::time::Duration::from_secs(HEALTH_INTERVAL_SECS),
            );
            let mut frames_total: u64 = 0;
            let mut last_frames: u64 = 0;
            let mut last_health_tick = Instant::now();
            let mut current_fps = 0.0f64;

            loop {
                tokio::select! {
                    maybe_bufs = mux_rx.recv() => {
                        match maybe_bufs {
                            Some(bufs) => {
                                frames_total += 1;
                                for buf in &bufs {
                                    if let Err(e) = serve.publish(buf, 0).await {
                                        tracing::error!("Serve publish error: {e}");
                                    }
                                }
                            }
                            None => {
                                tracing::info!("Muxer channel closed, serve stopping");
                                break;
                            }
                        }
                    }
                    _ = health_interval.tick() => {
                        let elapsed = last_health_tick.elapsed().as_secs_f64();
                        if elapsed > 0.0 {
                            current_fps = (frames_total - last_frames) as f64 / elapsed;
                        }
                        last_frames = frames_total;
                        last_health_tick = Instant::now();

                        let event = HealthEvent {
                            stream_id: serve_stream_id.clone(),
                            fps: current_fps,
                            frames_total,
                            source_connected: true,
                            uptime_secs: start.elapsed().as_secs(),
                        };
                        let _ = health_pub.send(event);
                    }
                    () = signal::shutdown_signal() => {
                        tracing::info!("Shutting down gracefully...");
                        break;
                    }
                }
            }
        });

        let _ = serve_task.await;
        fan_out_task.abort();
        mux_task.abort();

        tracing::info!("Engine shutdown complete");
        Ok(())
    }
}
