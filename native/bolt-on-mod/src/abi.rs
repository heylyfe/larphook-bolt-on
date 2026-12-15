//! The C ABI shared with the mod-friendly launcher. See
//! `docs/LAUNCHER-ABI.md` and `include/larphook_mod_api.h`.

use std::ffi::{c_char, c_void};

pub const ABI_VERSION: u32 = 1;
pub const HOST_API_SIZE: u32 = 88;
pub const WEAPON_STATE_SIZE: u32 = 352;
pub const SLOT_COUNT: usize = 9;
pub const SLOT_NAME_MAX: usize = 32;
pub const STAT_COUNT: usize = 12;

pub const WEAPON_EQUIPPED: u32 = 1;
pub const WEAPON_SLOTS_VALID: u32 = 2;
pub const WEAPON_STATS_VALID: u32 = 4;

pub const EVENT_SHOT: u32 = 1;
pub const EVENT_RELOAD: u32 = 2;
pub const EVENT_WEAPON_CHANGED: u32 = 4;

pub const LOG_DEBUG: u32 = 0;
pub const LOG_INFO: u32 = 1;
pub const LOG_WARN: u32 = 2;
pub const LOG_ERROR: u32 = 3;

pub const SOUND_SHOT: u32 = 0;
pub const SOUND_RELOAD: u32 = 1;

pub const OK: i32 = 0;
pub const NO_WEAPON: i32 = 1;
pub const UNSUPPORTED: i32 = 2;

pub const STAT_NAMES: [&str; STAT_COUNT] = [
    "damage", "rate", "recoil", "spread", "range", "ads", "reload", "noise", "capacity", "move",
    "zoom", "pen",
];

/// Exact C layout: size 352, offsets 0, 4, 8, 12, 16, 304.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WeaponState {
    pub struct_size: u32,
    pub weapon_id: u32,
    pub flags: u32,
    pub rounds: u32,
    pub slots: [[u8; SLOT_NAME_MAX]; SLOT_COUNT],
    pub stats: [f32; STAT_COUNT],
}

impl Default for WeaponState {
    fn default() -> Self {
        Self {
            struct_size: WEAPON_STATE_SIZE,
            weapon_id: 0,
            flags: 0,
            rounds: 0,
            slots: [[0u8; SLOT_NAME_MAX]; SLOT_COUNT],
            stats: [0.0; STAT_COUNT],
        }
    }
}

impl WeaponState {
    /// A stock weapon with all mod fields at their base values.
    pub fn stock(weapon_id: u32, rounds: u32) -> Self {
        let mut stats = [100.0f32; STAT_COUNT];
        stats[10] = 1.0;
        stats[11] = 1.0;
        Self {
            struct_size: WEAPON_STATE_SIZE,
            weapon_id,
            flags: WEAPON_EQUIPPED | WEAPON_SLOTS_VALID | WEAPON_STATS_VALID,
            rounds,
            slots: [[0u8; SLOT_NAME_MAX]; SLOT_COUNT],
            stats,
        }
    }

    pub fn slot_text(&self, index: usize) -> String {
        if index >= SLOT_COUNT {
            return String::new();
        }
        let raw = &self.slots[index];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        String::from_utf8_lossy(&raw[..end]).into_owned()
    }
}

pub type LogFn = unsafe extern "C" fn(*mut c_void, u32, *const c_char);
pub type WeaponReadFn = unsafe extern "C" fn(*mut c_void, *mut WeaponState) -> i32;
pub type WeaponWriteFn = unsafe extern "C" fn(*mut c_void, *const WeaponState) -> i32;
pub type WeaponRestoreFn = unsafe extern "C" fn(*mut c_void, u32) -> i32;
pub type SoundPlayFn = unsafe extern "C" fn(*mut c_void, *const c_char, u32, f32) -> i32;
pub type ModelSwapFn = unsafe extern "C" fn(*mut c_void, u32, *const c_char) -> i32;
pub type PollEventsFn = unsafe extern "C" fn(*mut c_void) -> u32;
pub type KeyDownFn = unsafe extern "C" fn(*mut c_void, u32) -> i32;

/// Exact C layout: size 88 on 64-bit, fields at offsets 0..80 in 8-byte steps.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LarphookHostApi {
    pub abi_version: u32,
    pub struct_size: u32,
    pub user: *mut c_void,
    pub game_version: *const c_char,
    pub log: Option<LogFn>,
    pub weapon_read: Option<WeaponReadFn>,
    pub weapon_write: Option<WeaponWriteFn>,
    pub weapon_restore: Option<WeaponRestoreFn>,
    pub sound_play: Option<SoundPlayFn>,
    pub model_swap: Option<ModelSwapFn>,
    pub poll_events: Option<PollEventsFn>,
    pub key_down: Option<KeyDownFn>,
}

pub type EntryFn = unsafe extern "C" fn(*const LarphookHostApi) -> u32;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn abi_layout_matches_the_header() {
        assert_eq!(size_of::<WeaponState>(), WEAPON_STATE_SIZE as usize);
        assert_eq!(offset_of!(WeaponState, struct_size), 0);
        assert_eq!(offset_of!(WeaponState, weapon_id), 4);
        assert_eq!(offset_of!(WeaponState, flags), 8);
        assert_eq!(offset_of!(WeaponState, rounds), 12);
        assert_eq!(offset_of!(WeaponState, slots), 16);
        assert_eq!(offset_of!(WeaponState, stats), 304);

        assert_eq!(size_of::<LarphookHostApi>(), HOST_API_SIZE as usize);
        assert_eq!(offset_of!(LarphookHostApi, abi_version), 0);
        assert_eq!(offset_of!(LarphookHostApi, struct_size), 4);
        assert_eq!(offset_of!(LarphookHostApi, user), 8);
        assert_eq!(offset_of!(LarphookHostApi, game_version), 16);
        assert_eq!(offset_of!(LarphookHostApi, log), 24);
        assert_eq!(offset_of!(LarphookHostApi, weapon_read), 32);
        assert_eq!(offset_of!(LarphookHostApi, weapon_write), 40);
        assert_eq!(offset_of!(LarphookHostApi, weapon_restore), 48);
        assert_eq!(offset_of!(LarphookHostApi, sound_play), 56);
        assert_eq!(offset_of!(LarphookHostApi, model_swap), 64);
        assert_eq!(offset_of!(LarphookHostApi, poll_events), 72);
        assert_eq!(offset_of!(LarphookHostApi, key_down), 80);
    }
}
