// SPDX-License-Identifier: GPL-3.0-only
//! Ownership for RustV-SDL byte cursors. The generated slice implementation
//! handles position arithmetic, capacity growth and byte order on every target.
use super::{port, Arc};
use std::sync::{Mutex, MutexGuard};

pub(super) const LIMIT: usize = if cfg!(target_family = "wasm") {
    8 * 1024 * 1024
} else {
    32 * 1024 * 1024
};

// A web instance can hold many handles. Charge the actual backing storage,
// including unused space in growable files, once per allocation.
#[cfg(target_family = "wasm")]
mod budget {
    use std::sync::Mutex;

    static USED: Mutex<usize> = Mutex::new(0);
    const LIMIT: usize = 24 * 1024 * 1024;

    pub(super) fn reserve(bytes: usize) -> Result<(), String> {
        let mut used = USED.lock().unwrap_or_else(|poison| poison.into_inner());
        if bytes > LIMIT - *used {
            return Err("memory streams exceed the 24 MiB web storage limit".into());
        }
        *used += bytes;
        Ok(())
    }

    pub(super) fn release(bytes: usize) {
        *USED.lock().unwrap_or_else(|poison| poison.into_inner()) -= bytes;
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Read,
    Fixed,
    Grow,
}

struct Memory {
    data: Vec<u8>,
    length: usize,
    position: usize,
    limit: usize,
    mode: Mode,
}

#[cfg(target_family = "wasm")]
impl Drop for Memory {
    fn drop(&mut self) {
        budget::release(self.data.len());
    }
}

/// Copies share one file and cursor. No operation holds a lock across an await.
#[derive(Clone)]
pub struct Stream(Arc<Mutex<Memory>>);

impl Memory {
    fn allocate(&mut self, size: usize) -> Result<(), String> {
        let extra = size - self.data.len();
        if extra == 0 {
            return Ok(());
        }
        if size > self.limit {
            return Err(format!("memory stream exceeds {} bytes", self.limit));
        }
        #[cfg(target_family = "wasm")]
        budget::reserve(extra)?;
        if self.data.try_reserve_exact(extra).is_err() {
            #[cfg(target_family = "wasm")]
            budget::release(extra);
            return Err("could not allocate memory stream".into());
        }
        self.data.resize(size, 0);
        Ok(())
    }

    fn remaining(&self) -> usize {
        self.length - self.position
    }

    fn read(&mut self, count: u64) -> Arc<[u8]> {
        let amount = count.min(self.remaining() as u64) as usize;
        let mut result = vec![0; amount];
        let step =
            port::rv_sdl_io_read(&mut result, &self.data[..self.length], self.position as u64);
        self.position = step.p_position as usize;
        debug_assert_eq!(step.p_count as usize, amount);
        result.into()
    }

    fn write(&mut self, data: &[u8], exact: bool) -> Result<u64, String> {
        let grow = self.mode == Mode::Grow;
        if self.mode == Mode::Read {
            return Err("cannot write to a read-only memory stream".into());
        }
        if grow && data.len() > self.data.len() - self.position {
            if data.len() > self.limit - self.position {
                return Err(format!("memory stream exceeds {} bytes", self.limit));
            }
            let size = port::rv_sdl_io_capacity(
                self.data.len() as u64,
                self.position as u64,
                data.len() as u64,
                1024,
                self.limit as u64,
            );
            // The C adapter reserves a spare byte for a possible terminator.
            // RustV bytes have an explicit length and can use the last byte.
            self.allocate(if size == 0 { self.limit } else { size as usize })?;
        } else if !grow && exact && data.len() > self.remaining() {
            return Err("integer does not fit in the remaining stream space".into());
        }
        let step = port::rv_sdl_io_write(
            &mut self.data,
            self.length as u64,
            self.position as u64,
            data,
            grow,
        );
        if step.p_status != 0 && (grow || exact) {
            return Err("memory stream write failed".into());
        }
        self.position = step.p_position as usize;
        self.length = step.p_length as usize;
        Ok(step.p_count)
    }
}

impl Stream {
    pub(crate) fn writer(limit: usize) -> Self {
        Self(Arc::new(Mutex::new(Memory {
            data: Vec::new(),
            length: 0,
            position: 0,
            limit: limit.min(LIMIT),
            mode: Mode::Grow,
        })))
    }

