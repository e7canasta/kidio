use care_events::EventBus;
use care_events::FrameEvent;
use care_events::HealthEvent;
use std::time::SystemTime;

#[test]
fn test_event_bus_create() {
    let bus = EventBus::new(16);
    // Creating subscribers and publishers should not panic
    let _fp = bus.frame_publisher();
    let _hp = bus.health_publisher();
    let _ip = bus.inference_publisher();
    let _fr = bus.subscribe_frames();
    let _hr = bus.subscribe_health();
    let _ir = bus.subscribe_inference();
}

#[test]
fn test_frame_event_roundtrip() {
    let bus = EventBus::new(4);
    let pubber = bus.frame_publisher();
    let mut sub = bus.subscribe_frames();

    let event = FrameEvent {
        stream_id: "cam-01".into(),
        seq: 42,
        pts_us: 0,
        wall_clock_ns: 123456789,
        is_keyframe: true,
        size_bytes: 1500,
        mode: "passthrough".into(),
    };

    pubber.send(event.clone()).expect("send should succeed");
    let received = sub.try_recv().expect("subscriber should receive");
    assert_eq!(received.stream_id, "cam-01");
    assert_eq!(received.seq, 42);
    assert!(received.is_keyframe);
    assert_eq!(received.size_bytes, 1500);
}

#[test]
fn test_health_event_roundtrip() {
    let bus = EventBus::new(4);
    let pubber = bus.health_publisher();
    let mut sub = bus.subscribe_health();

    let event = HealthEvent {
        stream_id: "cam-01".into(),
        fps: 30.0,
        frames_total: 1000,
        source_connected: true,
        uptime_secs: 60,
    };

    pubber.send(event.clone()).expect("send should succeed");
    let received = sub.try_recv().expect("subscriber should receive");
    assert_eq!(received.stream_id, "cam-01");
    assert_eq!(received.fps, 30.0);
    assert_eq!(received.frames_total, 1000);
    assert!(received.source_connected);
}

#[test]
fn test_event_json_serialization() {
    let event = FrameEvent {
        stream_id: "cam-01".into(),
        seq: 7,
        pts_us: 33000,
        wall_clock_ns: SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64,
        is_keyframe: false,
        size_bytes: 2048,
        mode: "passthrough".into(),
    };

    let json = serde_json::to_string(&event).expect("serialize should succeed");
    let parsed: FrameEvent =
        serde_json::from_str(&json).expect("deserialize should succeed");
    assert_eq!(parsed.stream_id, event.stream_id);
    assert_eq!(parsed.seq, event.seq);
    assert_eq!(parsed.pts_us, event.pts_us);
    assert_eq!(parsed.is_keyframe, event.is_keyframe);
    assert_eq!(parsed.size_bytes, event.size_bytes);
}

#[test]
fn test_multiple_subscribers() {
    let bus = EventBus::new(4);
    let pubber = bus.frame_publisher();
    let mut sub1 = bus.subscribe_frames();
    let mut sub2 = bus.subscribe_frames();
    let mut sub3 = bus.subscribe_frames();

    let event = FrameEvent {
        stream_id: "multi".into(),
        seq: 1,
        pts_us: 0,
        wall_clock_ns: 0,
        is_keyframe: true,
        size_bytes: 100,
        mode: "passthrough".into(),
    };

    let sent_count = pubber.send(event).expect("send should succeed");
    assert_eq!(sent_count, 3, "should notify 3 subscribers");

    let r1 = sub1.try_recv().expect("sub1 should receive");
    let r2 = sub2.try_recv().expect("sub2 should receive");
    let r3 = sub3.try_recv().expect("sub3 should receive");

    assert_eq!(r1.stream_id, "multi");
    assert_eq!(r2.stream_id, "multi");
    assert_eq!(r3.stream_id, "multi");
}
