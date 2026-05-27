use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use care_core::{CareError, CareResult, CodecParams};
use futures::StreamExt;
use retina::client::{Demuxed, PlayOptions, Session, SessionOptions, SetupOptions, Transport};
use retina::codec::{CodecItem, ParametersRef, VideoParametersCodec};
use url::Url;

use crate::config::SourceConfig;
use crate::frame::H264FrameBuilder;

#[derive(Debug, Clone, Default)]
pub struct SourceStats {
    pub frames_received: u64,
    pub keyframes_received: u64,
    pub bytes_received: u64,
    pub packets_lost: u64,
    pub last_frame_interval_ms: f64,
}

/// RTSP video source that produces `Arc<Frame>` for zero-copy fan-out.
///
/// Each frame is self-describing: `FrameKind::H264Avcc` with complete
/// `FrameMeta` (PTS, wall clock, sequence, keyframe flag) and
/// `CodecParams` (SPS/PPS, resolution).
///
/// Frames are `Arc<Frame>` so multiple consumers (recorder, muxer, pipeline)
/// can share data via `Arc::clone()` without copying.
///
/// Created via [`RtspSource::connect`] which handles the full RTSP lifecycle:
/// DESCRIBE → SETUP → PLAY → DEMUX → wait for first keyframe.
pub struct RtspSource {
    demuxed: Demuxed,
    builder: H264FrameBuilder,
    config: SourceConfig,
    stats: SourceStats,
    last_frame_at: Option<Instant>,
    clock_rate: u32,
}

fn extract_sps_pps(params_ref: &ParametersRef<'_>) -> Option<(Bytes, Bytes)> {
    if let ParametersRef::Video(vp) = params_ref {
        let cparams = vp.codec_params();
        if let VideoParametersCodec::H264 { sps, pps } = cparams {
            return Some((sps.clone(), pps.clone()));
        }
    }
    None
}

impl RtspSource {
    pub async fn connect(config: SourceConfig) -> CareResult<Self> {
        let url = Url::parse(&config.url)
            .map_err(|e| CareError::Source(format!("invalid URL: {e}")))?;

        let mut session = Session::describe(url, SessionOptions::default())
            .await
            .map_err(|e| CareError::Source(format!("RTSP describe failed: {e}")))?;

        let stream_index = session
            .streams()
            .iter()
            .position(|s| {
                s.media().eq_ignore_ascii_case("video")
                    && s.encoding_name().eq_ignore_ascii_case("h264")
            })
            .ok_or_else(|| CareError::Source("no H.264 video track found".into()))?;

        let clock_rate = session.streams()[stream_index].clock_rate_hz();

        let mut builder = H264FrameBuilder::new();

        if let Some(params_ref) = session.streams()[stream_index].parameters()
            && let Some((sps, pps)) = extract_sps_pps(&params_ref) {
                builder
                    .update_params(&sps, &pps)
                    .map_err(|e| CareError::Source(format!("SPS/PPS parse error: {e}")))?;
            }

        session
            .setup(
                stream_index,
                SetupOptions::default().transport(Transport::default()),
            )
            .await
            .map_err(|e| CareError::Source(format!("RTSP SETUP failed: {e}")))?;

        let playing = session
            .play(PlayOptions::default())
            .await
            .map_err(|e| CareError::Source(format!("RTSP play failed: {e}")))?;

        let mut demuxed = playing
            .demuxed()
            .map_err(|e| CareError::Source(format!("demux failed: {e}")))?;

        let streams = demuxed.streams();
        if let Some(s) = streams.get(stream_index)
            && let Some(params_ref) = s.parameters()
                && let Some((sps, pps)) = extract_sps_pps(&params_ref) {
                    builder
                        .update_params(&sps, &pps)
                        .map_err(|e| CareError::Source(format!("SPS/PPS error: {e}")))?;
                }

        loop {
            let item = tokio::time::timeout(config.frame_timeout, demuxed.next())
                .await
                .map_err(|_| CareError::Source("timeout waiting for keyframe".into()))?
                .ok_or_else(|| CareError::Source("stream ended before keyframe".into()))?
                .map_err(|e| CareError::Source(format!("demux error: {e}")))?;

            if let CodecItem::VideoFrame(ref vf) = item
                && vf.is_random_access_point() {
                    break;
                }
        }

        Ok(Self {
            demuxed,
            builder,
            config,
            stats: SourceStats::default(),
            last_frame_at: None,
            clock_rate,
        })
    }

    pub async fn next_frame(&mut self) -> CareResult<Option<Arc<care_core::Frame>>> {
        let item = tokio::time::timeout(self.config.frame_timeout, self.demuxed.next())
            .await
            .map_err(|_| CareError::Source("frame timeout".into()))?
            .ok_or_else(|| CareError::Source("stream ended".into()))?
            .map_err(|e| CareError::Source(format!("demux error: {e}")))?;

        let vf = match item {
            CodecItem::VideoFrame(vf) => vf,
            CodecItem::Rtcp(_) => return Ok(None),
            _ => return Ok(None),
        };

        let now = Instant::now();
        if let Some(ref last) = self.last_frame_at {
            self.stats.last_frame_interval_ms =
                now.duration_since(*last).as_secs_f64() * 1000.0;
        }
        self.last_frame_at = Some(now);

        self.stats.frames_received += 1;
        self.stats.bytes_received += vf.data().len() as u64;

        if vf.is_random_access_point() {
            self.stats.keyframes_received += 1;
        }

        self.stats.packets_lost += vf.loss() as u64;

        if vf.has_new_parameters() {
            let streams = self.demuxed.streams();
            if let Some(s) = streams.first()
                && let Some(params_ref) = s.parameters()
                    && let Some((sps, pps)) = extract_sps_pps(&params_ref) {
                        self.builder
                            .update_params(&sps, &pps)
                            .map_err(|e| {
                                CareError::Source(format!("SPS/PPS update error: {e}"))
                            })?;
                    }
        }

        let ts = vf.timestamp();
        let pts_us = if self.clock_rate > 0 {
            (ts.timestamp() as i64 * 1_000_000) / self.clock_rate as i64
        } else {
            ts.timestamp() as i64
        };
        let wall_st: SystemTime = vf.start_ctx().received_wall().into();
        let wall_ns = wall_st
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;

        let frame = self.builder.build_from_avcc(
            Bytes::copy_from_slice(vf.data()),
            pts_us,
            pts_us,
            vf.is_random_access_point(),
            wall_ns,
        );

        Ok(Some(frame))
    }

    pub fn codec_params(&self) -> Option<&CodecParams> {
        self.builder.codec_params()
    }

    pub fn stats(&self) -> &SourceStats {
        &self.stats
    }
}
