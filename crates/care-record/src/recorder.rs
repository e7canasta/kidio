use std::path::PathBuf;

use care_core::{CareError, CareResult, Frame};
use jiff::Zoned;
use tokio::fs::{self, File};
use tokio::io::AsyncWriteExt;

use crate::index::{IndexEntry, IndexWriter};

#[derive(Debug, Clone)]
pub struct RecorderStats {
    pub segments_written: u64,
    pub frames_written: u64,
    pub bytes_written: u64,
    pub current_segment_duration_secs: f64,
}

impl Default for RecorderStats {
    fn default() -> Self {
        Self {
            segments_written: 0,
            frames_written: 0,
            bytes_written: 0,
            current_segment_duration_secs: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SegmentInfo {
    pub path: PathBuf,
    pub start_time_secs: u64,
    pub frame_count: u64,
    pub byte_size: u64,
    pub duration_secs: f64,
}

#[allow(dead_code)]
struct CurrentSegment {
    h264_file: File,
    h264_path: PathBuf,
    idx_writer: IndexWriter,
    idx_path: PathBuf,
    start_time_secs: i64,
    start_pts_us: Option<i64>,
    frame_count: u64,
    bytes_written: u64,
    date_hour: String,
}

/// Records H.264 frames to disk in hour-rotating segments.
///
/// Filesystem layout:
/// ```text
/// {base_dir}/{stream_id}/
///   YYYY-MM-DD/
///     HH_MM_SS.h264  — AnnexB byte stream (append-only)
///     HH_MM_SS.idx   — Binary index for O(1) frame seeking (24B/entry)
/// ```
///
/// SPS/PPS are automatically prepended when `FrameMeta::has_new_params`
/// is true (first frame and codec parameter changes).
///
/// Not thread-safe. Use from a single async task.
pub struct Recorder {
    base_dir: PathBuf,
    stream_id: String,
    current_segment: Option<CurrentSegment>,
    segments_written: u64,
    frames_written: u64,
    bytes_written: u64,
}

fn format_zoned(z: &Zoned) -> (String, String) {
    let date = format!(
        "{:04}-{:02}-{:02}",
        z.year(),
        z.month() as u8,
        z.day()
    );
    let time = format!(
        "{:02}_{:02}_{:02}",
        z.hour(),
        z.minute(),
        z.second()
    );
    (date, time)
}

impl Recorder {
    /// Creates a new `Recorder` that will write to `{base_dir}/{stream_id}/`.
    ///
    /// The directory tree is created if it doesn't exist.
    pub async fn new(base_dir: PathBuf, stream_id: &str) -> CareResult<Self> {
        let stream_dir = base_dir.join(stream_id);
        fs::create_dir_all(&stream_dir)
            .await
            .map_err(CareError::Io)?;

        Ok(Self {
            base_dir,
            stream_id: stream_id.to_string(),
            current_segment: None,
            segments_written: 0,
            frames_written: 0,
            bytes_written: 0,
        })
    }

    /// Writes a compressed H.264 frame to the current segment.
    ///
    /// Rotates to a new segment if the hour has changed since the last write.
    /// Prepends SPS/PPS when `frame.meta.has_new_params` is true.
    /// Writes an index entry for O(1) later retrieval.
    ///
    /// # Errors
    /// Returns `CareError::Record` if the frame is a raw (uncompressed) format.
    pub async fn record(&mut self, frame: &Frame) -> CareResult<()> {
        if !frame.is_compressed() {
            return Err(CareError::Record(
                "cannot record raw frame; only compressed H.264 frames are supported".into(),
            ));
        }

        let now = Zoned::now();
        let current_date_hour = format!(
            "{:04}{:02}{:02}T{:02}",
            now.year(),
            now.month() as u8,
            now.day(),
            now.hour()
        );

        let rotate = match &self.current_segment {
            Some(seg) => seg.date_hour != current_date_hour,
            None => true,
        };

        if rotate {
            self.rotate_segment(&now).await?;
        }

        let seg = self
            .current_segment
            .as_mut()
            .expect("current_segment is always Some after rotation");

        if seg.start_pts_us.is_none() {
            seg.start_pts_us = Some(frame.meta.pts);
        }

        let offset_us = frame
            .meta
            .pts
            .saturating_sub(seg.start_pts_us.unwrap_or(0));
        let offset_ms = (offset_us / 1000) as u64;

        let annexb_data = match frame.to_annexb() {
            Ok(cow) => cow.into_owned(),
            Err(_) => {
                return Err(CareError::Record(
                    "failed to convert frame to AnnexB".into(),
                ))
            }
        };

        let mut sps_pps_buf: Vec<u8> = Vec::new();

        if frame.meta.has_new_params
            && let Some(ref params) = frame.codec_params {
                sps_pps_buf.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
                sps_pps_buf.extend_from_slice(&params.sps);
                sps_pps_buf.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
                sps_pps_buf.extend_from_slice(&params.pps);

                seg.h264_file
                    .write_all(&sps_pps_buf)
                    .await
                    .map_err(CareError::Io)?;
                seg.bytes_written += sps_pps_buf.len() as u64;
                self.bytes_written += sps_pps_buf.len() as u64;
            }

        let file_pos = seg.bytes_written;
        seg.h264_file
            .write_all(&annexb_data)
            .await
            .map_err(CareError::Io)?;
        seg.bytes_written += annexb_data.len() as u64;
        self.bytes_written += annexb_data.len() as u64;

        let data_size = annexb_data.len() as u32;

        let entry = IndexEntry {
            offset_ms,
            file_pos,
            data_size,
            is_keyframe: frame.meta.is_keyframe,
        };

        seg.idx_writer
            .write_entry(&entry)
            .map_err(CareError::Io)?;
        seg.idx_writer.flush().map_err(CareError::Io)?;

        seg.frame_count += 1;
        self.frames_written += 1;

        Ok(())
    }

    async fn rotate_segment(&mut self, now: &Zoned) -> CareResult<()> {
        if let Some(ref mut seg) = self.current_segment {
            seg.idx_writer.flush().map_err(CareError::Io)?;
        }

        let (date_dir, seg_name) = format_zoned(now);
        let date_path = self.base_dir.join(&self.stream_id).join(&date_dir);
        fs::create_dir_all(&date_path)
            .await
            .map_err(CareError::Io)?;

        let h264_path = date_path.join(format!("{}.h264", seg_name));
        let idx_path = date_path.join(format!("{}.idx", seg_name));

        let h264_file = File::create(&h264_path)
            .await
            .map_err(CareError::Io)?;
        let idx_writer = IndexWriter::new(idx_path.clone()).map_err(CareError::Io)?;

        let start_secs = now.timestamp().as_second();
        let date_hour = format!(
            "{:04}{:02}{:02}T{:02}",
            now.year(),
            now.month() as u8,
            now.day(),
            now.hour()
        );

        self.current_segment = Some(CurrentSegment {
            h264_file,
            h264_path,
            idx_writer,
            idx_path,
            start_time_secs: start_secs,
            start_pts_us: None,
            frame_count: 0,
            bytes_written: 0,
            date_hour,
        });
        self.segments_written += 1;

        Ok(())
    }

    pub async fn list_segments(&self) -> CareResult<Vec<SegmentInfo>> {
        let stream_dir = self.base_dir.join(&self.stream_id);
        let mut segments = Vec::new();

        if !stream_dir.exists() {
            return Ok(segments);
        }

        let mut date_entries = fs::read_dir(&stream_dir)
            .await
            .map_err(CareError::Io)?;

        while let Some(entry) = date_entries
            .next_entry()
            .await
            .map_err(CareError::Io)?
        {
            if !entry.file_type().await.map_err(CareError::Io)?.is_dir() {
                continue;
            }

            let dir_path = entry.path();
            let mut h264_entries =
                fs::read_dir(&dir_path).await.map_err(CareError::Io)?;

            while let Some(file_entry) = h264_entries
                .next_entry()
                .await
                .map_err(CareError::Io)?
            {
                let path = file_entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("h264") {
                    let metadata =
                        fs::metadata(&path).await.map_err(CareError::Io)?;
                    let idx_path = path.with_extension("idx");
                    let frame_count = if idx_path.exists() {
                        let idx_meta = fs::metadata(&idx_path)
                            .await
                            .map_err(CareError::Io)?;
                        idx_meta.len() / 24
                    } else {
                        0
                    };

                    let stem = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("00_00_00");
                    let parts: Vec<&str> = stem.split('_').collect();
                    let secs: u64 = if parts.len() == 3 {
                        let h: u64 = parts[0].parse().unwrap_or(0);
                        let m: u64 = parts[1].parse().unwrap_or(0);
                        let s: u64 = parts[2].parse().unwrap_or(0);
                        h * 3600 + m * 60 + s
                    } else {
                        0
                    };

                    segments.push(SegmentInfo {
                        path,
                        start_time_secs: secs,
                        frame_count,
                        byte_size: metadata.len(),
                        duration_secs: 0.0,
                    });
                }
            }
        }

        segments.sort_by_key(|s| s.start_time_secs);
        Ok(segments)
    }

    pub fn stats(&self) -> RecorderStats {
        let duration = self
            .current_segment
            .as_ref()
            .map(|seg| {
                let now = Zoned::now();
                let now_secs = now.timestamp().as_second();
                (now_secs.saturating_sub(seg.start_time_secs)) as f64
            })
            .unwrap_or(0.0);

        RecorderStats {
            segments_written: self.segments_written,
            frames_written: self.frames_written,
            bytes_written: self.bytes_written,
            current_segment_duration_secs: duration,
        }
    }
}
