#[cfg(test)]
mod tests {
    use care_core::{CodecParams, Frame, FrameMeta};
    use care_record::{Recorder, SegmentReader};
    use tempfile::TempDir;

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

    fn sample_sps_pps() -> CodecParams {
        let sps = hex_literal::hex!("67 42 00 1E 8C 8D 40 50 1E 0F 00 5D CA 80");
        let pps = hex_literal::hex!("68 CE 3C 80");
        CodecParams::from_sps_pps(&sps[..], &pps[..]).unwrap()
    }

    fn make_keyframe(params: &CodecParams, seq: u64, pts: i64) -> Frame {
        let idr = vec![0x65, 0xB8, 0x00, 0x00, 0x03, 0xA0, 0x08];
        let meta = make_meta(true, seq, pts, true);
        Frame::from_h264_annexb(
            create_annexb_frame(&idr),
            meta,
            Some(params.clone()),
        )
    }

    fn make_pframe(seq: u64, pts: i64) -> Frame {
        let data = vec![0x41, 0x9A, 0x00, 0x00, 0x03, 0xA0, 0x08];
        let meta = make_meta(false, seq, pts, false);
        Frame::from_h264_annexb(create_annexb_frame(&data), meta, None)
    }

    fn create_annexb_frame(nal: &[u8]) -> Vec<u8> {
        let mut v = Vec::with_capacity(4 + nal.len());
        v.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
        v.extend_from_slice(nal);
        v
    }

    #[tokio::test]
    async fn test_record_and_read_back() {
        let tmp = TempDir::new().unwrap();
        let params = sample_sps_pps();

        {
            let mut recorder = Recorder::new(tmp.path().to_path_buf(), "test1")
                .await
                .unwrap();

            let frame = make_keyframe(&params, 0, 0);
            recorder.record(&frame).await.unwrap();
        }

        let segments = {
            let recorder = Recorder::new(tmp.path().to_path_buf(), "test1")
                .await
                .unwrap();
            recorder.list_segments().await.unwrap()
        };

        assert!(!segments.is_empty());

        let seg = &segments[0];
        let idx_path = seg.path.with_extension("idx");
        let mut reader = SegmentReader::open(seg.path.clone(), idx_path).unwrap();

        assert!(reader.frame_count() > 0);

        let read_frame = reader.read_frame(0).unwrap().unwrap();
        assert!(read_frame.meta.is_keyframe);
        assert!(read_frame.size_bytes() > 0);
    }

    #[tokio::test]
    async fn test_record_multiple_frames() {
        let tmp = TempDir::new().unwrap();
        let params = sample_sps_pps();

        {
            let mut recorder = Recorder::new(tmp.path().to_path_buf(), "test2")
                .await
                .unwrap();

            for i in 0..10 {
                let pts = i * 166_000;
                let frame = if i == 0 {
                    make_keyframe(&params, i as u64, pts)
                } else {
                    make_pframe(i as u64, pts)
                };
                recorder.record(&frame).await.unwrap();
            }
        }

        let segments = {
            let recorder = Recorder::new(tmp.path().to_path_buf(), "test2")
                .await
                .unwrap();
            recorder.list_segments().await.unwrap()
        };

        assert_eq!(segments.len(), 1);

        let seg = &segments[0];
        let idx_path = seg.path.with_extension("idx");
        let reader = SegmentReader::open(seg.path.clone(), idx_path).unwrap();

        assert_eq!(reader.frame_count(), 10);
    }

