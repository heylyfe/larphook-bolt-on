// SPDX-License-Identifier: GPL-3.0-or-later
//! Host interface used by the runtime. The real host talks to the game through
//! checked hooks and Win32; tests use a fake host.

use std::path::{Path, PathBuf};

use crate::glb::GunModel;
use crate::shape::{GunBounds, PartPlacement};
use crate::weapon::WeaponState;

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

/// Return codes. `OK` and `NO_WEAPON` are normal answers; `UNSUPPORTED`
/// turns that feature off with one plain log line; any other value is an
/// error that is logged and skipped.
pub const OK: i32 = 0;
pub const NO_WEAPON: i32 = 1;
pub const UNSUPPORTED: i32 = 2;

pub const EVENT_SHOT: u32 = 1;
pub const EVENT_RELOAD: u32 = 2;
pub const EVENT_WEAPON_CHANGED: u32 = 4;

/// One model update: code shapes fitted to the gun's own box and nodes. The
/// optional GLB is only a user override; default installs ship no gun models.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelSwap {
    pub override_glb: Option<PathBuf>,
    pub bounds: GunBounds,
    pub placements: Vec<PartPlacement>,
}

pub trait Host {
    fn log(&mut self, level: LogLevel, message: &str);
    fn has_weapon_hook(&self) -> bool;
    fn has_sound_hook(&self) -> bool;
    fn has_model_hook(&self) -> bool;
    fn has_event_hook(&self) -> bool;
    /// `Ok(None)` means no weapon is equipped yet.
    fn weapon_read(&mut self) -> Result<Option<WeaponState>, i32>;
    fn weapon_write(&mut self, state: &WeaponState) -> Result<(), i32>;
    fn weapon_restore(&mut self, weapon_id: u32) -> Result<(), i32>;
    fn sound_play(&mut self, path: &Path, channel: SoundChannel, volume: f32) -> Result<(), i32>;
    /// The gun's own box and `attach:<slot>` nodes, when the game can supply
    /// them. A fake host supplies them in tests; the real host returns `None`
    /// until a verified geometry source exists.
    fn gun_model(&mut self, _weapon_id: u32) -> Option<GunModel> {
        None
    }
    fn model_swap(&mut self, weapon_id: u32, model: &ModelSwap) -> Result<(), i32>;
    fn poll_events(&mut self) -> u32;
    fn key_down(&mut self, vk: u32) -> bool;
    /// Optional gun family from the game, for fit checks.
    fn weapon_family(&mut self) -> Option<String> {
        None
    }
}

#[cfg(windows)]
pub fn platform_key_down(vk: u32) -> bool {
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
pub fn platform_key_down(_vk: u32) -> bool {
    false
}
