// SPDX-License-Identifier: GPL-3.0-or-later
//! Plays one checked WAV file through Windows audio. No game audio hook is
//! needed. `SND_ASYNC | SND_NODEFAULT` returns at once, so the worker thread
//! never blocks the game.

use std::path::Path;

#[cfg(windows)]
pub fn play_wav(path: &Path) -> Result<(), i32> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    const SND_ASYNC: u32 = 0x0001;
    const SND_NODEFAULT: u32 = 0x0002;
    const SND_FILENAME: u32 = 0x0002_0000;
    const SND_NOSTOP: u32 = 0x0010;

    #[link(name = "winmm")]
    extern "system" {
        fn PlaySoundW(psz_sound: *const u16, hmod: usize, fdw_sound: u32) -> i32;
    }

    let wide: Vec<u16> = OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let flags = SND_FILENAME | SND_ASYNC | SND_NODEFAULT | SND_NOSTOP;
    // SAFETY: `wide` is NUL-terminated and lives for the call. Windows copies
    // the file name and returns immediately.
    let ok = unsafe { PlaySoundW(wide.as_ptr(), 0, flags) };
    if ok == 0 {
        Err(-3)
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn play_wav(_path: &Path) -> Result<(), i32> {
    Err(2)
}
