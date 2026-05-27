use std::path::PathBuf;

use bytes::Bytes;
use care_core::{CareError, CareResult, Frame, FrameMeta};

use crate::index::IndexReader;

/// Reads H.264 frames from a recorded segment via the binary index.
///
/// Provides O(1) random access by frame number. Use `read_frame(n)` for
/// direct seek, or `read_all_frames()` to read the entire segment.
pub struct SegmentReader {
    data_path: PathBuf,
    idx_reader: IndexReader,
}

impl SegmentReader {
    pub fn open(h264_path: PathBuf, idx_path: PathBuf) -> CareResult<Self> {
        let idx_reader = IndexReader::open(idx_path).map_err(CareError::Io)?;
        Ok(Self {
            data_path: h264_path,
            idx_reader,
        })
    }

    pub fn frame_count(&self) -> u64 {
        self.idx_reader.entry_count()
    }

    pub fn read_frame(&mut self, frame_index: u64) -> CareResult<Option<Frame>> {
        let entry = self
            .idx_reader
            .read_entry(frame_index)
            .map_err(CareError::Io)?;

        let entry = match entry {
            Some(e) => e,
            None => return Ok(None),
        };

        let mut file =
            std::fs::File::open(&self.data_path).map_err(CareError::Io)?;

        use std::io::{Read, Seek, SeekFrom};
        file.seek(SeekFrom::Start(entry.file_pos))
            .map_err(CareError::Io)?;

        let mut buf = vec![0u8; entry.data_size as usize];
        file.read_exact(&mut buf)
            .map_err(CareError::Io)?;

        let meta = FrameMeta {
            pts: (entry.offset_ms * 1000) as i64,
            dts: (entry.offset_ms * 1000) as i64,
            is_keyframe: entry.is_keyframe,
            wall_clock_ns: 0,
            sequence: frame_index,
            has_new_params: false,
            source_latency_us: 0,
        };

        let frame = Frame::from_h264_annexb(Bytes::from(buf), meta, None);

        Ok(Some(frame))
    }

    pub fn read_all_frames(&mut self) -> CareResult<Vec<Frame>> {
        let count = self.frame_count();
        let mut frames = Vec::with_capacity(count as usize);
        for i in 0..count {
            if let Some(frame) = self.read_frame(i)? {
                frames.push(frame);
            }
        }
        Ok(frames)
    }
}
