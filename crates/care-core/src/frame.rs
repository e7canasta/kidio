use std::sync::Arc;

use bytes::Bytes;
use serde::{Deserialize, Serialize};

use crate::error::{CareError, CareResult};

#[derive(Debug, Clone)]
pub struct Frame {
    pub meta: FrameMeta,
    pub data: Arc<Bytes>,
    pub kind: FrameKind,
    pub codec_params: Option<CodecParams>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct FrameMeta {
    pub pts: i64,
    pub dts: i64,
    pub is_keyframe: bool,
    pub wall_clock_ns: u64,
    pub sequence: u64,
    pub has_new_params: bool,
    pub source_latency_us: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameKind {
    H264AnnexB,
    H264Avcc,
    H264RawNals,
    Yuv420p,
    Nv12,
    Rgba8,
    Rgb8,
    Bgr8,
    Gray8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecParams {
    pub sps: Vec<u8>,
    pub pps: Vec<u8>,
    pub profile_idc: u8,
    pub level_idc: u8,
    pub coded_width: u32,
    pub coded_height: u32,
    pub display_width: u32,
    pub display_height: u32,
}

impl Frame {
    fn resolve_dims(params: &Option<CodecParams>) -> (u32, u32) {
        params
            .as_ref()
            .map(|p| (p.display_width, p.display_height))
            .unwrap_or((0, 0))
    }

    pub fn from_h264_annexb(
        data: impl Into<Bytes>,
        meta: FrameMeta,
        params: Option<CodecParams>,
    ) -> Self {
        let (w, h) = Self::resolve_dims(&params);
        Self {
            data: Arc::new(data.into()),
            meta,
            kind: FrameKind::H264AnnexB,
            codec_params: params,
            width: w,
            height: h,
        }
    }

    pub fn from_h264_avcc(
        data: impl Into<Bytes>,
        meta: FrameMeta,
        params: Option<CodecParams>,
    ) -> Self {
        let (w, h) = Self::resolve_dims(&params);
        Self {
            data: Arc::new(data.into()),
            meta,
            kind: FrameKind::H264Avcc,
            codec_params: params,
            width: w,
            height: h,
        }
    }

    pub fn from_h264_raw_nals(
        data: impl Into<Bytes>,
        meta: FrameMeta,
        params: Option<CodecParams>,
    ) -> Self {
        let (w, h) = Self::resolve_dims(&params);
        Self {
            data: Arc::new(data.into()),
            meta,
            kind: FrameKind::H264RawNals,
            codec_params: params,
            width: w,
            height: h,
        }
    }

    pub fn from_yuv420p(
        data: impl Into<Bytes>,
        meta: FrameMeta,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            data: Arc::new(data.into()),
            meta,
            kind: FrameKind::Yuv420p,
            codec_params: None,
            width,
            height,
        }
    }

    pub fn from_rgba8(
        data: impl Into<Bytes>,
        meta: FrameMeta,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            data: Arc::new(data.into()),
            meta,
            kind: FrameKind::Rgba8,
            codec_params: None,
            width,
            height,
        }
    }

    pub fn from_rgb8(
        data: impl Into<Bytes>,
        meta: FrameMeta,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            data: Arc::new(data.into()),
            meta,
            kind: FrameKind::Rgb8,
            codec_params: None,
            width,
            height,
        }
    }

