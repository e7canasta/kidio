use bytes::Bytes;

use care_core::{CareError, CareResult, Frame};

use crate::tag::FlvTag;

/// Builds FLV video tags from a compressed H.264 Frame.
///
/// Returns one or two [`FlvTag`]s suitable for writing to an FLV stream:
/// - If `include_seq_header` is true and the frame has `CodecParams`,
///   returns two tags: a sequence header tag (AVCDecoderConfigurationRecord)
///   followed by the video data tag.
/// - Otherwise returns a single video data tag.
///
/// The frame's H.264 data is automatically converted to AVCC format
/// (4-byte NAL length prefix) regardless of whether the input is
/// AnnexB, AVCC, or raw NALs.
///
/// Tags carry correct `previous_tag_size` values for protocol-compliant
/// FLV streaming.
///
/// # Errors
/// Returns `CareError::Mux` if the frame is not a compressed H.264 frame.
pub fn build_flv_tags(
    frame: &Frame,
    include_seq_header: bool,
) -> CareResult<Vec<FlvTag>> {
    if !frame.is_compressed() {
        return Err(CareError::Mux(
            "cannot build FLV tags from raw frame".into(),
        ));
    }

    let avcc_data = frame.to_avcc().map_err(|e| {
        CareError::Mux(format!("failed to convert frame to AVCC: {e}"))
    })?;

    let timestamp_ms = frame.meta.pts.max(0) as u64 / 1000;
    let clamped_ms = if timestamp_ms > 0xFFFFFFFF {
        0xFFFFFFFF
    } else {
        timestamp_ms as u32
    };

    let mut tags = Vec::with_capacity(2);
    let mut prev_data_len: u32 = 0;

    if include_seq_header
        && let Some(ref params) = frame.codec_params {
            let seq_data = build_video_tag_data(params, &[], true, frame.meta.is_keyframe);
            let seq_tag = FlvTag {
                previous_tag_size: FlvTag::calc_previous_tag_size(prev_data_len),
                data: Bytes::from(seq_data),
                timestamp_ms: clamped_ms,
                is_sequence_header: true,
                is_keyframe: false,
            };
            prev_data_len = seq_tag.data.len() as u32;
            tags.push(seq_tag);
        }

    let video_data = build_video_tag_data_from_avcc(&avcc_data, false, frame.meta.is_keyframe);
    let video_tag = FlvTag {
        previous_tag_size: FlvTag::calc_previous_tag_size(prev_data_len),
        data: Bytes::from(video_data),
        timestamp_ms: clamped_ms,
        is_sequence_header: false,
        is_keyframe: frame.meta.is_keyframe,
    };
    tags.push(video_tag);

    Ok(tags)
}

fn build_video_tag_data(
    params: &care_core::CodecParams,
    _nals: &[u8],
    is_seq_header: bool,
    is_keyframe: bool,
) -> Vec<u8> {
    let frame_type = if is_keyframe { 1u8 } else { 2u8 };
    let codec_id = 7u8;
    let first_byte = (frame_type << 4) | codec_id;

    if is_seq_header {
        let avcc = crate::avcc::build_avcc_record(params);
        let mut buf = Vec::with_capacity(5 + avcc.len());
        buf.push(first_byte);
        buf.push(0x00);
        buf.extend_from_slice(&[0x00, 0x00, 0x00]);
        buf.extend_from_slice(&avcc);
        buf
    } else {
        let mut buf = Vec::with_capacity(5 + _nals.len());
        buf.push(first_byte);
        buf.push(0x01);
        buf.extend_from_slice(&[0x00, 0x00, 0x00]);
        buf.extend_from_slice(_nals);
        buf
    }
}

