use thiserror::Error;

#[derive(Error, Debug)]
pub enum CareError {
    #[error("NAL error: {0}")]
    Nal(String),

    #[error("codec error: {0}")]
    Codec(String),

    #[error("source error: {0}")]
    Source(String),

    #[error("serve error: {0}")]
    Serve(String),

    #[error("configuration error: {0}")]
    Config(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("event error: {0}")]
    Event(String),

    #[error("SHM error: {0}")]
    Shm(String),

    #[error("mux error: {0}")]
    Mux(String),

    #[error("record error: {0}")]
    Record(String),
}

pub type CareResult<T> = Result<T, CareError>;