    pub fn from_bgr8(
        data: impl Into<Bytes>,
        meta: FrameMeta,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            data: Arc::new(data.into()),
            meta,
            kind: FrameKind::Bgr8,
            codec_params: None,
            width,
            height,
        }
    }

    pub fn from_gray8(
        data: impl Into<Bytes>,
        meta: FrameMeta,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            data: Arc::new(data.into()),
            meta,
            kind: FrameKind::Gray8,
            codec_params: None,
            width,
            height,
        }
    }

    pub fn from_nv12(
        data: impl Into<Bytes>,
        meta: FrameMeta,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            data: Arc::new(data.into()),
            meta,
            kind: FrameKind::Nv12,
            codec_params: None,
            width,
            height,
        }
    }

    pub fn to_annexb(&self) -> CareResult<std::borrow::Cow<'_, [u8]>> {
        if !self.is_compressed() {
            return Err(CareError::Nal(
                "cannot convert raw frame to AnnexB".into(),
            ));
        }
        match self.kind {
            FrameKind::H264AnnexB => {
                Ok(std::borrow::Cow::Borrowed(&self.data))
            }
            FrameKind::H264Avcc => {
                let converted = avcc_to_annexb(&self.data);
                Ok(std::borrow::Cow::Owned(converted))
            }
            FrameKind::H264RawNals => {
                let mut buf = Vec::with_capacity(4 + self.data.len());
                buf.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
                buf.extend_from_slice(&self.data);
                Ok(std::borrow::Cow::Owned(buf))
            }
            _ => Err(CareError::Nal(
                "cannot convert raw frame to AnnexB".into(),
            )),
        }
    }

    pub fn to_avcc(&self) -> CareResult<Bytes> {
        if !self.is_compressed() {
            return Err(CareError::Nal(
                "cannot convert raw frame to AVCC".into(),
            ));
        }
        match self.kind {
            FrameKind::H264Avcc => Ok(self.data.as_ref().clone()),
            FrameKind::H264AnnexB => {
                Ok(Bytes::from(annexb_to_avcc(&self.data)))
            }
            FrameKind::H264RawNals => {
                let len = self.data.len() as u32;
                let mut buf = Vec::with_capacity(4 + self.data.len());
                buf.extend_from_slice(&len.to_be_bytes());
                buf.extend_from_slice(&self.data);
                Ok(Bytes::from(buf))
            }
            _ => Err(CareError::Nal(
                "cannot convert raw frame to AVCC".into(),
            )),
        }
    }

    pub fn is_compressed(&self) -> bool {
        matches!(
            self.kind,
            FrameKind::H264AnnexB | FrameKind::H264Avcc | FrameKind::H264RawNals
        )
    }

    pub fn is_raw(&self) -> bool {
        !self.is_compressed()
    }

    pub fn size_bytes(&self) -> usize {
        self.data.len()
    }
}

impl FrameKind {
    pub fn pixel_format(self) -> Option<crate::types::PixelFormat> {
        self.try_into().ok()
    }
}

impl TryFrom<FrameKind> for crate::types::PixelFormat {
    type Error = CareError;

    fn try_from(kind: FrameKind) -> CareResult<Self> {
        match kind {
            FrameKind::Yuv420p => Ok(Self::Yuv420p),
            FrameKind::Nv12 => Ok(Self::Nv12),
            FrameKind::Rgba8 => Ok(Self::Rgba8),
            FrameKind::Rgb8 => Ok(Self::Rgb8),
            FrameKind::Bgr8 => Ok(Self::Bgr8),
            FrameKind::Gray8 => Ok(Self::Gray8),
            _ => Err(CareError::Nal("H.264 frame has no pixel format".into())),
        }
    }
}

fn avcc_to_annexb(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 64);
    let mut pos = 0;
    while pos + 4 <= data.len() {
        let len = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        pos += 4;
        if pos + len > data.len() {
            break;
        }
        out.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
        out.extend_from_slice(&data[pos..pos + len]);
        pos += len;
    }
    out
}

fn annexb_to_avcc(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 64);
    let mut pos = 0;
    let start_3: &[u8] = &[0x00, 0x00, 0x01];
    let start_4: &[u8] = &[0x00, 0x00, 0x00, 0x01];

    while pos < data.len() {
        if pos + 4 <= data.len() && &data[pos..pos + 4] == start_4 {
            pos += 4;
        } else if pos + 3 <= data.len() && &data[pos..pos + 3] == start_3 {
            pos += 3;
        } else {
            break;
        }

        let nal_start = pos;
        let mut nal_end = data.len();
        for i in nal_start..data.len().saturating_sub(2) {
            if (i + 4 <= data.len() && &data[i..i + 4] == start_4)
                || (i + 3 <= data.len() && &data[i..i + 3] == start_3)
            {
                nal_end = i;
                break;
            }
        }

        let nal_len = nal_end - nal_start;
        out.extend_from_slice(&(nal_len as u32).to_be_bytes());
        out.extend_from_slice(&data[nal_start..nal_end]);
        pos = nal_end;
    }
    out
}

