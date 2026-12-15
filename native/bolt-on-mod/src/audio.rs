// SPDX-License-Identifier: GPL-3.0-or-later
//! Plays one checked WAV file through Windows audio. No game audio hook is
//! needed. WAV bytes are read from disk only on the first play of that path
//! and kept in a small process cache, so startup does not read the clip bank.
//! `SND_ASYNC | SND_NODEFAULT` returns at once, so the worker thread never
//! blocks the game.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Lazy WAV byte cache. A path is read once and reused on later plays.
#[derive(Debug, Default)]
pub struct WavCache {
    entries: BTreeMap<PathBuf, Arc<Vec<u8>>>,
    disk_reads: usize,
}

impl WavCache {
    pub fn get(&mut self, path: &Path) -> Result<Arc<Vec<u8>>, i32> {
        let key = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        if let Some(bytes) = self.entries.get(&key) {
            return Ok(Arc::clone(bytes));
        }
        let bytes = std::fs::read(&key).map_err(|_| -1)?;
        self.disk_reads += 1;
        let bytes = Arc::new(bytes);
        self.entries.insert(key, Arc::clone(&bytes));
        Ok(bytes)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Number of files read from disk. A cache hit does not change this.
    pub fn disk_reads(&self) -> usize {
        self.disk_reads
    }
}

static WAV_CACHE: OnceLock<Mutex<WavCache>> = OnceLock::new();

fn cached_wav(path: &Path) -> Result<Arc<Vec<u8>>, i32> {
    let cache = WAV_CACHE.get_or_init(|| Mutex::new(WavCache::default()));
    let mut cache = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    cache.get(path)
}

#[cfg(windows)]
fn play_bytes(bytes: &[u8]) -> Result<(), i32> {
    const SND_ASYNC: u32 = 0x0001;
    const SND_NODEFAULT: u32 = 0x0002;
    const SND_MEMORY: u32 = 0x0004;
    const SND_NOSTOP: u32 = 0x0010;

    #[link(name = "winmm")]
    extern "system" {
        fn PlaySoundW(psz_sound: *const u16, hmod: usize, fdw_sound: u32) -> i32;
    }

    let flags = SND_MEMORY | SND_ASYNC | SND_NODEFAULT | SND_NOSTOP;
    // SAFETY: `bytes` is a valid WAV image. The cache keeps this allocation
    // alive for the process, so Windows can read it after this call returns.
    let ok = unsafe { PlaySoundW(bytes.as_ptr() as *const u16, 0, flags) };
    if ok == 0 {
        Err(-3)
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn play_bytes(_bytes: &[u8]) -> Result<(), i32> {
    Err(2)
}

/// Play a cached WAV file. The first call for a path reads the file; later
/// calls play the cached bytes.
pub fn play_wav(path: &Path) -> Result<(), i32> {
    let bytes = cached_wav(path)?;
    play_bytes(&bytes)
}
