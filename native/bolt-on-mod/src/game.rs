// SPDX-License-Identifier: GPL-3.0-or-later
//! The real game host for stock LarpCity running through BBC-mods.
//!
//! What works without a game patch:
//! * Mod Settings tab and `mods.ini` persistence (through `bbc_mods.dll`).
//! * Plain keybinds from `bolt-on-keys.ini` (Win32 `GetAsyncKeyState`, the same
//!   way BBC-mods First Person reads its key).
//! * Shot and reload WAV playback through Windows `winmm` (no game audio hook).
//! * Loadout planning, fit rules and log lines.
//!
//! What stays off until the game functions in `docs/BBC-MODS.md` have verified
//! byte patterns: writing attachment slots and weapon stats, and swapping the
//! gun model to a Bolt-On GLB. Those hooks return `UNSUPPORTED`; the runtime
//! logs one plain line and the game keeps running.

use std::path::Path;

use crate::audio;
use crate::hooks::{FEATURE_MODEL, FEATURE_SOUND_EVENTS, FEATURE_WEAPON, VerifyReport};
use crate::host::{platform_key_down, Host, LogLevel, SoundChannel, EVENT_RELOAD, EVENT_SHOT, UNSUPPORTED};
use crate::sdk;
use crate::weapon::WeaponState;

pub struct GameHost {
    #[allow(dead_code)]
    pub base: usize,
    pub weapon_functions_verified: bool,
    pub model_functions_verified: bool,
    pub sound_events_verified: bool,
    last_lmb: bool,
    last_reload_key: bool,
}

impl GameHost {
    pub fn new(base: usize, report: &VerifyReport) -> Self {
        Self {
            base,
            weapon_functions_verified: report.feature_ready(FEATURE_WEAPON),
            model_functions_verified: report.feature_ready(FEATURE_MODEL),
            sound_events_verified: report.feature_ready(FEATURE_SOUND_EVENTS),
            last_lmb: false,
            last_reload_key: false,
        }
    }
}

impl Host for GameHost {
    fn log(&mut self, _level: LogLevel, message: &str) {
        sdk::forward_log(_level, message);
        crate::append_log(message);
    }

    fn has_weapon_hook(&self) -> bool {
        // Verified helper functions are not enough: the slot/stat layout must
        // also be verified before any weapon write. It is not on stock yet.
        false
    }

    fn has_sound_hook(&self) -> bool {
        cfg!(windows)
    }

    fn has_model_hook(&self) -> bool {
        false
    }

    fn has_event_hook(&self) -> bool {
        // Win32 input fallback reads the fire and reload keys for WAV playback.
        cfg!(windows)
    }

    fn weapon_read(&mut self) -> Result<Option<WeaponState>, i32> {
        Err(UNSUPPORTED)
    }

    fn weapon_write(&mut self, _state: &WeaponState) -> Result<(), i32> {
        Err(UNSUPPORTED)
    }

    fn weapon_restore(&mut self, _weapon_id: u32) -> Result<(), i32> {
        Err(UNSUPPORTED)
    }

    fn sound_play(&mut self, path: &Path, _channel: SoundChannel, _volume: f32) -> Result<(), i32> {
        audio::play_wav(path)
    }

    fn model_swap(&mut self, _weapon_id: u32, _glb: &Path) -> Result<(), i32> {
        Err(UNSUPPORTED)
    }

    fn poll_events(&mut self) -> u32 {
        if !self.sound_events_verified && !cfg!(windows) {
            return 0;
        }
        let mut events = 0u32;
        let lmb = platform_key_down(0x01);
        if lmb && !self.last_lmb {
            events |= EVENT_SHOT;
        }
        self.last_lmb = lmb;
        let reload = platform_key_down(0x52);
        if reload && !self.last_reload_key {
            events |= EVENT_RELOAD;
        }
        self.last_reload_key = reload;
        events
    }

    fn key_down(&mut self, vk: u32) -> bool {
        platform_key_down(vk)
    }
}