impl CodecParams {
    pub fn from_sps_pps(sps: &[u8], pps: &[u8]) -> CareResult<Self> {
        if sps.is_empty() {
            return Err(CareError::Codec("empty SPS".into()));
        }

        let mut reader = BitReader::new(sps);

        let forbidden_zero_bit = reader.read_bit()?;
        if forbidden_zero_bit != 0 {
            return Err(CareError::Codec("forbidden_zero_bit is not 0".into()));
        }
        let _nal_ref_idc = reader.read_bits(2)?;
        let _nal_unit_type = reader.read_bits(5)?;

        let profile_idc = reader.read_byte()?;
        let _constraint_flags = reader.read_byte()?;
        let level_idc = reader.read_byte()?;

        let _seq_param_set_id = reader.read_ue()?;

        let chroma_format_idc: u32 = if [100, 110, 122, 244, 44, 83, 86, 118, 128, 138, 139, 134, 135].contains(&profile_idc) {
            let cfi = reader.read_ue()?;
            if cfi == 3 {
                let _sep = reader.read_bit()?;
            }
            let _bit_depth_luma = reader.read_ue()?;
            let _bit_depth_chroma = reader.read_ue()?;
            let _qpprime_y_zero = reader.read_bit()?;
            let seq_scaling_present = reader.read_bit()?;
            if seq_scaling_present != 0 {
                let count = if cfi != 3 { 8 } else { 12 };
                for _ in 0..count {
                    let seq_scaling_present_flag = reader.read_bit()?;
                    if seq_scaling_present_flag != 0 {
                        let last_scale = 8u32;
                        let next_scale = 8u32;
                        let _ = (last_scale, next_scale);
                    }
                }
            }
            cfi
        } else {
            0
        };

        let _log2_max_frame_num = reader.read_ue()?;

        let pic_order_cnt_type = reader.read_ue()?;
        if pic_order_cnt_type == 0 {
            let _log2_max_poc_lsb = reader.read_ue()?;
        } else if pic_order_cnt_type == 1 {
            let _delta_pic_order_always_zero = reader.read_bit()?;
            let _offset_non_ref = reader.read_se()?;
            let _offset_top_to_bottom = reader.read_se()?;
            let num_ref_frames = reader.read_ue()?;
            for _ in 0..num_ref_frames {
                let _offset = reader.read_se()?;
            }
        }

        let _max_num_ref_frames = reader.read_ue()?;
        let _gaps_allowed = reader.read_bit()?;

        let pic_width_mbs = reader.read_ue()?;
        let pic_height_mbs = reader.read_ue()?;

        let frame_mbs_only = reader.read_bit()?;
        if frame_mbs_only == 0 {
            let _mb_adaptive = reader.read_bit()?;
        }

        let _direct_8x8 = reader.read_bit()?;

        let frame_cropping_flag = reader.read_bit()?;

        let (frame_crop_left, frame_crop_right, frame_crop_top, frame_crop_bottom) =
            if frame_cropping_flag != 0 {
                (
                    reader.read_ue()?,
                    reader.read_ue()?,
                    reader.read_ue()?,
                    reader.read_ue()?,
                )
            } else {
                (0, 0, 0, 0)
            };

        let coded_width = (pic_width_mbs + 1) * 16;
        let coded_height = (2 - frame_mbs_only) * (pic_height_mbs + 1) * 16;

        let sub_width_c = if chroma_format_idc <= 1 { 2u32 } else { 1 };
        let sub_height_c = if chroma_format_idc <= 1 { 2u32 } else { 1 };

        let display_width = coded_width
            .saturating_sub(frame_crop_left * sub_width_c)
            .saturating_sub(frame_crop_right * sub_width_c);
        let display_height = coded_height
            .saturating_sub(frame_crop_top * sub_height_c * (2 - frame_mbs_only))
            .saturating_sub(frame_crop_bottom * sub_height_c * (2 - frame_mbs_only));

        Ok(Self {
            sps: sps.to_vec(),
            pps: pps.to_vec(),
            profile_idc,
            level_idc,
            coded_width,
            coded_height,
            display_width,
            display_height,
        })
    }

