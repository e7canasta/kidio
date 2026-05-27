use tokio::sync::broadcast;

use crate::events::frame::FrameEvent;
use crate::events::health::HealthEvent;
use crate::events::inference::InferenceEvent;

/// In-process event bus backed by `tokio::sync::broadcast`.
///
/// Each event type has its own channel. Publishers and subscribers are
/// obtained from the bus and can be used concurrently across tokio tasks.
pub struct EventBus {
    frame_tx: broadcast::Sender<FrameEvent>,
    health_tx: broadcast::Sender<HealthEvent>,
    inference_tx: broadcast::Sender<InferenceEvent>,
}

impl EventBus {
    pub fn new(capacity: usize) -> Self {
        let (frame_tx, _) = broadcast::channel(capacity);
        let (health_tx, _) = broadcast::channel(capacity);
        let (inference_tx, _) = broadcast::channel(capacity);
        Self {
            frame_tx,
            health_tx,
            inference_tx,
        }
    }

    pub fn frame_publisher(&self) -> FramePublisher {
        FramePublisher {
            tx: self.frame_tx.clone(),
        }
    }

    pub fn health_publisher(&self) -> HealthPublisher {
        HealthPublisher {
            tx: self.health_tx.clone(),
        }
    }

    pub fn inference_publisher(&self) -> InferencePublisher {
        InferencePublisher {
            tx: self.inference_tx.clone(),
        }
    }

    pub fn subscribe_frames(&self) -> broadcast::Receiver<FrameEvent> {
        self.frame_tx.subscribe()
    }

    pub fn subscribe_health(&self) -> broadcast::Receiver<HealthEvent> {
        self.health_tx.subscribe()
    }

    pub fn subscribe_inference(&self) -> broadcast::Receiver<InferenceEvent> {
        self.inference_tx.subscribe()
    }
}

#[derive(Debug, Clone)]
pub struct FramePublisher {
    tx: broadcast::Sender<FrameEvent>,
}

impl FramePublisher {
    pub fn send(
        &self,
        event: FrameEvent,
    ) -> Result<usize, broadcast::error::SendError<FrameEvent>> {
        self.tx.send(event)
    }
}

#[derive(Debug, Clone)]
pub struct HealthPublisher {
    tx: broadcast::Sender<HealthEvent>,
}

impl HealthPublisher {
    pub fn send(
        &self,
        event: HealthEvent,
    ) -> Result<usize, broadcast::error::SendError<HealthEvent>> {
        self.tx.send(event)
    }
}

#[derive(Debug, Clone)]
pub struct InferencePublisher {
    tx: broadcast::Sender<InferenceEvent>,
}

impl InferencePublisher {
    pub fn send(
        &self,
        event: InferenceEvent,
    ) -> Result<usize, broadcast::error::SendError<InferenceEvent>> {
        self.tx.send(event)
    }
}
