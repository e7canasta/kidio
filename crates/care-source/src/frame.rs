use std::sync::Arc;

use bytes::Bytes;
use care_core::{CodecParams, Frame, FrameMeta};

use crate::params::SpsPpsCache;

pub struct H264FrameBuilder {
    cache: SpsPpsCache,
    sequence: u64,
}

impl H264FrameBuilder {
    pub fn new() -> Self {
        Self {
            cache: SpsPpsCache::new(),
            sequence: 0,
        }
    }

    pub fn build_from_annexb(
        &mut self,
        data: impl Into<Bytes>,
        pts: i64,
        dts: i64,
        is_keyframe: bool,
        wall_clock_ns: u64,
    ) -> Arc<Frame> {
        let seq = self.sequence;
        self.sequence += 1;

        let has_new_params = false;

        let codec_params = self.cache.get().cloned();

        let meta = FrameMeta {
            pts,
            dts,
            is_keyframe,
            wall_clock_ns,
            sequence: seq,
            has_new_params,
            source_latency_us: 0,
        };

        Arc::new(Frame::from_h264_annexb(data, meta, codec_params))
    }

    pub fn build_from_avcc(
        &mut self,
        data: impl Into<Bytes>,
        pts: i64,
        dts: i64,
        is_keyframe: bool,
        wall_clock_ns: u64,
    ) -> Arc<Frame> {
        let seq = self.sequence;
        self.sequence += 1;

        let has_new_params = false;

        let codec_params = self.cache.get().cloned();

        let meta = FrameMeta {
            pts,
            dts,
            is_keyframe,
            wall_clock_ns,
            sequence: seq,
            has_new_params,
            source_latency_us: 0,
        };

        Arc::new(Frame::from_h264_avcc(data, meta, codec_params))
    }

    pub fn update_params(&mut self, sps: &[u8], pps: &[u8]) -> care_core::CareResult<bool> {
        self.cache.update(sps, pps)
    }

    pub fn codec_params(&self) -> Option<&CodecParams> {
        self.cache.get()
    }

    pub fn sequence(&self) -> u64 {
        self.sequence
    }
}

impl Default for H264FrameBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builder_increments_sequence() {
        let mut builder = H264FrameBuilder::new();
        let data = vec![0x00, 0x00, 0x00, 0x01, 0x65, 0xAA];

        let f0 = builder.build_from_annexb(data.clone(), 0, 0, true, 0);
        let f1 = builder.build_from_annexb(data, 166_000, 166_000, false, 0);

        assert_eq!(f0.meta.sequence, 0);
        assert_eq!(f1.meta.sequence, 1);
    }

    #[test]
    fn test_builder_codec_params_available() {
        let mut builder = H264FrameBuilder::new();

        let sps = hex_literal::hex!("67 42 00 1E 8C 8D 40 50 1E 0F 00 5D CA 80");
        let pps = hex_literal::hex!("68 CE 3C 80");
        builder.update_params(&sps, &pps).unwrap();

        let params = builder.codec_params().unwrap();
        assert_eq!(params.profile_idc, 66);
        assert_eq!(params.level_idc, 30);
    }

    #[test]
    fn test_builder_arc_sharing() {
        let mut builder = H264FrameBuilder::new();
        let data = vec![0x00, 0x00, 0x00, 0x01, 0x65, 0xAA];

        let frame = builder.build_from_avcc(data, 0, 0, true, 0);
        let clone1 = frame.clone();
        let clone2 = frame.clone();

        assert_eq!(Arc::strong_count(&frame), 3);
        assert_eq!(&clone1.data[..], &clone2.data[..]);
    }
}
