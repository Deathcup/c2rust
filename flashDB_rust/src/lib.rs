pub mod crc;
pub mod kvdb;
mod storage;
pub mod tsdb;

pub use crc::calc_crc32;
pub use kvdb::{Kv, KvDb, KvIterator, KV_NAME_MAX};
pub use tsdb::{TimeSeriesDb, TslRecord, TslStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    NoErr,
    EraseErr,
    ReadErr,
    WriteErr,
    PartNotFound,
    KeyName,
    KeyNameExist,
    SavedFull,
    InitFailed,
    NotFound,
    InvalidData,
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Error::WriteErr
    }
}

#[derive(Debug, Clone)]
pub struct Blob {
    data: Vec<u8>,
}

impl Blob {
    pub fn new(data: impl AsRef<[u8]>) -> Self {
        Self {
            data: data.as_ref().to_vec(),
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}