    pub fn resolution(&self) -> (u32, u32) {
        (self.display_width, self.display_height)
    }
}

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_pos: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_pos: 0,
        }
    }

    fn read_bit(&mut self) -> CareResult<u32> {
        if self.byte_pos >= self.data.len() {
            return Err(CareError::Codec("unexpected end of SPS data".into()));
        }
        let bit = ((self.data[self.byte_pos] >> (7 - self.bit_pos)) & 1) as u32;
        self.bit_pos += 1;
        if self.bit_pos == 8 {
            self.bit_pos = 0;
            self.byte_pos += 1;
        }
        Ok(bit)
    }

    fn read_bits(&mut self, n: u8) -> CareResult<u32> {
        let mut val: u32 = 0;
        for _ in 0..n {
            val = (val << 1) | self.read_bit()?;
        }
        Ok(val)
    }

    fn read_byte(&mut self) -> CareResult<u8> {
        if self.bit_pos != 0 {
            self.bit_pos = 0;
            self.byte_pos += 1;
        }
        if self.byte_pos >= self.data.len() {
            return Err(CareError::Codec("unexpected end of SPS data".into()));
        }
        let b = self.data[self.byte_pos];
        self.byte_pos += 1;
        Ok(b)
    }

    fn read_ue(&mut self) -> CareResult<u32> {
        let mut leading_zeros = 0;
        while self.read_bit()? == 0 {
            leading_zeros += 1;
            if leading_zeros > 31 {
                return Err(CareError::Codec("invalid Exp-Golomb code".into()));
            }
        }
        if leading_zeros == 0 {
            return Ok(0);
        }
        let mut val: u32 = 1;
        for _ in 0..leading_zeros {
            val = (val << 1) | self.read_bit()?;
        }
        Ok(val - 1)
    }

    fn read_se(&mut self) -> CareResult<i32> {
        let ue = self.read_ue()?;
        if ue & 1 == 0 {
            Ok(-((ue >> 1) as i32))
        } else {
            Ok(((ue + 1) >> 1) as i32)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::PixelFormat;

    fn make_meta(is_keyframe: bool, seq: u64) -> FrameMeta {
        FrameMeta {
            pts: 0,
            dts: 0,
            is_keyframe,
            wall_clock_ns: 0,
            sequence: seq,
            has_new_params: false,
            source_latency_us: 0,
        }
    }

    #[test]
    fn test_frame_from_h264_annexb() {
        let data = vec![0x00, 0x00, 0x00, 0x01, 0x65, 0xAA, 0xBB];
        let meta = make_meta(true, 0);
        let frame = Frame::from_h264_annexb(data.clone(), meta, None);
        assert_eq!(frame.kind, FrameKind::H264AnnexB);
        assert!(frame.meta.is_keyframe);
        assert_eq!(&frame.data[..], &data);
        assert!(frame.is_compressed());
        assert!(!frame.is_raw());
        assert_eq!(frame.width, 0);
        assert_eq!(frame.height, 0);
    }

    #[test]
    fn test_frame_from_h264_avcc() {
        let data = vec![0x00, 0x00, 0x00, 0x03, 0x65, 0xAA, 0xBB];
        let meta = make_meta(true, 1);
        let frame = Frame::from_h264_avcc(data.clone(), meta, None);
        assert_eq!(frame.kind, FrameKind::H264Avcc);
        assert!(frame.is_compressed());
    }

    #[test]
    fn test_frame_with_codec_params_has_dimensions() {
        let sps = hex_literal::hex!("67 42 00 1E 8C 8D 40 50 1E 0F 00 5D CA 80");
        let pps = hex_literal::hex!("68 CE 3C 80");
        let params = CodecParams::from_sps_pps(&sps[..], &pps[..]).unwrap();

        let data = vec![0x00, 0x00, 0x00, 0x01, 0x65, 0xCC];
        let meta = make_meta(true, 0);
        let frame = Frame::from_h264_annexb(data, meta, Some(params));
        assert_eq!(frame.width, 640);
        assert_eq!(frame.height, 960);
    }

    #[test]
    fn test_frame_clone_shares_data() {
        let data = vec![0x00, 0x00, 0x00, 0x01, 0x65, 0xCC];
        let meta = make_meta(true, 0);
        let frame = Frame::from_h264_annexb(data, meta, None);
        let clone1 = frame.clone();
        let clone2 = frame.clone();
        assert_eq!(Arc::strong_count(&frame.data), 3);
        assert_eq!(&clone1.data[..], &clone2.data[..]);
    }

    #[test]
    fn test_frame_is_compressed_is_raw() {
        let meta = make_meta(false, 0);
        let h264 = Frame::from_h264_annexb(vec![0u8; 4], meta, None);
        assert!(h264.is_compressed());
        assert!(!h264.is_raw());

        let meta = make_meta(false, 0);
        let yuv = Frame::from_yuv420p(vec![0u8; 6], meta, 2, 2);
        assert!(!yuv.is_compressed());
        assert!(yuv.is_raw());
    }

    #[test]
    fn test_frame_to_annexb_passthrough() {
        let data = vec![0x00, 0x00, 0x00, 0x01, 0x65, 0xDD];
        let meta = make_meta(true, 0);
        let frame = Frame::from_h264_annexb(data.clone(), meta, None);
        let annexb = frame.to_annexb().unwrap();
        assert_eq!(&annexb[..], &data);
    }

    #[test]
    fn test_frame_avcc_to_annexb() {
        let data = vec![0x00, 0x00, 0x00, 0x02, 0x65, 0xCC];
        let meta = make_meta(true, 0);
        let frame = Frame::from_h264_avcc(data, meta, None);
        let annexb = frame.to_annexb().unwrap();
        assert_eq!(&annexb[..], &[0x00, 0x00, 0x00, 0x01, 0x65, 0xCC]);
    }

    #[test]
    fn test_to_annexb_rejects_raw() {
        let meta = make_meta(false, 0);
        let frame = Frame::from_yuv420p(vec![0u8; 6], meta, 2, 2);
        assert!(frame.to_annexb().is_err());
    }

    #[test]
    fn test_to_avcc_rejects_raw() {
        let meta = make_meta(false, 0);
        let frame = Frame::from_yuv420p(vec![0u8; 6], meta, 2, 2);
        assert!(frame.to_avcc().is_err());
    }

    #[test]
    fn test_codec_params_from_sps_pps() {
        let sps = hex_literal::hex!("67 42 00 1E 8C 8D 40 50 1E 0F 00 5D CA 80");
        let pps = hex_literal::hex!("68 CE 3C 80");
        let params = CodecParams::from_sps_pps(&sps[..], &pps[..]).unwrap();
        assert_eq!(params.profile_idc, 66);
        assert_eq!(params.level_idc, 30);
        assert_eq!(params.coded_width, 640);
        assert_eq!(params.coded_height, 960);
        assert_eq!(params.display_width, 640);
        assert_eq!(params.display_height, 960);
        assert_eq!(params.sps, sps);
        assert_eq!(params.pps, pps);
    }

    #[test]
    fn test_codec_params_empty_sps() {
        let result = CodecParams::from_sps_pps(&[], &[0x68]);
        assert!(result.is_err());
    }

    #[test]
    fn test_frame_from_yuv420p() {
        let meta = make_meta(false, 0);
        let frame = Frame::from_yuv420p(vec![1u8, 2, 3, 4, 5, 6], meta, 1920, 1080);
        assert_eq!(frame.kind, FrameKind::Yuv420p);
        assert!(frame.is_raw());
        assert_eq!(frame.data.len(), 6);
        assert_eq!(frame.width, 1920);
        assert_eq!(frame.height, 1080);
    }

    #[test]
    fn test_frame_from_rgba8() {
        let meta = make_meta(false, 0);
        let frame = Frame::from_rgba8(vec![0u8; 16], meta, 4, 4);
        assert_eq!(frame.kind, FrameKind::Rgba8);
        assert_eq!(frame.width, 4);
        assert_eq!(frame.height, 4);
        assert!(frame.is_raw());
    }

    #[test]
    fn test_frame_from_rgb8() {
        let meta = make_meta(false, 0);
        let frame = Frame::from_rgb8(vec![0u8; 12], meta, 2, 2);
        assert_eq!(frame.kind, FrameKind::Rgb8);
        assert_eq!(frame.width, 2);
        assert_eq!(frame.height, 2);
        assert!(frame.is_raw());
    }

    #[test]
    fn test_frame_from_bgr8() {
        let meta = make_meta(false, 0);
        let frame = Frame::from_bgr8(vec![0u8; 12], meta, 2, 2);
        assert_eq!(frame.kind, FrameKind::Bgr8);
        assert_eq!(frame.width, 2);
        assert_eq!(frame.height, 2);
        assert!(frame.is_raw());
    }

    #[test]
    fn test_frame_from_gray8() {
        let meta = make_meta(false, 0);
        let frame = Frame::from_gray8(vec![0u8; 4], meta, 2, 2);
        assert_eq!(frame.kind, FrameKind::Gray8);
        assert_eq!(frame.width, 2);
        assert_eq!(frame.height, 2);
        assert!(frame.is_raw());
    }

    #[test]
    fn test_frame_from_nv12() {
        let meta = make_meta(false, 0);
        let frame = Frame::from_nv12(vec![0u8; 6], meta, 2, 2);
        assert_eq!(frame.kind, FrameKind::Nv12);
        assert_eq!(frame.width, 2);
        assert_eq!(frame.height, 2);
        assert!(frame.is_raw());
    }

    #[test]
    fn test_frame_from_h264_raw_nals() {
        let data = vec![0x65, 0xAA, 0xBB];
        let meta = make_meta(true, 0);
        let frame = Frame::from_h264_raw_nals(data.clone(), meta, None);
        assert_eq!(frame.kind, FrameKind::H264RawNals);
        assert!(frame.is_compressed());
    }

    #[test]
    fn test_frame_size_bytes() {
        let data = vec![1u8, 2, 3, 4, 5];
        let meta = make_meta(true, 0);
        let frame = Frame::from_h264_annexb(data.clone(), meta, None);
        assert_eq!(frame.size_bytes(), 5);
    }

    #[test]
    fn test_frame_kind_pixel_format() {
        assert_eq!(
            FrameKind::Yuv420p.pixel_format(),
            Some(PixelFormat::Yuv420p)
        );
        assert_eq!(FrameKind::Nv12.pixel_format(), Some(PixelFormat::Nv12));
        assert_eq!(FrameKind::Rgba8.pixel_format(), Some(PixelFormat::Rgba8));
        assert_eq!(FrameKind::Rgb8.pixel_format(), Some(PixelFormat::Rgb8));
        assert_eq!(FrameKind::Bgr8.pixel_format(), Some(PixelFormat::Bgr8));
        assert_eq!(FrameKind::Gray8.pixel_format(), Some(PixelFormat::Gray8));
        assert_eq!(FrameKind::H264AnnexB.pixel_format(), None);
        assert_eq!(FrameKind::H264Avcc.pixel_format(), None);
        assert_eq!(FrameKind::H264RawNals.pixel_format(), None);
    }

    #[test]
    fn test_try_from_frame_kind() {
        let pf: Result<PixelFormat, _> = FrameKind::Yuv420p.try_into();
        assert_eq!(pf.unwrap(), PixelFormat::Yuv420p);

        let pf: Result<PixelFormat, _> = FrameKind::H264AnnexB.try_into();
        assert!(pf.is_err());
    }
}
