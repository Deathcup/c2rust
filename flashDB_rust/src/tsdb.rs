use crate::storage::{ensure_dir, read_exact, read_i32, read_u32, remove_dir_if_exists, write_u32};
use crate::{Error, Result};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TslStatus {
    Unused,
    PreWrite,
    Write,
    UserStatus1,
    Deleted,
    UserStatus2,
}

impl TslStatus {
    fn to_byte(self) -> u8 {
        match self {
            TslStatus::Unused => 0,
            TslStatus::PreWrite => 1,
            TslStatus::Write => 2,
            TslStatus::UserStatus1 => 3,
            TslStatus::Deleted => 4,
            TslStatus::UserStatus2 => 5,
        }
    }

    fn from_byte(byte: u8) -> Result<Self> {
        match byte {
            0 => Ok(TslStatus::Unused),
            1 => Ok(TslStatus::PreWrite),
            2 => Ok(TslStatus::Write),
            3 => Ok(TslStatus::UserStatus1),
            4 => Ok(TslStatus::Deleted),
            5 => Ok(TslStatus::UserStatus2),
            _ => Err(Error::InvalidData),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TslRecord {
    pub time: i32,
    pub status: TslStatus,
    pub data: Vec<u8>,
    pub index_addr: u32,
    pub log_addr: u32,
}

#[derive(Debug, Clone)]
pub struct TimeSeriesDb {
    path: PathBuf,
    name: String,
    max_len: usize,
    records: Vec<TslRecord>,
    next_time: i32,
    pub sec_size: u32,
    pub max_size: u32,
    pub rollover: bool,
    pub file_mode: bool,
    pub init_ok: bool,
}

impl TimeSeriesDb {
    pub fn new(name: impl Into<String>, path: impl AsRef<Path>, max_len: usize) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            name: name.into(),
            max_len,
            records: Vec::new(),
            next_time: 0,
            sec_size: 4096,
            max_size: 4096 * 16,
            rollover: true,
            file_mode: true,
            init_ok: false,
        }
    }

    pub fn open(path: impl AsRef<Path>, max_len: usize) -> Result<Self> {
        let mut db = Self::new("ts", path, max_len);
        db.init()?;
        Ok(db)
    }

    pub fn init(&mut self) -> Result<()> {
        ensure_dir(&self.path)?;
        self.records = read_ts_file(&self.data_file())?;
        self.next_time = self
            .records
            .iter()
            .map(|record| record.time)
            .max()
            .unwrap_or(0);
        self.init_ok = true;
        Ok(())
    }

    pub fn deinit(&mut self) -> Result<()> {
        self.flush()?;
        self.init_ok = false;
        Ok(())
    }

    pub fn set_sector_size(&mut self, sec_size: u32) {
        self.sec_size = sec_size.max(1);
        self.max_size = self.max_size.max(self.sec_size);
    }

    pub fn set_max_size(&mut self, max_size: u32) {
        self.max_size = max_size.max(self.sec_size);
    }

    pub fn set_file_mode(&mut self, file_mode: bool) {
        self.file_mode = file_mode;
    }

    pub fn set_rollover(&mut self, rollover: bool) {
        self.rollover = rollover;
    }

    pub fn last_time(&self) -> i32 {
        self.records
            .iter()
            .map(|record| record.time)
            .max()
            .unwrap_or(0)
    }

    pub fn append(&mut self, data: &[u8]) -> Result<()> {
        self.next_time = self.next_time.saturating_add(2);
        self.append_with_ts(self.next_time, data)
    }

    pub fn append_with_ts(&mut self, time: i32, data: &[u8]) -> Result<()> {
        if data.len() > self.max_len {
            return Err(Error::SavedFull);
        }
        if self.estimated_size_with(data) > self.max_size as usize {
            if self.rollover && !self.records.is_empty() {
                self.records.remove(0);
            } else {
                return Err(Error::SavedFull);
            }
        }
        let index = self.records.len() as u32;
        self.records.push(TslRecord {
            time,
            status: TslStatus::Write,
            data: data.to_vec(),
            index_addr: self.sec_size + index * 32,
            log_addr: self.sec_size * 2 + index * 128,
        });
        self.next_time = self.next_time.max(time);
        self.flush()
    }

    pub fn iter(&self) -> impl Iterator<Item = &TslRecord> {
        self.records.iter()
    }

    pub fn iter_reverse(&self) -> impl Iterator<Item = &TslRecord> {
        self.records.iter().rev()
    }

    pub fn iter_by_time(&self, from: i32, to: i32) -> impl Iterator<Item = &TslRecord> {
        self.records
            .iter()
            .filter(move |record| record.time >= from && record.time <= to)
    }

    pub fn query_count(&self, from: i32, to: i32, status: TslStatus) -> usize {
        self.iter_by_time(from, to)
            .filter(|record| record.status == status)
            .count()
    }

    pub fn set_status_at_index(&mut self, index: usize, status: TslStatus) -> Result<()> {
        let record = self.records.get_mut(index).ok_or(Error::NotFound)?;
        record.status = status;
        self.flush()
    }

    pub fn set_status_by_time(&mut self, time: i32, status: TslStatus) -> Result<()> {
        let record = self
            .records
            .iter_mut()
            .find(|record| record.time == time)
            .ok_or(Error::NotFound)?;
        record.status = status;
        self.flush()
    }

    pub fn clean(&mut self) -> Result<()> {
        self.records.clear();
        self.next_time = 0;
        self.flush()
    }

    pub fn reset_storage(&mut self) -> Result<()> {
        self.records.clear();
        self.next_time = 0;
        remove_dir_if_exists(&self.path)?;
        ensure_dir(&self.path)?;
        self.flush()
    }

    pub fn max_blob_count(&self) -> usize {
        let per = (32 + self.max_len).max(1);
        (self.max_size as usize / per).max(1)
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    fn data_file(&self) -> PathBuf {
        self.path.join("ts.db")
    }

    fn flush(&self) -> Result<()> {
        write_ts_file(&self.data_file(), &self.records)
    }

    fn estimated_size_with(&self, data: &[u8]) -> usize {
        64 + self
            .records
            .iter()
            .map(|record| 32 + record.data.len())
            .sum::<usize>()
            + 32
            + data.len()
    }
}

fn write_ts_file(path: &Path, records: &[TslRecord]) -> Result<()> {
    let mut out = b"FTS2".to_vec();
    write_u32(&mut out, records.len());
    for record in records {
        out.extend_from_slice(&record.time.to_le_bytes());
        out.push(record.status.to_byte());
        out.extend_from_slice(&record.index_addr.to_le_bytes());
        out.extend_from_slice(&record.log_addr.to_le_bytes());
        write_u32(&mut out, record.data.len());
        out.extend_from_slice(&record.data);
    }
    fs::write(path, out).map_err(|_| Error::WriteErr)
}

fn read_ts_file(path: &Path) -> Result<Vec<TslRecord>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let bytes = fs::read(path).map_err(|_| Error::ReadErr)?;
    if bytes.len() < 8 || &bytes[..4] != b"FTS2" {
        return Err(Error::InvalidData);
    }
    let mut pos = 4;
    let count = read_u32(&bytes, &mut pos)?;
    let mut records = Vec::with_capacity(count);
    for _ in 0..count {
        let time = read_i32(&bytes, &mut pos)?;
        let status = *read_exact(&bytes, &mut pos, 1)?
            .first()
            .ok_or(Error::InvalidData)?;
        let mut index_addr = [0; 4];
        index_addr.copy_from_slice(read_exact(&bytes, &mut pos, 4)?);
        let mut log_addr = [0; 4];
        log_addr.copy_from_slice(read_exact(&bytes, &mut pos, 4)?);
        let len = read_u32(&bytes, &mut pos)?;
        let data = read_exact(&bytes, &mut pos, len)?;
        records.push(TslRecord {
            time,
            status: TslStatus::from_byte(status)?,
            data: data.to_vec(),
            index_addr: u32::from_le_bytes(index_addr),
            log_addr: u32::from_le_bytes(log_addr),
        });
    }
    Ok(records)
}