    pub(crate) fn open(data: &[u8], mode: &str, limit: usize) -> Result<Self, String> {
        let mode = match mode {
            "read" => Mode::Read,
            "fixed" => Mode::Fixed,
            "grow" => Mode::Grow,
            _ => return Err("memory stream mode must be read, fixed or grow".into()),
        };
        let stream = Self::writer(limit);
        {
            let mut file = stream.lock();
            file.allocate(data.len())?;
            file.data.copy_from_slice(data);
            file.length = data.len();
            file.mode = mode;
        }
        Ok(stream)
    }

    fn lock(&self) -> MutexGuard<'_, Memory> {
        self.0.lock().unwrap_or_else(|poison| poison.into_inner())
    }

    pub(super) fn tell(&self) -> u64 {
        self.lock().position as u64
    }

    pub(super) fn size(&self) -> u64 {
        self.lock().length as u64
    }

    pub(super) fn seek(&self, offset: i64, origin: &str) -> Result<u64, String> {
        let origin = match origin {
            "start" => 0,
            "current" => 1,
            "end" => 2,
            _ => return Err("seek origin must be start, current or end".into()),
        };
        let mut file = self.lock();
        let next = port::rv_sdl_io_seek(file.length as u64, file.position as u64, offset, origin);
        file.position = usize::try_from(next).map_err(|_| "invalid stream position")?;
        Ok(file.position as u64)
    }

    pub(super) fn contents(&self) -> Arc<[u8]> {
        let file = self.lock();
        Arc::from(&file.data[..file.length])
    }

    pub(super) fn read(&self, count: u64) -> Arc<[u8]> {
        self.lock().read(count)
    }

    pub(super) fn read_exact(&self, count: u64) -> Result<Arc<[u8]>, String> {
        let mut file = self.lock();
        if count > file.remaining() as u64 {
            return Err("not enough bytes remaining in the stream".into());
        }
        Ok(file.read(count))
    }

    pub(super) fn write(&self, data: &[u8]) -> Result<u64, String> {
        self.lock().write(data, false)
    }

    fn word(format: &str, signed: bool) -> Result<(usize, bool), String> {
        let word = port::rv_sdl_io_word(format.as_bytes(), signed);
        if word.p_width == 0 {
            return Err(if signed {
                "expected i8, i16le, i16be, i32le, i32be, i64le or i64be"
            } else {
                "expected u8, u16le, u16be, u32le, u32be, u64le or u64be"
            }
            .into());
        }
        Ok((word.p_width as usize, word.p_big))
    }

    pub(super) fn read_word(&self, format: &str, signed: bool) -> Result<u64, String> {
        let (width, big) = Self::word(format, signed)?;
        let mut file = self.lock();
        if file.remaining() < width {
            return Err(format!("not enough bytes remaining for {format}"));
        }
        let end = file.position + width;
        let value = port::rv_sdl_io_integer(&file.data[file.position..end], big);
        file.position = end;
        Ok(port::rv_sdl_io_extend(value, width as u64, signed))
    }

    pub(super) fn write_word(&self, format: &str, value: u64, signed: bool) -> Result<(), String> {
        let (width, big) = Self::word(format, signed)?;
        if port::rv_sdl_io_extend(value, width as u64, signed) != value {
            return Err(format!("value is out of range for {format}"));
        }
        let mut bytes = [0; 8];
        if !port::rv_sdl_io_put(&mut bytes[..width], value, big) {
            return Err("invalid integer width".into());
        }
        self.lock().write(&bytes[..width], true)?;
        Ok(())
    }
}
