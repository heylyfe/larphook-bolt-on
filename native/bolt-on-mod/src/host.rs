//! Host interface used by the runtime. The raw implementation forwards to the
//! C function table from the launcher; tests use a fake implementation.

use std::ffi::{CStr, CString};
use std::path::Path;

use crate::abi::{
    LarphookHostApi, WeaponState, LOG_DEBUG, LOG_ERROR, LOG_INFO, LOG_WARN, NO_WEAPON, OK,
    SOUND_RELOAD, SOUND_SHOT, UNSUPPORTED,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Debug = 0,
    Info = 1,
    Warn = 2,
    Error = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundChannel {
    Shot = 0,
    Reload = 1,
}

pub trait Host {
    fn log(&mut self, level: LogLevel, message: &str);
    fn game_version(&self) -> Option<String>;
    fn has_weapon_hook(&self) -> bool;
    fn has_sound_hook(&self) -> bool;
    fn has_model_hook(&self) -> bool;
    fn has_event_hook(&self) -> bool;
    /// `Ok(None)` means no weapon is equipped yet.
    fn weapon_read(&mut self) -> Result<Option<WeaponState>, i32>;
    fn weapon_write(&mut self, state: &WeaponState) -> Result<(), i32>;
    fn weapon_restore(&mut self, weapon_id: u32) -> Result<(), i32>;
    fn sound_play(&mut self, path: &Path, channel: SoundChannel, volume: f32) -> Result<(), i32>;
    fn model_swap(&mut self, weapon_id: u32, glb: &Path) -> Result<(), i32>;
    fn poll_events(&mut self) -> u32;
    fn key_down(&mut self, vk: u32) -> bool;
}

pub struct RawHost {
    api: *const LarphookHostApi,
}

// The host table lives for the life of the process and its callbacks are
// required to be thread-safe. The runtime calls them from its worker thread.
unsafe impl Send for RawHost {}

impl RawHost {
    pub fn new(api: *const LarphookHostApi) -> Self {
        Self { api }
    }

    fn api(&self) -> Option<&LarphookHostApi> {
        if self.api.is_null() {
            None
        } else {
            // SAFETY: the launcher keeps the table alive for the call and the
            // process; we only read its function pointers.
            Some(unsafe { &*self.api })
        }
    }

}

fn level_code(level: LogLevel) -> u32 {
    match level {
        LogLevel::Debug => LOG_DEBUG,
        LogLevel::Info => LOG_INFO,
        LogLevel::Warn => LOG_WARN,
        LogLevel::Error => LOG_ERROR,
    }
}

fn channel_code(channel: SoundChannel) -> u32 {
    match channel {
        SoundChannel::Shot => SOUND_SHOT,
        SoundChannel::Reload => SOUND_RELOAD,
    }
}

impl Host for RawHost {
    fn log(&mut self, level: LogLevel, message: &str) {
        let Some(api) = self.api() else { return };
        let Some(log) = api.log else { return };
        let clean = message.replace('\0', " ");
        let Ok(text) = CString::new(clean) else { return };
        // SAFETY: valid user pointer and NUL-terminated UTF-8 string.
        unsafe { log(api.user, level_code(level), text.as_ptr()) };
    }

    fn game_version(&self) -> Option<String> {
        let api = self.api()?;
        if api.game_version.is_null() {
            return None;
        }
        // SAFETY: the launcher promises a NUL-terminated string while the mod runs.
        let text = unsafe { CStr::from_ptr(api.game_version) };
        Some(text.to_string_lossy().into_owned())
    }

    fn has_weapon_hook(&self) -> bool {
        self.api()
            .map(|a| a.weapon_read.is_some() && a.weapon_write.is_some() && a.weapon_restore.is_some())
            .unwrap_or(false)
    }

    fn has_sound_hook(&self) -> bool {
        self.api().map(|a| a.sound_play.is_some()).unwrap_or(false)
    }

    fn has_model_hook(&self) -> bool {
        self.api().map(|a| a.model_swap.is_some()).unwrap_or(false)
    }

    fn has_event_hook(&self) -> bool {
        self.api().map(|a| a.poll_events.is_some()).unwrap_or(false)
    }

    fn weapon_read(&mut self) -> Result<Option<WeaponState>, i32> {
        let Some(api) = self.api() else { return Err(UNSUPPORTED) };
        let Some(read) = api.weapon_read else { return Err(UNSUPPORTED) };
        let mut state = WeaponState::default();
        // SAFETY: valid out pointer for the duration of the call.
        let code = unsafe { read(api.user, &mut state) };
        if code == OK {
            if state.struct_size == 0 {
                state.struct_size = crate::abi::WEAPON_STATE_SIZE;
            }
            Ok(Some(state))
        } else if code == NO_WEAPON {
            Ok(None)
        } else {
            Err(code)
        }
    }

    fn weapon_write(&mut self, state: &WeaponState) -> Result<(), i32> {
        let Some(api) = self.api() else { return Err(UNSUPPORTED) };
        let Some(write) = api.weapon_write else { return Err(UNSUPPORTED) };
        // SAFETY: valid state pointer for the duration of the call.
        let code = unsafe { write(api.user, state) };
        if code == OK {
            Ok(())
        } else {
            Err(code)
        }
    }

    fn weapon_restore(&mut self, weapon_id: u32) -> Result<(), i32> {
        let Some(api) = self.api() else { return Err(UNSUPPORTED) };
        let Some(restore) = api.weapon_restore else { return Err(UNSUPPORTED) };
        // SAFETY: callback comes from the validated host table.
        let code = unsafe { restore(api.user, weapon_id) };
        if code == OK {
            Ok(())
        } else {
            Err(code)
        }
    }

    fn sound_play(&mut self, path: &Path, channel: SoundChannel, volume: f32) -> Result<(), i32> {
        let Some(api) = self.api() else { return Err(UNSUPPORTED) };
        let Some(play) = api.sound_play else { return Err(UNSUPPORTED) };
        let text = path.to_string_lossy().replace('\0', " ");
        let Ok(c_path) = CString::new(text) else { return Err(-1) };
        // SAFETY: valid path string and user pointer.
        let code = unsafe { play(api.user, c_path.as_ptr(), channel_code(channel), volume) };
        if code == OK {
            Ok(())
        } else {
            Err(code)
        }
    }

    fn model_swap(&mut self, weapon_id: u32, glb: &Path) -> Result<(), i32> {
        let Some(api) = self.api() else { return Err(UNSUPPORTED) };
        let Some(swap) = api.model_swap else { return Err(UNSUPPORTED) };
        let text = glb.to_string_lossy().replace('\0', " ");
        let Ok(c_path) = CString::new(text) else { return Err(-1) };
        // SAFETY: valid path string and user pointer.
        let code = unsafe { swap(api.user, weapon_id, c_path.as_ptr()) };
        if code == OK {
            Ok(())
        } else {
            Err(code)
        }
    }

    fn poll_events(&mut self) -> u32 {
        let Some(api) = self.api() else { return 0 };
        let Some(poll) = api.poll_events else { return 0 };
        // SAFETY: callback comes from the validated host table.
        unsafe { poll(api.user) }
    }

    fn key_down(&mut self, vk: u32) -> bool {
        if let Some(api) = self.api() {
            if let Some(check) = api.key_down {
                // SAFETY: callback comes from the validated host table.
                return unsafe { check(api.user, vk) } != 0;
            }
        }
        platform_key_down(vk)
    }
}

#[cfg(windows)]
fn platform_key_down(vk: u32) -> bool {
    use std::ffi::c_int;
    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(v_key: c_int) -> i16;
    }
    if vk == 0 || vk > 0xff {
        return false;
    }
    // SAFETY: plain Win32 key-state query.
    unsafe { (GetAsyncKeyState(vk as c_int) & 0x8000u16 as i16) != 0 }
}

#[cfg(not(windows))]
fn platform_key_down(_vk: u32) -> bool {
    false
}