fn build_video_tag_data_from_avcc(
    avcc_data: &[u8],
    is_seq_header: bool,
    is_keyframe: bool,
) -> Vec<u8> {
    let frame_type = if is_keyframe { 1u8 } else { 2u8 };
    let codec_id = 7u8;
    let first_byte = (frame_type << 4) | codec_id;

    let avc_packet_type = if is_seq_header { 0x00u8 } else { 0x01u8 };

    let mut buf = Vec::with_capacity(5 + avcc_data.len());
    buf.push(first_byte);
    buf.push(avc_packet_type);
    buf.extend_from_slice(&[0x00, 0x00, 0x00]);
    buf.extend_from_slice(avcc_data);
    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    use care_core::{Frame, FrameMeta};

    fn make_meta(is_keyframe: bool, seq: u64, pts: i64, has_new_params: bool) -> FrameMeta {
        FrameMeta {
            pts,
            dts: pts,
            is_keyframe,
            wall_clock_ns: 0,
            sequence: seq,
            has_new_params,
            source_latency_us: 0,
        }
    }

    fn sample_sps_pps() -> care_core::CodecParams {
        let sps = hex_literal::hex!("67 42 00 1E 8C 8D 40 50 1E 0F 00 5D CA 80");
        let pps = hex_literal::hex!("68 CE 3C 80");
        care_core::CodecParams::from_sps_pps(&sps[..], &pps[..]).unwrap()
    }

    fn annexb_keyframe_data() -> Vec<u8> {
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

    #[test]
    fn test_build_flv_tags_with_seq_header() {
        let params = sample_sps_pps();
        let data = vec![0x00, 0x00, 0x00, 0x03, 0x65, 0xAA, 0xBB];
        let meta = make_meta(true, 0, 0, true);
        let frame = Frame::from_h264_avcc(data, meta, Some(params));

        let tags = build_flv_tags(&frame, true).unwrap();
        assert_eq!(tags.len(), 2);
        assert!(tags[0].is_sequence_header);
        assert!(!tags[1].is_sequence_header);
        assert!(tags[1].is_keyframe);
    }

    #[test]
    fn test_build_flv_tags_without_seq_header() {
        let params = sample_sps_pps();
        let data = vec![0x00, 0x00, 0x00, 0x03, 0x65, 0xAA, 0xBB];
        let meta = make_meta(true, 0, 0, false);
        let frame = Frame::from_h264_avcc(data, meta, Some(params));

        let tags = build_flv_tags(&frame, false).unwrap();
        assert_eq!(tags.len(), 1);
        assert!(!tags[0].is_sequence_header);
    }

    #[test]
    fn test_build_flv_tags_keyframe() {
        let params = sample_sps_pps();
        let data = vec![0x00, 0x00, 0x00, 0x03, 0x65, 0xAA, 0xBB];
        let meta = make_meta(true, 0, 0, true);
        let frame = Frame::from_h264_avcc(data, meta, Some(params));

        let tags = build_flv_tags(&frame, true).unwrap();
        assert!(tags[1].is_keyframe);

        let first_byte = tags[1].data[0];
        assert_eq!(first_byte, 0x17);
    }

    #[test]
    fn test_build_flv_tags_non_keyframe() {
        let params = sample_sps_pps();
        let data = vec![0x00, 0x00, 0x00, 0x03, 0x41, 0xAA, 0xBB];
        let meta = make_meta(false, 1, 0, false);
        let frame = Frame::from_h264_avcc(data, meta, Some(params));

        let tags = build_flv_tags(&frame, false).unwrap();
        assert!(!tags[0].is_keyframe);
        let first_byte = tags[0].data[0];
        assert_eq!(first_byte, 0x27);
    }

    #[test]
    fn test_flv_tag_to_bytes() {
        let data = Bytes::from(vec![0x17, 0x01, 0x00, 0x00, 0x00, 0xAA, 0xBB]);
        let tag = FlvTag {
            data: data.clone(),
            timestamp_ms: 100,
            is_sequence_header: false,
            is_keyframe: true,
            previous_tag_size: 0,
        };

        let bytes = tag.to_bytes();

        assert_eq!(bytes[0], 0x09);
        assert_eq!(&bytes[1..4], &(data.len() as u32).to_be_bytes()[1..]);
        assert_eq!(&bytes[4..7], &100u32.to_be_bytes()[1..]);
        assert_eq!(bytes[7], 0x00);
        assert_eq!(&bytes[8..11], &[0x00, 0x00, 0x00]);
        assert_eq!(&bytes[11..11 + data.len()], &data[..]);
        assert_eq!(&bytes[11 + data.len()..], &0u32.to_be_bytes());
    }

    #[test]
    fn test_flv_nal_roundtrip_avcc() {
        let params = sample_sps_pps();
        let original_data = vec![0x00, 0x00, 0x00, 0x03, 0x65, 0xAA, 0xBB];
        let meta = make_meta(true, 0, 0, false);
        let frame = Frame::from_h264_avcc(original_data.clone(), meta, Some(params));

        let tags = build_flv_tags(&frame, false).unwrap();
        let tag = &tags[0];

        assert_eq!(&tag.data[5..], &original_data[..]);
    }

    #[test]
    fn test_flv_nal_roundtrip_annexb() {
        let params = sample_sps_pps();
        let annexb = annexb_keyframe_data();
        let meta = make_meta(true, 0, 0, false);
        let frame = Frame::from_h264_annexb(annexb.clone(), meta, Some(params));

        let tags = build_flv_tags(&frame, false).unwrap();
        let tag = &tags[0];

        assert_eq!(tag.data[0], 0x17);
        assert_eq!(tag.data[1], 0x01);

        let nals_data = &tag.data[5..];
        let len1 = u32::from_be_bytes([nals_data[0], nals_data[1], nals_data[2], nals_data[3]]) as usize;
        assert_eq!(&nals_data[4..4 + len1], &annexb[4..4 + len1]);
    }

    #[test]
    fn test_flv_timestamps_monotonic() {
        let params = sample_sps_pps();
        let data = vec![0x00, 0x00, 0x00, 0x03, 0x41, 0xAA, 0xBB];

        let meta1 = make_meta(false, 0, 0, false);
        let frame1 = Frame::from_h264_avcc(data.clone(), meta1, Some(params.clone()));

        let meta2 = make_meta(false, 1, 166_000, false);
        let frame2 = Frame::from_h264_avcc(data, meta2, Some(params));

        let tags1 = build_flv_tags(&frame1, false).unwrap();
        let tags2 = build_flv_tags(&frame2, false).unwrap();

        assert_eq!(tags1[0].timestamp_ms, 0);
        assert_eq!(tags2[0].timestamp_ms, 166);
    }

    #[test]
    fn test_build_flv_tags_rejects_raw_frame() {
        let meta = make_meta(false, 0, 0, false);
        let frame = Frame::from_rgba8(vec![0u8; 16], meta, 4, 4);
        let result = build_flv_tags(&frame, false);
        assert!(result.is_err());
    }
}
