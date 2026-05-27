use care_serve::{ServerConfig, ServeHub};

#[test]
fn test_server_config_defaults() {
    let cfg = ServerConfig::default();
    assert_eq!(cfg.rtmp_port, 1935);
    assert_eq!(cfg.rtsp_port, 8554);
    assert_eq!(cfg.rtsp_path, "/care");
}

#[test]
fn test_server_config_custom() {
    let cfg = ServerConfig {
        rtmp_port: 0,
        rtsp_port: 0,
        rtsp_path: "/test".into(),
    };
    assert_eq!(cfg.rtmp_port, 0);
    assert_eq!(cfg.rtsp_port, 0);
    assert_eq!(cfg.rtsp_path, "/test");
}

#[tokio::test]
async fn test_hub_start_and_publish() {
    // Use non-standard ports to avoid conflicts
    let config = ServerConfig {
        rtmp_port: 19350,
        rtsp_port: 8550,
        rtsp_path: "/care".into(),
    };

    let hub = ServeHub::start(config.clone())
        .await
        .expect("hub should start");

    let publisher = hub
        .publisher(&config)
        .await
        .expect("publisher should be created");

    // Publish a synthetic FLV tag (minimal video tag)
    let flv_tag = vec![0x17, 0x01, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00];
    publisher
        .publish(&flv_tag, 0)
        .await
        .expect("publish should not fail");
}

#[tokio::test]
async fn test_hub_publish_no_rtmp() {
    let config = ServerConfig {
        rtmp_port: 0,
        rtsp_port: 8580,
        rtsp_path: "/notest".into(),
    };

    let hub = ServeHub::start(config.clone())
        .await
        .expect("hub should start");

    let publisher = hub
        .publisher(&config)
        .await
        .expect("publisher should be created");

    publisher.publish(&[0x17, 0x00, 0x00, 0x00], 100)
        .await
        .expect("publish should not fail");
}
