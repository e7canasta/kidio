pub mod config;
pub mod error;
pub mod frame;
pub mod nal;
pub mod types;

pub use error::{CareError, CareResult};
pub use frame::{CodecParams, Frame, FrameKind, FrameMeta};
pub use nal::{NalType, NalUnit, annexb_to_nals, find_idr, nals_to_annexb, nals_to_avcc};
pub use types::{PixelFormat, Resolution, Timestamp};
