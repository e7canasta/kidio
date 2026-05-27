use bytes::Bytes;

use crate::error::{CareError, CareResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum NalType {
    Unspecified = 0,
    CodedSliceNonIdr = 1,
    CodedSlicePartitionA = 2,
    CodedSlicePartitionB = 3,
    CodedSlicePartitionC = 4,
    CodedSliceIdr = 5,
    Sei = 6,
    Sps = 7,
    Pps = 8,
    Aud = 9,
    EndOfSequence = 10,
    EndOfStream = 11,
    Filler = 12,
    SpsExt = 13,
    PrefixNal = 14,
    SubsetSps = 15,
    DepthSps = 16,
    Reserved17 = 17,
    Reserved18 = 18,
    CodedSliceAux = 19,
    CodedSliceExt = 20,
    CodedSliceDepth = 21,
    Reserved22 = 22,
    Reserved23 = 23,
    Unknown = 255,
}

impl NalType {
    pub fn from_header_byte(byte: u8) -> Self {
        match byte & 0x1F {
            0 => Self::Unspecified,
            1 => Self::CodedSliceNonIdr,
            2 => Self::CodedSlicePartitionA,
            3 => Self::CodedSlicePartitionB,
            4 => Self::CodedSlicePartitionC,
            5 => Self::CodedSliceIdr,
            6 => Self::Sei,
            7 => Self::Sps,
            8 => Self::Pps,
            9 => Self::Aud,
            10 => Self::EndOfSequence,
            11 => Self::EndOfStream,
            12 => Self::Filler,
            13 => Self::SpsExt,
            14 => Self::PrefixNal,
            15 => Self::SubsetSps,
            16 => Self::DepthSps,
            17 => Self::Reserved17,
            18 => Self::Reserved18,
            19 => Self::CodedSliceAux,
            20 => Self::CodedSliceExt,
            21 => Self::CodedSliceDepth,
            22 => Self::Reserved22,
            23 => Self::Reserved23,
            _ => Self::Unknown,
        }
    }

    pub fn is_vcl(self) -> bool {
        matches!(
            self,
            Self::CodedSliceNonIdr
                | Self::CodedSliceIdr
                | Self::CodedSlicePartitionA
                | Self::CodedSlicePartitionB
                | Self::CodedSlicePartitionC
                | Self::CodedSliceAux
                | Self::CodedSliceExt
                | Self::CodedSliceDepth
        )
    }

    pub fn is_idr(self) -> bool {
        matches!(self, Self::CodedSliceIdr)
    }

    pub fn is_parameter_set(self) -> bool {
        matches!(self, Self::Sps | Self::Pps)
    }
}

#[derive(Debug, Clone)]
pub struct NalUnit {
    pub data: Bytes,
    pub nal_type: NalType,
    pub ref_idc: u8,
}

impl NalUnit {
    pub fn new(data: Bytes) -> CareResult<Self> {
        if data.is_empty() {
            return Err(CareError::Nal("empty NAL unit".into()));
        }
        let header = data[0];
        let nal_type = NalType::from_header_byte(header);
        let ref_idc = (header >> 5) & 0x03;
        Ok(Self {
            data,
            nal_type,
            ref_idc,
        })
    }

    pub fn header_byte(&self) -> u8 {
        self.data[0]
    }

    pub fn is_keyframe(&self) -> bool {
        self.nal_type.is_idr()
    }
}

const START_CODE_3: &[u8] = &[0x00, 0x00, 0x01];
const START_CODE_4: &[u8] = &[0x00, 0x00, 0x00, 0x01];

pub fn annexb_to_nals(data: &[u8]) -> CareResult<Vec<NalUnit>> {
    if data.is_empty() {
        return Err(CareError::Nal("empty input".into()));
    }

    let mut sc_positions: Vec<usize> = Vec::new();

    let finder_3 = memchr::memmem::Finder::new(START_CODE_3);
    let finder_4 = memchr::memmem::Finder::new(START_CODE_4);

    let mut pos = 0;
    while pos < data.len() {
        let next_3 = finder_3.find(&data[pos..]);
        let next_4 = finder_4.find(&data[pos..]);

        let (offset, sc_len) = match (next_3, next_4) {
            (None, None) => break,
            (Some(o3), None) => (o3, 3),
            (None, Some(o4)) => (o4, 4),
            (Some(o3), Some(o4)) => {
                if o3 < o4 {
                    (o3, 3)
                } else {
                    (o4, 4)
                }
            }
        };

        sc_positions.push(pos + offset);
        sc_positions.push(pos + offset + sc_len);
        pos += offset + sc_len;
    }

    if sc_positions.is_empty() {
        return Err(CareError::Nal("no start code found".into()));
    }

    let num_sc = sc_positions.len() / 2;
    let mut nals = Vec::with_capacity(num_sc);

    for i in 0..num_sc {
        let nal_body_start = sc_positions[2 * i + 1];
        let nal_end = if i + 1 < num_sc {
            sc_positions[2 * (i + 1)]
        } else {
            data.len()
        };

        if nal_body_start >= nal_end || nal_body_start >= data.len() {
            continue;
        }

        let nal_body = data[nal_body_start..nal_end].to_vec();
        if nal_body.is_empty() {
            continue;
        }

        let nal = NalUnit::new(nal_body.into())?;
        nals.push(nal);
    }

    if nals.is_empty() {
        return Err(CareError::Nal("no valid NAL units found".into()));
    }

    Ok(nals)
}

pub fn nals_to_annexb(
    nals: &[NalUnit],
    sps: Option<&[u8]>,
    pps: Option<&[u8]>,
) -> Bytes {
    let mut buf = Vec::new();

    if let Some(sps_data) = sps {
        buf.extend_from_slice(START_CODE_4);
        buf.extend_from_slice(sps_data);
    }
    if let Some(pps_data) = pps {
        buf.extend_from_slice(START_CODE_4);
        buf.extend_from_slice(pps_data);
    }

    for nal in nals {
        buf.extend_from_slice(START_CODE_4);
        buf.extend_from_slice(&nal.data);
    }

    Bytes::from(buf)
}

pub fn nals_to_avcc(
    nals: &[NalUnit],
    sps: Option<&[u8]>,
    pps: Option<&[u8]>,
) -> Bytes {
    let mut buf = Vec::new();

    if let Some(sps_data) = sps {
        buf.extend_from_slice(&(sps_data.len() as u32).to_be_bytes());
        buf.extend_from_slice(sps_data);
    }
    if let Some(pps_data) = pps {
        buf.extend_from_slice(&(pps_data.len() as u32).to_be_bytes());
        buf.extend_from_slice(pps_data);
    }

    for nal in nals {
        buf.extend_from_slice(&(nal.data.len() as u32).to_be_bytes());
        buf.extend_from_slice(&nal.data);
    }

    Bytes::from(buf)
}

/// Finds the byte offset of the first IDR (CodedSliceIdr) start code
/// in an AnnexB buffer.
///
/// Scans sequentially from the beginning. Expected use: call once at stream
/// start to locate the first keyframe. Not optimized for repeated scanning
/// on multi-NAL buffers in hot paths.
pub fn find_idr(data: &[u8]) -> Option<usize> {
    let start_3 = memchr::memmem::Finder::new(START_CODE_3);
    let start_4 = memchr::memmem::Finder::new(START_CODE_4);

    let mut search_pos = 0;
    while search_pos < data.len() {
        let next_3 = start_3.find(&data[search_pos..]);
        let next_4 = start_4.find(&data[search_pos..]);

        let (offset, sc_len) = match (next_3, next_4) {
            (None, None) => return None,
            (Some(o3), None) => (o3, 3),
            (None, Some(o4)) => (o4, 4),
            (Some(o3), Some(o4)) => if o3 < o4 { (o3, 3) } else { (o4, 4) },
        };

        let sc_start = search_pos + offset;
        let body_start = sc_start + sc_len;

        if body_start < data.len() {
            let header = data[body_start];
            let nal_type = header & 0x1F;
            if nal_type == 5 {
                return Some(sc_start);
            }
            let nal_length = if nal_type == 0 {
                return None;
            } else {
                1
            };
            search_pos = body_start + nal_length;
        } else {
            search_pos = body_start;
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANNEXB_DATA: &[u8] = &hex_literal::hex!(
        "00 00 00 01 67 42 00 1E 8C 8D 40 50 1E 0F 00 5D CA 80 \
         00 00 00 01 68 CE 3C 80 \
         00 00 00 01 65 B8 00 00 03 A0 08"
    );

    #[test]
    fn test_annexb_to_nals_sps_pps_idr() {
        let nals = annexb_to_nals(ANNEXB_DATA).unwrap();
        assert_eq!(nals.len(), 3);
        assert_eq!(nals[0].nal_type, NalType::Sps);
        assert_eq!(nals[1].nal_type, NalType::Pps);
        assert_eq!(nals[2].nal_type, NalType::CodedSliceIdr);
    }

    #[test]
    fn test_annexb_to_nals_three_byte_start_code() {
        let data = hex_literal::hex!("00 00 01 65 AA BB CC 00 00 01 41 EE FF");
        let nals = annexb_to_nals(&data[..]).unwrap();
        assert_eq!(nals.len(), 2);
        assert_eq!(nals[0].data.len(), 4);
        assert_eq!(nals[1].data.len(), 3);
    }

    #[test]
    fn test_annexb_to_nals_four_byte_start_code() {
        let data = hex_literal::hex!("00 00 00 01 67 AA BB CC 00 00 00 01 68 EE FF");
        let nals = annexb_to_nals(&data[..]).unwrap();
        assert_eq!(nals.len(), 2);
        assert_eq!(nals[0].nal_type, NalType::Sps);
        assert_eq!(nals[1].nal_type, NalType::Pps);
    }

    #[test]
    fn test_nals_to_annexb_roundtrip() {
        let data = hex_literal::hex!(
            "00 00 00 01 65 AA BB CC 00 00 00 01 41 DD EE FF"
        );
        let nals = annexb_to_nals(&data[..]).unwrap();
        let out = nals_to_annexb(&nals, None, None);
        assert_eq!(&data[..], &out[..]);
    }

    #[test]
    fn test_nals_to_avcc_length_prefix() {
        let data = hex_literal::hex!("00 00 00 01 65 AA BB CC 00 00 00 01 41 DD EE FF");
        let nals = annexb_to_nals(&data[..]).unwrap();
        let avcc = nals_to_avcc(&nals, None, None);

        let len1 = u32::from_be_bytes([avcc[0], avcc[1], avcc[2], avcc[3]]) as usize;
        assert_eq!(len1, 4);

        let start2 = 4 + len1;
        let len2 = u32::from_be_bytes([
            avcc[start2],
            avcc[start2 + 1],
            avcc[start2 + 2],
            avcc[start2 + 3],
        ]) as usize;
        assert_eq!(len2, 4);

        assert_eq!(&avcc[4..8], &[0x65, 0xAA, 0xBB, 0xCC]);
        assert_eq!(&avcc[start2 + 4..start2 + 4 + len2], &[0x41, 0xDD, 0xEE, 0xFF]);
    }

    #[test]
    fn test_nal_type_from_header() {
        assert_eq!(NalType::from_header_byte(0x65), NalType::CodedSliceIdr);
        assert_eq!(NalType::from_header_byte(0x67), NalType::Sps);
        assert_eq!(NalType::from_header_byte(0x68), NalType::Pps);
        assert_eq!(NalType::from_header_byte(0x06), NalType::Sei);
        assert_eq!(NalType::from_header_byte(0x41), NalType::CodedSliceNonIdr);
        assert_eq!(NalType::from_header_byte(0x09), NalType::Aud);
    }

    #[test]
    fn test_empty_input() {
        let result = annexb_to_nals(&[]);
        assert!(result.is_err());
    }

    #[test]
    fn test_no_start_code() {
        let data = hex_literal::hex!("65 AA BB CC DD EE FF");
        let result = annexb_to_nals(&data[..]);
        assert!(result.is_err());
    }

    #[test]
    fn test_start_code_at_boundary() {
        let data = hex_literal::hex!("65 AA BB CC 00 00 00 01 67 DD EE");
        let result = annexb_to_nals(&data[..]);
        assert!(result.is_ok());
        let nals = result.unwrap();
        assert_eq!(nals.len(), 1);
        assert_eq!(nals[0].nal_type, NalType::Sps);
    }

    #[test]
    fn test_nalunit_new_empty() {
        let result = NalUnit::new(Bytes::new());
        assert!(result.is_err());
    }

    #[test]
    fn test_nalunit_ref_idc() {
        let nal = NalUnit::new(Bytes::from(vec![0x67])).unwrap();
        assert_eq!(nal.ref_idc, 3);
        assert_eq!(nal.header_byte(), 0x67);

        let nal2 = NalUnit::new(Bytes::from(vec![0x41])).unwrap();
        assert_eq!(nal2.ref_idc, 2);
    }

    #[test]
    fn test_is_vcl_is_idr_is_parameter_set() {
        assert!(NalType::CodedSliceIdr.is_vcl());
        assert!(NalType::CodedSliceIdr.is_idr());
        assert!(NalType::CodedSliceNonIdr.is_vcl());
        assert!(!NalType::CodedSliceNonIdr.is_idr());
        assert!(NalType::Sps.is_parameter_set());
        assert!(NalType::Pps.is_parameter_set());
        assert!(!NalType::Aud.is_vcl());
        assert!(!NalType::Aud.is_parameter_set());
    }

    #[test]
    fn test_find_idr_in_annexb() {
        let data = ANNEXB_DATA;
        let offset = find_idr(data).unwrap();
        assert_eq!(data[offset], 0x00);
        assert_eq!(data[offset + 1], 0x00);
        assert_eq!(data[offset + 3], 0x01);
        assert_eq!(data[offset + 4], 0x65);
    }

    #[test]
    fn test_find_idr_not_found() {
        let data = hex_literal::hex!("00 00 00 01 41 AA BB 00 00 00 01 42 CC DD");
        let result = find_idr(&data[..]);
        assert!(result.is_none());
    }
}
