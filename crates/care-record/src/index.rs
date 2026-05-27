use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

pub struct IndexEntry {
    pub offset_ms: u64,
    pub file_pos: u64,
    pub data_size: u32,
    pub is_keyframe: bool,
}

const ENTRY_SIZE: usize = 24;

impl IndexEntry {
    pub fn to_bytes(&self) -> [u8; ENTRY_SIZE] {
        let mut buf = [0u8; ENTRY_SIZE];
        buf[0..8].copy_from_slice(&self.offset_ms.to_le_bytes());
        buf[8..16].copy_from_slice(&self.file_pos.to_le_bytes());
        buf[16..20].copy_from_slice(&self.data_size.to_le_bytes());
        let flags: u32 = if self.is_keyframe { 1 } else { 0 };
        buf[20..24].copy_from_slice(&flags.to_le_bytes());
        buf
    }

    pub fn from_bytes(buf: &[u8; ENTRY_SIZE]) -> Self {
        Self {
            offset_ms: u64::from_le_bytes(buf[0..8].try_into().expect("slice is exactly 8 bytes")),
            file_pos: u64::from_le_bytes(buf[8..16].try_into().expect("slice is exactly 8 bytes")),
            data_size: u32::from_le_bytes(buf[16..20].try_into().expect("slice is exactly 4 bytes")),
            is_keyframe: u32::from_le_bytes(buf[20..24].try_into().expect("slice is exactly 4 bytes")) & 1 == 1,
        }
    }
}

pub struct IndexWriter {
    _path: PathBuf,
    file: std::fs::File,
}

impl IndexWriter {
    pub fn new(path: PathBuf) -> std::io::Result<Self> {
        let file = std::fs::File::create(&path)?;
        Ok(Self { _path: path, file })
    }

    pub fn write_entry(&mut self, entry: &IndexEntry) -> std::io::Result<()> {
        use std::io::Write;
        self.file.write_all(&entry.to_bytes())
    }

    pub fn flush(&mut self) -> std::io::Result<()> {
        use std::io::Write;
        self.file.flush()
    }
}

pub struct IndexReader {
    _path: PathBuf,
    file: std::fs::File,
    file_len: u64,
}

impl IndexReader {
    pub fn open(path: PathBuf) -> std::io::Result<Self> {
        let file = std::fs::File::open(&path)?;
        let file_len = file.metadata()?.len();
        Ok(Self {
            _path: path,
            file,
            file_len,
        })
    }

    pub fn entry_count(&self) -> u64 {
        self.file_len / ENTRY_SIZE as u64
    }

    pub fn read_entry(&mut self, index: u64) -> std::io::Result<Option<IndexEntry>> {
        let offset = index * ENTRY_SIZE as u64;
        if offset + ENTRY_SIZE as u64 > self.file_len {
            return Ok(None);
        }
        let mut buf = [0u8; ENTRY_SIZE];
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.read_exact(&mut buf)?;
        Ok(Some(IndexEntry::from_bytes(&buf)))
    }
}
