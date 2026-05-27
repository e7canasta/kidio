use std::sync::Arc;

use care_core::{CodecParams, Frame, FrameMeta};
use care_mux::build_flv_tags;
use care_record::{Recorder, SegmentReader};
use care_source::H264FrameBuilder;

fn sample_sps_pps() -> CodecParams {
    let sps = hex_literal::hex!("67 42 00 1E 8C 8D 40 50 1E 0F 00 5D CA 80");
    let pps = hex_literal::hex!("68 CE 3C 80");
    CodecParams::from_sps_pps(&sps[..], &pps[..]).unwrap()
}

fn make_annexb_keyframe() -> Vec<u8> {
    let sps = hex_literal::hex!("67 42 00 1E 8C 8D 40 50 1E 0F 00 5D CA 80");
    let pps = hex_literal::hex!("68 CE 3C 80");
    let idr = hex_literal::hex!("65 B8 00 00 03 A0 08");
    let mut data = Vec::new();
    data.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
    data.extend_from_slice(&sps);
    data.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
    data.extend_from_slice(&pps);
    data.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
    data.extend_from_slice(&idr);
    data
}

fn make_avcc_data() -> Vec<u8> {
    let nals = hex_literal::hex!("65 B8 00 00 03 A0 08");
    let len = nals.len() as u32;
    let mut data = Vec::new();
    data.extend_from_slice(&len.to_be_bytes());
    data.extend_from_slice(&nals);
    data
}

fn make_frame_avcc(
    params: &CodecParams,
    seq: u64,
    pts: i64,
    is_keyframe: bool,
    has_new_params: bool,
) -> Arc<Frame> {
    let mut builder = H264FrameBuilder::new();
    let sps = hex_literal::hex!("67 42 00 1E 8C 8D 40 50 1E 0F 00 5D CA 80");
    let pps = hex_literal::hex!("68 CE 3C 80");
    builder.update_params(&sps, &pps).unwrap();

    let data = if is_keyframe {
        make_avcc_data()
    } else {
        let nals = vec![0x41, 0x9A, 0x00, 0x00, 0x03, 0xA0, 0x08];
        let mut d = Vec::new();
        d.extend_from_slice(&(nals.len() as u32).to_be_bytes());
        d.extend_from_slice(&nals);
        d
    };

    Arc::new(Frame::from_h264_avcc(
        data,
        FrameMeta {
            pts,
            dts: pts,
            is_keyframe,
            wall_clock_ns: 0,
            sequence: seq,
            has_new_params,
            source_latency_us: 0,
        },
        Some(params.clone()),
    ))
}

#[test]
fn test_integration_source_to_mux_nals_intact() {
    let params = sample_sps_pps();

    let frame = make_frame_avcc(&params, 0, 0, true, false);

    let tags = build_flv_tags(&frame, false).unwrap();
    assert_eq!(tags.len(), 1);

    let tag = &tags[0];
    assert!(tag.is_keyframe);
    assert!(!tag.is_sequence_header);

    assert_eq!(tag.data[0], 0x17);
    assert_eq!(tag.data[1], 0x01);

    let nals_in_tag = &tag.data[5..];
    let len1 = u32::from_be_bytes([nals_in_tag[0], nals_in_tag[1], nals_in_tag[2], nals_in_tag[3]]) as usize;
    assert!(len1 > 0);
    assert_eq!(nals_in_tag[4], 0x65);
}

#[test]
fn test_integration_source_to_mux_annexb_conversion() {
    let params = sample_sps_pps();
    let annexb = make_annexb_keyframe();

    let frame = Frame::from_h264_annexb(
        annexb.clone(),
        FrameMeta {
            pts: 0,
            dts: 0,
            is_keyframe: true,
            wall_clock_ns: 0,
            sequence: 0,
            has_new_params: false,
            source_latency_us: 0,
        },
        Some(params.clone()),
    );

    let tags = build_flv_tags(&frame, false).unwrap();
    let tag = &tags[0];

    let nals_in_tag = &tag.data[5..];
    let len1 = u32::from_be_bytes([nals_in_tag[0], nals_in_tag[1], nals_in_tag[2], nals_in_tag[3]]) as usize;

    assert_eq!(&nals_in_tag[4..4 + len1], &annexb[4..4 + len1]);
}

