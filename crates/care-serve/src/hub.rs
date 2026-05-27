use std::sync::Arc;

use async_trait::async_trait;
use rtmp::rtmp::RtmpServer;
use streamhub::{
    define::{
        DataSender, InformationSender, NotifyInfo, PubDataType, PublishType,
        PublisherInfo, StreamHubEvent, StreamHubEventSender,
        SubscribeType, TStreamHandler,
    },
    errors::StreamHubError,
    statistics::StatisticsStream,
    stream::StreamIdentifier,
    utils::RandomDigitCount,
    StreamsHub,
};
use tokio::sync::{mpsc, oneshot};
use xrtsp::rtsp::RtspServer;

use crate::config::ServerConfig;
use crate::publisher::StreamPublisher;

struct CareStreamHandler;

#[async_trait]
impl TStreamHandler for CareStreamHandler {
    async fn send_prior_data(
        &self,
        _sender: DataSender,
        _sub_type: SubscribeType,
    ) -> Result<(), StreamHubError> {
        Ok(())
    }

    async fn get_statistic_data(&self) -> Option<StatisticsStream> {
        None
    }

    async fn send_information(&self, _sender: InformationSender) {}
}

/// Embedded streaming hub that wraps xiu's StreamsHub + RTSP/RTMP servers.
pub struct ServeHub {
    event_producer: StreamHubEventSender,
}

impl ServeHub {
    /// Creates the xiu StreamsHub, spawns RTSP and RTMP servers, and
    /// starts the hub event loop in a background tokio task.
    ///
    /// The returned `ServeHub` can create publishers for individual streams.
    pub async fn start(config: ServerConfig) -> Result<Self, ServeHubError> {
        let (event_producer, event_consumer) = mpsc::unbounded_channel::<StreamHubEvent>();

        let mut hub = StreamsHub::new(None, event_producer.clone(), event_consumer);

        if config.rtmp_port > 0 {
            let address = format!("0.0.0.0:{}", config.rtmp_port);
            let mut rtmp_server =
                RtmpServer::new(address, hub.get_hub_event_sender(), 1, None);
            tokio::spawn(async move {
                if let Err(err) = rtmp_server.run().await {
                    log::error!("RTMP server error: {err}");
                }
            });
        }

        if config.rtsp_port > 0 {
            let address = format!("0.0.0.0:{}", config.rtsp_port);
            let mut rtsp_server =
                RtspServer::new(address, hub.get_hub_event_sender(), None);
            tokio::spawn(async move {
                if let Err(err) = rtsp_server.run().await {
                    log::error!("RTSP server error: {err}");
                }
            });
        }

        tokio::spawn(async move {
            hub.run().await;
            log::info!("StreamsHub event loop ended");
        });

        Ok(Self { event_producer })
    }

    /// Register a publisher for an RTSP stream at `config.rtsp_path`.
    ///
    /// Returns a `StreamPublisher` that can be used to publish FLV byte
    /// buffers to the hub. The publisher remains active until dropped.
    pub async fn publisher(&self, config: &ServerConfig) -> Result<StreamPublisher, ServeHubError> {
        let identifier = StreamIdentifier::Rtsp {
            stream_path: config.rtsp_path.clone(),
        };

        let (result_sender, result_receiver) = oneshot::channel();

        let info = PublisherInfo {
            id: streamhub::utils::Uuid::new(RandomDigitCount::Four),
            pub_type: PublishType::RtspPush,
            pub_data_type: PubDataType::Frame,
            notify_info: NotifyInfo {
                request_url: String::new(),
                remote_addr: String::new(),
            },
        };

        let event = StreamHubEvent::Publish {
            identifier,
            info,
            result_sender,
            stream_handler: Arc::new(CareStreamHandler),
        };

        self.event_producer
            .send(event)
            .map_err(|_| ServeHubError::HubDisconnected)?;

        let result = result_receiver
            .await
            .map_err(|_| ServeHubError::HubDisconnected)?
            .map_err(|e| ServeHubError::PublishFailed(e.to_string()))?;

        let frame_sender = result
            .0
            .ok_or_else(|| ServeHubError::PublishFailed("no frame sender returned".into()))?;

        Ok(StreamPublisher::new(frame_sender))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ServeHubError {
    #[error("stream hub disconnected")]
    HubDisconnected,
    #[error("publish failed: {0}")]
    PublishFailed(String),
}
