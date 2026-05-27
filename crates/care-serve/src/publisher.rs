use bytes::BytesMut;
use care_core::CareResult;
use streamhub::define::FrameData;

type FrameDataSender = streamhub::define::FrameDataSender;

/// Publishes raw FLV byte buffers to xiu's StreamsHub.
///
/// The bytes must be a complete FLV tag (header + data + PreviousTagSize).
#[derive(Debug, Clone)]
pub struct StreamPublisher {
    sender: FrameDataSender,
}

impl StreamPublisher {
    pub(crate) fn new(sender: FrameDataSender) -> Self {
        Self { sender }
    }

    /// Publish a single buffer of FLV bytes as a Video frame.
    ///
    /// The `timestamp_ms` is the presentation timestamp in milliseconds
    /// from the stream start.
    pub async fn publish(&self, data: &[u8], timestamp_ms: u32) -> CareResult<()> {
        let frame = FrameData::Video {
            timestamp: timestamp_ms,
            data: BytesMut::from(data),
        };
        self.sender
            .send(frame)
            .map_err(|e| care_core::CareError::Serve(format!("publish send failed: {e}")))?;
        Ok(())
    }

    /// Publish multiple FLV buffers in sequence.
    pub async fn publish_all(&self, tags: &[(Vec<u8>, u32)]) -> CareResult<()> {
        for (data, ts) in tags {
            self.publish(data, *ts).await?;
        }
        Ok(())
    }
}