    #[tokio::test]
    async fn test_record_non_keyframe_flags() {
        let tmp = TempDir::new().unwrap();
        let params = sample_sps_pps();

        {
            let mut recorder = Recorder::new(tmp.path().to_path_buf(), "test3")
                .await
                .unwrap();

            let kf = make_keyframe(&params, 0, 0);
            recorder.record(&kf).await.unwrap();

            let pf = make_pframe(1, 166_000);
            recorder.record(&pf).await.unwrap();
        }

        let segments = {
            let recorder = Recorder::new(tmp.path().to_path_buf(), "test3")
                .await
                .unwrap();
            recorder.list_segments().await.unwrap()
        };

        let seg = &segments[0];
        let idx_path = seg.path.with_extension("idx");
        let mut reader = SegmentReader::open(seg.path.clone(), idx_path).unwrap();

        let f0 = reader.read_frame(0).unwrap().unwrap();
        assert!(f0.meta.is_keyframe);

        let f1 = reader.read_frame(1).unwrap().unwrap();
        assert!(!f1.meta.is_keyframe);
    }

    #[tokio::test]
    async fn test_segment_reader_out_of_range() {
        let tmp = TempDir::new().unwrap();
        let params = sample_sps_pps();

        {
            let mut recorder = Recorder::new(tmp.path().to_path_buf(), "test4")
                .await
                .unwrap();

            let frame = make_keyframe(&params, 0, 0);
            recorder.record(&frame).await.unwrap();
        }

        let segments = {
            let recorder = Recorder::new(tmp.path().to_path_buf(), "test4")
                .await
                .unwrap();
            recorder.list_segments().await.unwrap()
        };

        let seg = &segments[0];
        let idx_path = seg.path.with_extension("idx");
        let mut reader = SegmentReader::open(seg.path.clone(), idx_path).unwrap();

        assert!(reader.frame_count() > 0);
        let out_of_range = reader.read_frame(999).unwrap();
        assert!(out_of_range.is_none());
    }

    #[tokio::test]
    async fn test_list_segments_empty() {
        let tmp = TempDir::new().unwrap();
        let recorder = Recorder::new(tmp.path().to_path_buf(), "empty")
            .await
            .unwrap();
        let segments = recorder.list_segments().await.unwrap();
        assert!(segments.is_empty());
    }

    #[tokio::test]
    async fn test_recorder_stats() {
        let tmp = TempDir::new().unwrap();
        let params = sample_sps_pps();

        let mut recorder = Recorder::new(tmp.path().to_path_buf(), "test5")
            .await
            .unwrap();

        let frame = make_keyframe(&params, 0, 0);
        recorder.record(&frame).await.unwrap();

        let stats = recorder.stats();
        assert_eq!(stats.frames_written, 1);
        assert!(stats.bytes_written > 0);
    }

    #[tokio::test]
    async fn test_record_rejects_raw_frame() {
        let tmp = TempDir::new().unwrap();
        let mut recorder = Recorder::new(tmp.path().to_path_buf(), "test6")
            .await
            .unwrap();

        let meta = make_meta(false, 0, 0, false);
        let raw_frame = Frame::from_rgba8(vec![0u8; 16], meta, 4, 4);
        let result = recorder.record(&raw_frame).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_read_all_frames() {
        let tmp = TempDir::new().unwrap();
        let params = sample_sps_pps();

        {
            let mut recorder = Recorder::new(tmp.path().to_path_buf(), "test7")
                .await
                .unwrap();

            for i in 0..5 {
                let pts = i * 166_000;
                let frame = if i == 0 {
                    make_keyframe(&params, i as u64, pts)
                } else {
                    make_pframe(i as u64, pts)
                };
                recorder.record(&frame).await.unwrap();
            }
        }

        let segments = {
            let recorder = Recorder::new(tmp.path().to_path_buf(), "test7")
                .await
                .unwrap();
            recorder.list_segments().await.unwrap()
        };

        let seg = &segments[0];
        let idx_path = seg.path.with_extension("idx");
        let mut reader = SegmentReader::open(seg.path.clone(), idx_path).unwrap();

        let frames = reader.read_all_frames().unwrap();
        assert_eq!(frames.len(), 5);
        assert!(frames[0].meta.is_keyframe);
        assert!(!frames[1].meta.is_keyframe);
    }
}
