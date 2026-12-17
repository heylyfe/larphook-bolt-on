// SPDX-License-Identifier: GPL-3.0-or-later
//! Plays one checked WAV file through Windows audio. No game audio hook is
//! needed. WAV bytes are read from disk only on preload or first play and kept
//! in a bounded least-recently-used process cache, so startup does not read the
//! clip bank and the cache can never grow past its budget.
//! `SND_ASYNC | SND_NODEFAULT` returns at once, so the worker thread never
//! blocks the game.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Fixed upper bound for WAV bytes held in the process cache: 8 MiB.
pub const WAV_CACHE_BUDGET_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug)]
struct CacheEntry {
    bytes: Arc<Vec<u8>>,
    last_use: u64,
}

/// Lazy WAV byte cache. A path is read once and reused on later plays. When a
/// new clip would pass the byte budget, the least-recently-used entries are
/// evicted and one log line is queued for each eviction.
#[derive(Debug)]
pub struct WavCache {
    entries: BTreeMap<PathBuf, CacheEntry>,
    bytes: usize,
    budget_bytes: usize,
    clock: u64,
    disk_reads: usize,
    hits: usize,
    evictions: usize,
    pending_log: Vec<String>,
}

impl Default for WavCache {
    fn default() -> Self {
        Self::with_budget(WAV_CACHE_BUDGET_BYTES)
    }
}

impl WavCache {
    pub fn with_budget(budget_bytes: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            bytes: 0,
            budget_bytes,
            clock: 0,
            disk_reads: 0,
            hits: 0,
            evictions: 0,
            pending_log: Vec::new(),
        }
    }

    fn touch(&mut self, key: &Path) -> Option<Arc<Vec<u8>>> {
        self.clock = self.clock.wrapping_add(1);
        let clock = self.clock;
        if let Some(entry) = self.entries.get_mut(key) {
            entry.last_use = clock;
            self.hits += 1;
            Some(Arc::clone(&entry.bytes))
        } else {
            None
        }
    }

    fn evict_for(&mut self, need: usize, inserting: &Path) {
        while self.bytes.saturating_add(need) > self.budget_bytes {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_use)
                .map(|(path, _)| path.clone())
            else {
                break;
            };
            let Some(removed) = self.entries.remove(&oldest) else {
                break;
            };
            let removed_bytes = removed.bytes.len();
            self.bytes = self.bytes.saturating_sub(removed_bytes);
            self.evictions += 1;
            let old_name = oldest
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("clip");
            let new_name = inserting
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("clip");
            self.pending_log.push(format!(
                "sound cache: evicted {old_name} ({removed_bytes} bytes) to load {new_name}; cache {}/{} bytes in {} clip(s)",
                self.bytes,
                self.budget_bytes,
                self.entries.len()
            ));
        }
    }

    pub fn get(&mut self, path: &Path) -> Result<Arc<Vec<u8>>, i32> {
        if let Some(bytes) = self.touch(path) {
            return Ok(bytes);
        }
        let key = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        if let Some(bytes) = self.touch(&key) {
            return Ok(bytes);
        }
        let bytes = std::fs::read(&key).map_err(|_| -1)?;
        self.disk_reads += 1;
        let size = bytes.len();
        let bytes = Arc::new(bytes);
        if size > self.budget_bytes {
            self.pending_log.push(format!(
                "sound cache: skipped {} ({size} bytes) because it is over the {} byte budget",
                key.display(),
                self.budget_bytes
            ));
            return Ok(bytes);
        }
        self.evict_for(size, &key);
        self.clock = self.clock.wrapping_add(1);
        let last_use = self.clock;
        self.entries.insert(
            key,
            CacheEntry {
                bytes: Arc::clone(&bytes),
                last_use,
            },
        );
        self.bytes += size;
        Ok(bytes)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Bytes held by cached WAV buffers. Never more than `budget_bytes`.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn budget_bytes(&self) -> usize {
        self.budget_bytes
    }

    /// Number of files read from disk. A cache hit does not change this.
    pub fn disk_reads(&self) -> usize {
        self.disk_reads
    }

    pub fn hits(&self) -> usize {
        self.hits
    }

    pub fn evictions(&self) -> usize {
        self.evictions
    }

    /// Drain the log lines queued by evictions (or oversized skipped clips).
    pub fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending_log)
    }
}

static WAV_CACHE: OnceLock<Mutex<WavCache>> = OnceLock::new();
static PLAYING_WAV: OnceLock<Mutex<Option<Arc<Vec<u8>>>>> = OnceLock::new();

fn cached_wav(path: &Path) -> Result<Arc<Vec<u8>>, i32> {
    let cache = WAV_CACHE.get_or_init(|| Mutex::new(WavCache::default()));
    let mut cache = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    cache.get(path)
}

#[cfg(any(windows, test))]
const SND_ASYNC: u32 = 0x0001;
#[cfg(any(windows, test))]
const SND_NODEFAULT: u32 = 0x0002;
#[cfg(any(windows, test))]
const SND_MEMORY: u32 = 0x0004;

/// PlaySoundW flags for one shot or reload. `SND_NOSTOP` is left out so a
/// rapid shot or reload replaces the current sound instead of being dropped.
#[cfg(any(windows, test))]
fn playback_flags() -> u32 {
    SND_MEMORY | SND_ASYNC | SND_NODEFAULT
}

#[cfg(windows)]
fn play_bytes(bytes: &[u8]) -> Result<(), i32> {
    #[link(name = "winmm")]
    extern "system" {
        fn PlaySoundW(psz_sound: *const u16, hmod: usize, fdw_sound: u32) -> i32;
    }

    let flags = playback_flags();
    // SAFETY: `bytes` is a valid WAV image. `play_wav` keeps the Arc alive
    // until the next successful PlaySoundW call replaces it, even if the
    // bounded cache evicts this entry while the sound is still playing.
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

/// Read a WAV into the bounded cache ahead of the first shot tick.
pub fn preload_wav(path: &Path) -> Result<(), i32> {
    cached_wav(path).map(|_| ())
}

/// Play a cached WAV file. The first call for a path reads the file; later
/// calls play the cached bytes. The previous playing buffer stays pinned until
/// the next call succeeds, so async playback never reads a freed allocation.
pub fn play_wav(path: &Path) -> Result<(), i32> {
    let bytes = cached_wav(path)?;
    let playing = PLAYING_WAV.get_or_init(|| Mutex::new(None));
    let mut playing = playing.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = playing.take();
    let result = play_bytes(&bytes);
    match result {
        Ok(()) => *playing = Some(bytes),
        Err(_) => *playing = previous,
    }
    result
}

/// Drain cache eviction log lines from the process-wide cache.
pub fn take_cache_log() -> Vec<String> {
    let Some(cache) = WAV_CACHE.get() else {
        return Vec::new();
    };
    let mut cache = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    cache.take_log()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_flags_allow_rapid_overlapping_sounds() {
        let flags = playback_flags();
        assert_eq!(flags & 0x0010, 0, "SND_NOSTOP drops rapid shots");
        assert_eq!(flags & SND_MEMORY, SND_MEMORY);
        assert_eq!(flags & SND_ASYNC, SND_ASYNC);
        assert_eq!(flags & SND_NODEFAULT, SND_NODEFAULT);
    }
}
