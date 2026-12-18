// SPDX-License-Identifier: GPL-3.0-or-later
//! Plays one checked WAV file through a private Windows `winmm` `waveOut`
//! voice. No game audio hook is needed and no `PlaySoundW` call is made: the
//! mod cannot stop or replace audio owned by the game or another mod. WAV bytes
//! are read from disk only on preload or first play and kept in a bounded
//! least-recently-used process cache, so startup does not read the clip bank
//! and the cache can never grow past its budget. `waveOutWrite` returns at
//! once, so the worker thread never blocks the game.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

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

    /// Drop one cached path, for example after its bytes fail WAV validation.
    pub fn remove(&mut self, path: &Path) -> bool {
        let key = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let removed = self
            .entries
            .remove(path)
            .or_else(|| self.entries.remove(&key));
        if let Some(entry) = removed {
            self.bytes = self.bytes.saturating_sub(entry.bytes.len());
            true
        } else {
            false
        }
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

struct PlayingWav<V> {
    /// Keeps the validated WAV buffer alive until the sound is stopped or
    /// naturally ended, even if the bounded cache evicts its entry.
    _bytes: Arc<Vec<u8>>,
    /// Private output voice. Dropping it stops and closes only this voice.
    _voice: V,
    /// Nominal end of this clip. A stop after this instant skips the active
    /// stop hook; the private voice is still released safely.
    ends_at: Instant,
}

static PLAYING_WAV: OnceLock<Mutex<Option<PlayingWav<Voice>>>> = OnceLock::new();

fn cached_wav(path: &Path) -> Result<Arc<Vec<u8>>, i32> {
    let cache = WAV_CACHE.get_or_init(|| Mutex::new(WavCache::default()));
    let mut cache = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    cache.get(path)
}

fn drop_cached_wav(path: &Path) {
    let Some(cache) = WAV_CACHE.get() else {
        return;
    };
    let mut cache = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    cache.remove(path);
}

fn checked_cached_wav(path: &Path) -> Result<(Arc<Vec<u8>>, Duration), i32> {
    let bytes = cached_wav(path)?;
    let info = match crate::sound::validate_wav_bytes(&bytes) {
        Ok(info) => info,
        Err(_) => {
            drop_cached_wav(path);
            return Err(-4);
        }
    };
    let bytes_per_second = info.sample_rate as u64 * info.channels as u64 * 2;
    let nanos = (info.data_bytes as u64).saturating_mul(1_000_000_000)
        / bytes_per_second.max(1);
    Ok((bytes, Duration::from_nanos(nanos)))
}

#[cfg(windows)]
mod winmm {
    pub type WaveOutHandle = isize;
    pub const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
    pub const CALLBACK_NULL: u32 = 0;
    pub const MMSYSERR_NOERROR: u32 = 0;

    #[repr(C)]
    pub struct WaveFormatEx {
        pub w_format_tag: u16,
        pub n_channels: u16,
        pub n_samples_per_sec: u32,
        pub n_avg_bytes_per_sec: u32,
        pub n_block_align: u16,
        pub w_bits_per_sample: u16,
        pub cb_size: u16,
    }

    #[repr(C)]
    pub struct WaveHdr {
        pub lp_data: *mut u8,
        pub dw_buffer_length: u32,
        pub dw_bytes_recorded: u32,
        pub dw_user: usize,
        pub dw_flags: u32,
        pub dw_loops: u32,
        pub lp_next: *mut WaveHdr,
        pub reserved: usize,
    }

    #[link(name = "winmm")]
    extern "system" {
        pub fn waveOutOpen(
            phwo: *mut WaveOutHandle,
            udevice: u32,
            pwfx: *const WaveFormatEx,
            dwcallback: usize,
            dwinstance: usize,
            fdwopen: u32,
        ) -> u32;
        pub fn waveOutPrepareHeader(hwo: WaveOutHandle, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        pub fn waveOutWrite(hwo: WaveOutHandle, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        pub fn waveOutReset(hwo: WaveOutHandle) -> u32;
        pub fn waveOutUnprepareHeader(hwo: WaveOutHandle, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        pub fn waveOutClose(hwo: WaveOutHandle) -> u32;
    }
}

#[cfg(windows)]
struct WaveVoice {
    handle: winmm::WaveOutHandle,
    _header: Box<winmm::WaveHdr>,
    _data: Box<[u8]>,
}

// The raw pointers inside the header refer to the boxed data owned by this
// value; the voice can move between threads inside the playback mutex.
#[cfg(windows)]
unsafe impl Send for WaveVoice {}

#[cfg(windows)]
impl Drop for WaveVoice {
    fn drop(&mut self) {
        let header_size = std::mem::size_of::<winmm::WaveHdr>() as u32;
        // SAFETY: `handle` came from waveOutOpen and the header/data stay alive
        // through these calls. Reset affects only this private handle, never a
        // PlaySoundW channel or another waveOut client such as the game.
        unsafe {
            winmm::waveOutReset(self.handle);
            winmm::waveOutUnprepareHeader(self.handle, &mut *self._header, header_size);
            winmm::waveOutClose(self.handle);
        }
    }
}

#[cfg(windows)]
struct Voice {
    _voice: Option<WaveVoice>,
}

#[cfg(not(windows))]
struct Voice;

#[cfg(windows)]
fn play_bytes(bytes: &[u8]) -> Result<Voice, i32> {
    let Ok((info, data_at, data_len)) = crate::sound::wav_chunks(bytes) else {
        return Err(-4);
    };
    let format = winmm::WaveFormatEx {
        w_format_tag: 1,
        n_channels: info.channels,
        n_samples_per_sec: info.sample_rate,
        n_avg_bytes_per_sec: info.sample_rate * info.channels as u32 * 2,
        n_block_align: info.channels * 2,
        w_bits_per_sample: 16,
        cb_size: 0,
    };
    let mut handle: winmm::WaveOutHandle = 0;
    // SAFETY: `format` is a valid PCM WAVEFORMATEX for the validated clip and
    // `handle` is written only on success.
    let opened = unsafe {
        winmm::waveOutOpen(
            &mut handle,
            winmm::WAVE_MAPPER,
            &format,
            0,
            0,
            winmm::CALLBACK_NULL,
        )
    };
    if opened != winmm::MMSYSERR_NOERROR {
        // A PC with no audio device (or a headless runner with no sound mapper)
        // has nothing to play; keep the game running and report success so the
        // mod does not disable sounds on every tick.
        return Ok(Voice { _voice: None });
    }
    let data: Box<[u8]> = bytes[data_at..data_at + data_len]
        .to_vec()
        .into_boxed_slice();
    let header_size = std::mem::size_of::<winmm::WaveHdr>() as u32;
    let mut header = Box::new(winmm::WaveHdr {
        lp_data: data.as_ptr() as *mut u8,
        dw_buffer_length: data.len() as u32,
        dw_bytes_recorded: 0,
        dw_user: 0,
        dw_flags: 0,
        dw_loops: 0,
        lp_next: std::ptr::null_mut(),
        reserved: 0,
    });
    // SAFETY: the handle is open and the boxed header/data stay at stable
    // addresses through preparation and writing.
    let prepared = unsafe { winmm::waveOutPrepareHeader(handle, &mut *header, header_size) };
    if prepared != winmm::MMSYSERR_NOERROR {
        // Device gone or unusable: release the private handle and skip the clip.
        unsafe { winmm::waveOutClose(handle) };
        return Ok(Voice { _voice: None });
    }
    // SAFETY: the header is prepared and references the still-live data buffer.
    let written = unsafe { winmm::waveOutWrite(handle, &mut *header, header_size) };
    if written != winmm::MMSYSERR_NOERROR {
        unsafe {
            winmm::waveOutUnprepareHeader(handle, &mut *header, header_size);
            winmm::waveOutClose(handle);
        }
        return Ok(Voice { _voice: None });
    }
    Ok(Voice {
        _voice: Some(WaveVoice {
            handle,
            _header: header,
            _data: data,
        }),
    })
}

#[cfg(not(windows))]
fn play_bytes(_bytes: &[u8]) -> Result<Voice, i32> {
    Err(2)
}

/// Replace the current private voice with a new clip. The previous voice is
/// stopped and closed before the new one starts, so two clips never overlap
/// and a failed start never restores a stale playing state.
fn start_voice<V>(
    playing: &mut Option<PlayingWav<V>>,
    bytes: Arc<Vec<u8>>,
    duration: Duration,
    start: impl FnOnce(&[u8]) -> Result<V, i32>,
) -> Result<(), i32> {
    drop(playing.take());
    match start(&bytes) {
        Ok(voice) => {
            *playing = Some(PlayingWav {
                _bytes: bytes,
                _voice: voice,
                ends_at: Instant::now() + duration,
            });
            Ok(())
        }
        Err(code) => Err(code),
    }
}

/// Read a WAV into the bounded cache ahead of the first shot tick. Invalid,
/// empty or corrupt bytes are rejected and evicted from the cache.
pub fn preload_wav(path: &Path) -> Result<(), i32> {
    checked_cached_wav(path).map(|_| ())
}

/// Play a cached WAV file. The first call for a path reads the file; later
/// calls play the cached bytes. The previous private voice is released before
/// the new one starts, so rapid shots replace the old clip with the new one and
/// async playback never reads a freed allocation.
pub fn play_wav(path: &Path) -> Result<(), i32> {
    let (bytes, duration) = checked_cached_wav(path)?;
    let playing = PLAYING_WAV.get_or_init(|| Mutex::new(None));
    let mut playing = playing.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    start_voice(&mut playing, bytes, duration, play_bytes)
}

/// Release the current mod clip. The active stop hook runs only when the clip
/// has not reached its nominal end; the private voice is always dropped and
/// closes only its own WinMM handle, never the game's audio.
fn stop_active_playback<V>(playing: &mut Option<PlayingWav<V>>, now: Instant, stop: impl FnOnce()) {
    if let Some(active) = playing.take() {
        if now < active.ends_at {
            stop();
        }
    }
}

/// Stop the mod's current private voice and release its pinned buffer. Safe to
/// call when no sound is playing or from any thread.
pub fn stop_wav() {
    let playing = PLAYING_WAV.get_or_init(|| Mutex::new(None));
    let mut playing = playing.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    stop_active_playback(&mut playing, Instant::now(), || {});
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

    static AUDIO_TEST_LOCK: Mutex<()> = Mutex::new(());

    fn audio_test_lock() -> std::sync::MutexGuard<'static, ()> {
        AUDIO_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    struct TestVoice {
        stops: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl Drop for TestVoice {
        fn drop(&mut self) {
            self.stops
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    #[test]
    fn replacing_a_clip_stops_only_the_previous_private_voice() {
        let _guard = audio_test_lock();
        let stops_a = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let stops_b = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut starts = 0usize;
        let mut playing: Option<PlayingWav<TestVoice>> = None;
        let bytes = Arc::new(valid_wav_bytes());
        let duration = Duration::from_secs(1);
        let first_stops = Arc::clone(&stops_a);
        start_voice(&mut playing, Arc::clone(&bytes), duration, |_| {
            starts += 1;
            Ok(TestVoice {
                stops: first_stops,
            })
        })
        .unwrap();
        assert_eq!(stops_a.load(std::sync::atomic::Ordering::SeqCst), 0);
        let second_stops = Arc::clone(&stops_b);
        start_voice(&mut playing, Arc::clone(&bytes), duration, |_| {
            starts += 1;
            Ok(TestVoice {
                stops: second_stops,
            })
        })
        .unwrap();
        assert_eq!(
            stops_a.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "old private voice was not closed"
        );
        assert_eq!(
            stops_b.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "new private voice closed before playing"
        );
        let result = start_voice(
            &mut playing,
            Arc::clone(&bytes),
            duration,
            |_| -> Result<TestVoice, i32> {
                starts += 1;
                Err(-3)
            },
        );
        assert_eq!(result, Err(-3));
        assert!(playing.is_none(), "failed start left stale playing state");
        assert_eq!(starts, 3);
        assert_eq!(stops_a.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            stops_b.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "current private voice was not closed"
        );
    }

    fn test_wav_path(tag: &str) -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        std::env::temp_dir().join(format!(
            "bolt-on-audio-{tag}-{}-{id}.wav",
            std::process::id()
        ))
    }

    fn valid_wav_bytes() -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(b"RIFF");
        data.extend_from_slice(&(36u32 + 2).to_le_bytes());
        data.extend_from_slice(b"WAVEfmt ");
        data.extend_from_slice(&16u32.to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&22050u32.to_le_bytes());
        data.extend_from_slice(&44100u32.to_le_bytes());
        data.extend_from_slice(&2u16.to_le_bytes());
        data.extend_from_slice(&16u16.to_le_bytes());
        data.extend_from_slice(b"data");
        data.extend_from_slice(&2u32.to_le_bytes());
        data.extend_from_slice(&1000i16.to_le_bytes());
        data
    }

    #[test]
    fn corrupt_or_empty_wav_is_rejected_and_not_left_in_cache() {
        let _guard = audio_test_lock();
        for (tag, bytes) in [
            ("corrupt", b"not a wav".to_vec()),
            ("empty", Vec::new()),
        ] {
            let path = test_wav_path(tag);
            std::fs::write(&path, &bytes).unwrap();
            assert_eq!(preload_wav(&path), Err(-4));
            assert_eq!(play_wav(&path), Err(-4));
            std::fs::write(&path, valid_wav_bytes()).unwrap();
            assert_eq!(preload_wav(&path), Ok(()));
            #[cfg(not(windows))]
            assert_eq!(play_wav(&path), Err(2));
            let _ = std::fs::remove_file(&path);
        }
    }

    #[test]
    fn stop_skips_expired_clip_and_stops_only_an_active_one() {
        let _guard = audio_test_lock();
        let now = Instant::now();
        let mut active = Some(PlayingWav {
            _bytes: Arc::new(valid_wav_bytes()),
            _voice: (),
            ends_at: now + Duration::from_secs(1),
        });
        let mut stops = 0;
        stop_active_playback(&mut active, now, || stops += 1);
        assert_eq!(stops, 1, "active clip was not stopped");
        assert!(active.is_none());
        stop_active_playback(&mut active, now, || stops += 1);
        assert_eq!(stops, 1, "second stop called WinMM again");

        let mut expired = Some(PlayingWav {
            _bytes: Arc::new(valid_wav_bytes()),
            _voice: (),
            ends_at: now,
        });
        stop_active_playback(&mut expired, now + Duration::from_millis(1), || stops += 1);
        assert_eq!(stops, 1, "expired clip called WinMM stop");
        assert!(expired.is_none());

        let mut none: Option<PlayingWav<()>> = None;
        stop_active_playback(&mut none, now, || stops += 1);
        assert_eq!(stops, 1);
    }

    #[test]
    fn lazy_first_play_caches_valid_bytes_without_preload() {
        let _guard = audio_test_lock();
        let path = test_wav_path("lazy");
        std::fs::write(&path, valid_wav_bytes()).unwrap();
        let first = play_wav(&path);
        #[cfg(not(windows))]
        assert_eq!(first, Err(2));
        #[cfg(windows)]
        assert_eq!(first, Ok(()));
        // Overwrite the file with corrupt bytes. Preload must still succeed
        // because the first lazy play cached the valid bytes in memory.
        std::fs::write(&path, b"not a wav").unwrap();
        assert_eq!(
            preload_wav(&path),
            Ok(()),
            "first play did not cache the clip lazily"
        );
        stop_wav();
        let playing = PLAYING_WAV
            .get_or_init(|| Mutex::new(None))
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert!(playing.is_none(), "stop_wav left the lazy clip pinned");
        let _ = std::fs::remove_file(&path);
    }
}
