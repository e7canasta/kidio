use bytes::Bytes;

/// FLV tag type marker as per the FLV specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FlvTagType {
    Audio = 0x08,
    Video = 0x09,
    Script = 0x12,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameType {
    KeyFrame = 1,
    InterFrame = 2,
    DisposableInterFrame = 3,
    GeneratedKeyFrame = 4,
    CommandFrame = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvcPacketType {
    SequenceHeader = 0,
    NalUnit = 1,
    EndOfSequence = 2,
}

/// A self-contained FLV tag ready for writing to a stream.
///
/// Carries its own `previous_tag_size` so the FLV writer can emit
/// protocol-correct streams without tracking tag history.
///
/// Binary layout (produced by `to_bytes()`):
/// ```text
/// [0]     TagType (u8) = 0x09
/// [1..3]  DataSize (u24, big-endian)
/// [4..6]  Timestamp (u24, big-endian, ms)
/// [7]     TimestampExtended (u8)
/// [8..10] StreamID (u24, always 0)
/// [11..]  Data
/// ```
/// Followed by PreviousTagSize (u32, big-endian).
#[derive(Debug, Clone)]
pub struct FlvTag {
    pub data: Bytes,
    pub timestamp_ms: u32,
    pub is_sequence_header: bool,
    pub is_keyframe: bool,
    pub previous_tag_size: u32,
}

impl FlvTag {
    /// Serializes the tag to the FLV binary format.
    ///
    /// Returns 11 bytes of FLV header + data + 4 bytes of PreviousTagSize.
    pub fn to_bytes(&self) -> Bytes {
        let data_size = self.data.len() as u32;
        let timestamp_ext = (self.timestamp_ms >> 24) as u8;
        let timestamp_low = self.timestamp_ms & 0x00FF_FFFF;

        let mut buf = Vec::with_capacity(11 + self.data.len() + 4);

        buf.push(FlvTagType::Video as u8);

        buf.extend_from_slice(&data_size.to_be_bytes()[1..]);
        buf.extend_from_slice(&timestamp_low.to_be_bytes()[1..]);
        buf.push(timestamp_ext);
        buf.extend_from_slice(&[0x00, 0x00, 0x00]);

        buf.extend_from_slice(&self.data);

        buf.extend_from_slice(&self.previous_tag_size.to_be_bytes());

        Bytes::from(buf)
    }

    pub fn tag_header_size() -> u32 {
        11
    }

    pub fn calc_previous_tag_size(prev_data_len: u32) -> u32 {
        if prev_data_len == 0 {
            0
        } else {
            11 + prev_data_len
        }
    }
}

#[derive(Debug, Clone)]
pub struct AudioTag {
    pub data: Bytes,
    pub timestamp_ms: u32,
    pub sound_format: u8,
    pub sound_rate: u8,
    pub sound_size: u8,
    pub sound_type: u8,
}

#[derive(Debug, Clone)]
pub struct VideoTag {
    pub data: Bytes,
    pub timestamp_ms: u32,
    pub frame_type: FrameType,
    pub avc_packet_type: AvcPacketType,
    pub composition_time: i32,
}
