use crate::storage::{ensure_dir, read_exact, read_u32, remove_dir_if_exists, write_u32};
use crate::{Error, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const KV_NAME_MAX: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kv {
    pub name: String,
    pub value: Vec<u8>,
    pub addr: u32,
    pub saved_data_size: usize,
    pub is_changed: bool,
}

#[derive(Debug, Clone)]
pub struct KvDb {
    path: PathBuf,
    name: String,
    values: BTreeMap<String, Vec<u8>>,
    pub sec_size: u32,
    pub max_size: u32,
    pub oldest_addr: u32,
    pub file_mode: bool,
    pub init_ok: bool,
}

impl KvDb {
    pub fn new(name: impl Into<String>, path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            name: name.into(),
            values: BTreeMap::new(),
            sec_size: 4096,
            max_size: 4096 * 4,
            oldest_addr: 0,
            file_mode: true,
            init_ok: false,
        }
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let mut db = Self::new("kv", path);
        db.init(None)?;
        Ok(db)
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

    pub fn init(&mut self, defaults: Option<&[(&str, &[u8])]>) -> Result<()> {
        ensure_dir(&self.path)?;
        self.values = read_kv_file(&self.data_file())?;
        self.init_ok = true;
        if let Some(defaults) = defaults {
            self.set_defaults(defaults)?;
        }
        Ok(())
    }

    pub fn deinit(&mut self) -> Result<()> {
        self.flush()?;
        self.init_ok = false;
        Ok(())
    }

    pub fn check(&self) -> Result<()> {
        if self.init_ok {
            Ok(())
        } else {
            Err(Error::InitFailed)
        }
    }

    pub fn reset_storage(&mut self) -> Result<()> {
        self.values.clear();
        remove_dir_if_exists(&self.path)?;
        ensure_dir(&self.path)?;
        self.flush()
    }

    pub fn set_string(&mut self, key: &str, value: &str) -> Result<()> {
        self.set_blob(key, value.as_bytes())
    }

    pub fn get_string(&self, key: &str) -> Option<String> {
        self.values
            .get(key)
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
    }

    pub fn set_blob(&mut self, key: &str, value: &[u8]) -> Result<()> {
        validate_key(key)?;
        if self.estimated_size_with(key, value) > self.max_size as usize {
            return Err(Error::SavedFull);
        }
        self.values.insert(key.to_string(), value.to_vec());
        self.flush()
    }

    pub fn get_blob(&self, key: &str) -> Option<Vec<u8>> {
        self.values.get(key).cloned()
    }

    pub fn delete(&mut self, key: &str) -> Result<()> {
        self.values.remove(key);
        self.flush()
    }

    pub fn get_obj(&self, key: &str) -> Option<Kv> {
        self.values.get(key).map(|value| Kv {
            name: key.to_string(),
            value: value.clone(),
            addr: self.addr_for_key(key),
            saved_data_size: value.len(),
            is_changed: false,
        })
    }

    pub fn set_defaults(&mut self, defaults: &[(&str, &[u8])]) -> Result<()> {
        for (key, value) in defaults {
            validate_key(key)?;
            self.values
                .entry((*key).to_string())
                .or_insert_with(|| value.to_vec());
        }
        self.flush()
    }

    pub fn clear_to_defaults(&mut self, defaults: &[(&str, &[u8])]) -> Result<()> {
        self.values.clear();
        for (key, value) in defaults {
            validate_key(key)?;
            self.values.insert((*key).to_string(), value.to_vec());
        }
        self.flush()
    }

    pub fn iter(&self) -> KvIterator {
        let items = self
            .values
            .iter()
            .map(|(name, value)| Kv {
                name: name.clone(),
                value: value.clone(),
                addr: self.addr_for_key(name),
                saved_data_size: value.len(),
                is_changed: false,
            })
            .collect();
        KvIterator { items, index: 0 }
    }

    pub fn iter_keys(&self) -> Vec<String> {
        self.values.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    fn data_file(&self) -> PathBuf {
        self.path.join("kv.db")
    }

    fn flush(&self) -> Result<()> {
        write_kv_file(&self.data_file(), &self.values)
    }

    fn estimated_size_with(&self, key: &str, value: &[u8]) -> usize {
        let mut total = 32;
        for (k, v) in &self.values {
            if k == key {
                continue;
            }
            total += 32 + k.len() + v.len();
        }
        total + 32 + key.len() + value.len()
    }

    fn addr_for_key(&self, key: &str) -> u32 {
        let mut addr = self.sec_size;
        for existing in self.values.keys() {
            if existing == key {
                return addr;
            }
            addr = addr.wrapping_add(64);
        }
        addr
    }
}

#[derive(Debug, Clone)]
pub struct KvIterator {
    items: Vec<Kv>,
    index: usize,
}

impl Iterator for KvIterator {
    type Item = Kv;

    fn next(&mut self) -> Option<Self::Item> {
        let item = self.items.get(self.index).cloned();
        self.index += usize::from(item.is_some());
        item
    }
}

fn validate_key(key: &str) -> Result<()> {
    if key.is_empty() || key.len() >= KV_NAME_MAX {
        Err(Error::KeyName)
    } else {
        Ok(())
    }
}

fn write_kv_file(path: &Path, values: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    let mut out = b"FKV2".to_vec();
    write_u32(&mut out, values.len());
    for (key, value) in values {
        write_u32(&mut out, key.len());
        out.extend_from_slice(key.as_bytes());
        write_u32(&mut out, value.len());
        out.extend_from_slice(value);
    }
    fs::write(path, out).map_err(|_| Error::WriteErr)
}

fn read_kv_file(path: &Path) -> Result<BTreeMap<String, Vec<u8>>> {
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let bytes = fs::read(path).map_err(|_| Error::ReadErr)?;
    if bytes.len() < 8 || &bytes[..4] != b"FKV2" {
        return Err(Error::InvalidData);
    }
    let mut pos = 4;
    let count = read_u32(&bytes, &mut pos)?;
    let mut values = BTreeMap::new();
    for _ in 0..count {
        let key_len = read_u32(&bytes, &mut pos)?;
        let key = read_exact(&bytes, &mut pos, key_len)?;
        let value_len = read_u32(&bytes, &mut pos)?;
        let value = read_exact(&bytes, &mut pos, value_len)?;
        let key = String::from_utf8(key.to_vec()).map_err(|_| Error::InvalidData)?;
        values.insert(key, value.to_vec());
    }
    Ok(values)
}