#[test]
fn test_integration_source_to_mux_with_seq_header() {
    let params = sample_sps_pps();

    let frame = make_frame_avcc(&params, 0, 0, true, true);

    let tags = build_flv_tags(&frame, true).unwrap();
    assert_eq!(tags.len(), 2);

    let seq_tag = &tags[0];
    assert!(seq_tag.is_sequence_header);
    assert_eq!(seq_tag.data[0], 0x17);
    assert_eq!(seq_tag.data[1], 0x00);

    let video_tag = &tags[1];
    assert!(!video_tag.is_sequence_header);
    assert!(video_tag.is_keyframe);
    assert_eq!(video_tag.data[1], 0x01);
}

#[tokio::test]
async fn test_integration_source_to_record_byte_identical() {
    let tmp = tempfile::TempDir::new().unwrap();
    let params = sample_sps_pps();
    let stream_id = "int_test_record";

    let original_frame = make_frame_avcc(&params, 0, 0, true, true);
    let original_annexb = original_frame.to_annexb().unwrap().into_owned();

    {
        let mut recorder = Recorder::new(tmp.path().to_path_buf(), stream_id)
            .await
            .unwrap();
        recorder.record(&original_frame).await.unwrap();
    }

    let segments = {
        let recorder = Recorder::new(tmp.path().to_path_buf(), stream_id)
            .await
            .unwrap();
        recorder.list_segments().await.unwrap()
    };

    assert!(!segments.is_empty());
    let seg = &segments[0];
    let idx_path = seg.path.with_extension("idx");
    let mut reader = SegmentReader::open(seg.path.clone(), idx_path).unwrap();

    let read_frame = reader.read_frame(0).unwrap().unwrap();

    assert!(read_frame.meta.is_keyframe);
    assert!(read_frame.size_bytes() > 0);

    let read_annexb = read_frame.to_annexb().unwrap();
    assert_eq!(&read_annexb[..], &original_annexb[..]);
}

#[tokio::test]
async fn test_integration_source_to_mux_and_record_simultaneous() {
    let tmp = tempfile::TempDir::new().unwrap();
    let params = sample_sps_pps();
    let stream_id = "int_test_fanout";

    let frame = make_frame_avcc(&params, 0, 0, true, true);

    {
        let mut recorder = Recorder::new(tmp.path().to_path_buf(), stream_id)
            .await
            .unwrap();
        recorder.record(&frame).await.unwrap();
    }

    let tags = build_flv_tags(&frame, false).unwrap();
    assert_eq!(tags.len(), 1);
    assert!(tags[0].is_keyframe);

    let segments = {
        let recorder = Recorder::new(tmp.path().to_path_buf(), stream_id)
            .await
            .unwrap();
        recorder.list_segments().await.unwrap()
    };
    assert!(!segments.is_empty());

    let seg = &segments[0];
    let idx_path = seg.path.with_extension("idx");
    let mut reader = SegmentReader::open(seg.path.clone(), idx_path).unwrap();
    let read_frame = reader.read_frame(0).unwrap().unwrap();
    assert!(read_frame.meta.is_keyframe);
}

#[test]
fn test_integration_arc_fanout() {
    let params = sample_sps_pps();
    let frame = make_frame_avcc(&params, 0, 0, true, false);

    let clone1 = frame.clone();
    let clone2 = frame.clone();
    let clone3 = frame.clone();

    assert_eq!(Arc::strong_count(&frame), 4);

    let tags1 = build_flv_tags(&clone1, false).unwrap();
    let tags2 = build_flv_tags(&clone2, false).unwrap();
    let tags3 = build_flv_tags(&clone3, false).unwrap();

    assert_eq!(tags1[0].data, tags2[0].data);
    assert_eq!(tags2[0].data, tags3[0].data);
}
