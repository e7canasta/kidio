use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PixelFormat {
    Yuv420p,
    Nv12,
    Rgb8,
    Rgba8,
    Bgr8,
    Gray8,
}

impl PixelFormat {
    pub fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Yuv420p => 1,
            Self::Nv12 => 1,
            Self::Rgb8 => 3,
            Self::Rgba8 => 4,
            Self::Bgr8 => 3,
            Self::Gray8 => 1,
        }
    }

    pub fn channels(self) -> usize {
        match self {
            Self::Yuv420p => 3,
            Self::Nv12 => 3,
            Self::Rgb8 => 3,
            Self::Rgba8 => 4,
            Self::Bgr8 => 3,
            Self::Gray8 => 1,
        }
    }

    pub fn frame_size(self, width: u32, height: u32) -> usize {
        match self {
            Self::Yuv420p => (width as usize * height as usize * 3) / 2,
            Self::Nv12 => (width as usize * height as usize * 3) / 2,
            Self::Rgb8 => width as usize * height as usize * 3,
            Self::Rgba8 => width as usize * height as usize * 4,
            Self::Bgr8 => width as usize * height as usize * 3,
            Self::Gray8 => width as usize * height as usize,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

impl Resolution {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(i64);

impl Timestamp {
    pub const fn from_micros(us: i64) -> Self {
        Self(us)
    }

    pub const fn from_millis(ms: i64) -> Self {
        Self(ms * 1000)
    }

    pub const fn from_nanos(ns: i64) -> Self {
        Self(ns / 1000)
    }

    pub const fn as_micros(self) -> i64 {
        self.0
    }

    pub const fn as_millis(self) -> i64 {
        self.0 / 1000
    }

    pub const fn duration_since(self, earlier: Timestamp) -> i64 {
        self.0 - earlier.0
    }
}
