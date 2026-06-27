use crate::{Error, Result};
use std::fs;
use std::path::Path;

pub fn write_u32(buf: &mut Vec<u8>, value: usize) {
    buf.extend_from_slice(&(value as u32).to_le_bytes());
}

pub fn read_u32(bytes: &[u8], pos: &mut usize) -> Result<usize> {
    if bytes.len().saturating_sub(*pos) < 4 {
        return Err(Error::InvalidData);
    }
    let mut raw = [0; 4];
    raw.copy_from_slice(&bytes[*pos..*pos + 4]);
    *pos += 4;
    Ok(u32::from_le_bytes(raw) as usize)
}

pub fn read_i32(bytes: &[u8], pos: &mut usize) -> Result<i32> {
    if bytes.len().saturating_sub(*pos) < 4 {
        return Err(Error::InvalidData);
    }
    let mut raw = [0; 4];
    raw.copy_from_slice(&bytes[*pos..*pos + 4]);
    *pos += 4;
    Ok(i32::from_le_bytes(raw))
}

pub fn read_exact<'a>(bytes: &'a [u8], pos: &mut usize, len: usize) -> Result<&'a [u8]> {
    if bytes.len().saturating_sub(*pos) < len {
        return Err(Error::InvalidData);
    }
    let out = &bytes[*pos..*pos + len];
    *pos += len;
    Ok(out)
}

pub fn ensure_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|_| Error::InitFailed)
}

pub fn remove_dir_if_exists(path: &Path) -> Result<()> {
    if path.exists() {
        fs::remove_dir_all(path).map_err(|_| Error::EraseErr)?;
    }
    Ok(())
}
