use bytes::Bytes;
use care_core::CodecParams;

/// Builds an AVCDecoderConfigurationRecord (ISO/IEC 14496-15) from codec params.
///
/// Produces the binary record consumed by FLV, MP4, and Matroska containers
/// to initialize an H.264 decoder. Contains SPS and PPS NALs wrapped in
/// the ISO-defined structure with profile/level indicators.
///
/// Layout: configurationVersion (1) + profile_idc + profile_compat (0x00)
/// + level_idc + fixed flags (0xFF, 0xE1) + SPS count/length/data + PPS count/length/data.
pub fn build_avcc_record(params: &CodecParams) -> Bytes {
    let mut buf = Vec::with_capacity(7 + params.sps.len() + 2 + params.pps.len() + 1);

    buf.push(0x01);

    buf.push(params.profile_idc);
    buf.push(0x00);
    buf.push(params.level_idc);

    buf.push(0xFF);

    buf.push(0xE1);

    let sps_len = params.sps.len() as u16;
    buf.extend_from_slice(&sps_len.to_be_bytes());
    buf.extend_from_slice(&params.sps);

    buf.push(0x01);

    let pps_len = params.pps.len() as u16;
    buf.extend_from_slice(&pps_len.to_be_bytes());
    buf.extend_from_slice(&params.pps);

    Bytes::from(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use care_core::CodecParams;

    #[test]
    fn test_build_avcc_record_basic() {
        let sps = hex_literal::hex!("67 42 00 1E 8C 8D 40 50 1E 0F 00 5D CA 80");
        let pps = hex_literal::hex!("68 CE 3C 80");
        let params = CodecParams::from_sps_pps(&sps[..], &pps[..]).unwrap();

        let record = build_avcc_record(&params);

        assert_eq!(record[0], 0x01);
        assert_eq!(record[1], params.profile_idc);
        assert_eq!(record[2], 0x00);
        assert_eq!(record[3], params.level_idc);
        assert_eq!(record[4], 0xFF);
        assert_eq!(record[5], 0xE1);

        let sps_len = u16::from_be_bytes([record[6], record[7]]) as usize;
        assert_eq!(sps_len, sps.len());
        assert_eq!(&record[8..8 + sps_len], &sps[..]);

        let pps_base = 8 + sps_len;
        assert_eq!(record[pps_base], 0x01);
        let pps_len = u16::from_be_bytes([record[pps_base + 1], record[pps_base + 2]]) as usize;
        assert_eq!(pps_len, pps.len());
        assert_eq!(&record[pps_base + 3..], &pps[..]);
    }
}
