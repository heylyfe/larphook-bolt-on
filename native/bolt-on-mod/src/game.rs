// SPDX-License-Identifier: GPL-3.0-or-later
//! The real game host for stock LarpCity running through BBC-mods.
//!
//! On Windows the checked detours are placed by `hooks` and `detour`:
//! * `WeaponStatWriter` on `SetCurrentPedWeapon`
//! * `WeaponSpecLookup` on `FindWeaponSpec`
//! * `ShotEvent` on `InitWpnRef`
//! * `GunModelSwap` on `LookupModelByKey`
//!
//! The host reads the equipped weapon hash through the verified
//! `CPedWeaponManager` chain (`base+0x0AB56E38`, `ped + 0x10B8`, `+0x368`). Shot
//! events and model lookups come from the hooks. The real gun box comes from
//! the last `LookupModelByKey` result (`CBaseModelInfo +0x30` / `+0x40`). The
//! CWeaponInfo slot/stat layout and a native shape renderer still have no
//! verified offsets, so stat writes and drawing stay skipped with one plain
//! log line and the game keeps running.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::audio;
use crate::glb::GunModel;
use crate::hooks::{self, FEATURE_ATTACHMENTS, FEATURE_MODEL, FEATURE_SOUND_EVENTS, VerifyReport};
use crate::host::{
    platform_key_down, Host, LogLevel, ModelSwap, SoundChannel, EVENT_RELOAD, EVENT_SHOT,
    UNSUPPORTED,
};
use crate::shape::GunBounds;
use crate::sdk;
use crate::weapon::{WeaponState, WEAPON_EQUIPPED};

#[cfg(windows)]
const RVA_PLAYER_PED: usize = 0x0AB5_6E38;
#[cfg(windows)]
const PED_WEAPON_MGR_OFF: usize = 0x10B8;
#[cfg(windows)]
const WEAPON_MGR_SELECTED_HASH_OFF: usize = 0x368;

pub struct GameHost {
    pub base: usize,
    pub weapon_functions_verified: bool,
    pub model_functions_verified: bool,
    pub sound_events_verified: bool,
    last_lmb: bool,
    last_reload_key: bool,
    model_note_logged: bool,
    missing_natives: BTreeSet<&'static str>,
}

impl GameHost {
    pub fn new(base: usize, report: &VerifyReport) -> Self {
        Self {
            base,
            weapon_functions_verified: report.feature_ready(FEATURE_ATTACHMENTS),
            model_functions_verified: report.feature_ready(FEATURE_MODEL),
            sound_events_verified: report.feature_ready(FEATURE_SOUND_EVENTS),
            last_lmb: false,
            last_reload_key: false,
            model_note_logged: false,
            missing_natives: BTreeSet::new(),
        }
    }

    /// One plain line per native that was looked for and is not in the game.
    fn note_missing_native(&mut self, name: &'static str) {
        if self.missing_natives.insert(name) {
            self.log(LogLevel::Warn, &format!("native missing: {name}"));
        }
    }
}

#[cfg(windows)]
pub(crate) fn read_game_bytes(address: usize, out: &mut [u8]) -> bool {
    if address < 0x1_0000 || out.is_empty() {
        return false;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn ReadProcessMemory(
            process: isize,
            address: *const u8,
            buffer: *mut u8,
            size: usize,
            read: *mut usize,
        ) -> i32;
    }
    let mut read = 0usize;
    // SAFETY: read-only check of a game pointer; buffer is valid for out.len().
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const u8,
            out.as_mut_ptr(),
            out.len(),
            &mut read,
        )
    };
    ok != 0 && read == out.len()
}

#[cfg(not(windows))]
pub(crate) fn read_game_bytes(_address: usize, _out: &mut [u8]) -> bool {
    false
}

#[cfg(windows)]
fn read_u32(address: usize) -> Option<u32> {
    let mut bytes = [0u8; 4];
    if read_game_bytes(address, &mut bytes) {
        Some(u32::from_le_bytes(bytes))
    } else {
        None
    }
}

#[cfg(windows)]
fn read_usize(address: usize) -> Option<usize> {
    let mut bytes = [0u8; std::mem::size_of::<usize>()];
    if read_game_bytes(address, &mut bytes) {
        Some(usize::from_le_bytes(bytes))
    } else {
        None
    }
}

#[cfg(windows)]
fn equipped_hash_from_memory(base: usize) -> Option<u32> {
    if base == 0 {
        return None;
    }
    let ped = read_usize(base.checked_add(RVA_PLAYER_PED)?)?;
    if ped < 0x1_0000 {
        return None;
    }
    let manager = read_usize(ped.checked_add(PED_WEAPON_MGR_OFF)?)?;
    if manager < 0x1_0000 {
        return None;
    }
    let hash = read_u32(manager.checked_add(WEAPON_MGR_SELECTED_HASH_OFF)?)?;
    (hash != 0).then_some(hash)
}

#[cfg(not(windows))]
fn equipped_hash_from_memory(_base: usize) -> Option<u32> {
    None
}

impl Host for GameHost {
    fn log(&mut self, level: LogLevel, message: &str) {
        sdk::forward_log(level, message);
        crate::append_log(message);
    }

    fn has_weapon_hook(&self) -> bool {
        self.weapon_functions_verified
    }

    fn has_sound_hook(&self) -> bool {
        cfg!(windows)
    }

    fn has_model_hook(&self) -> bool {
        self.model_functions_verified
    }

    fn has_event_hook(&self) -> bool {
        self.sound_events_verified || cfg!(windows)
    }

    fn weapon_read(&mut self) -> Result<Option<WeaponState>, i32> {
        if !self.weapon_functions_verified {
            return Err(UNSUPPORTED);
        }
        let (ped, hooked_hash) = hooks::selected_weapon();
        let hash = if ped != 0 && hooked_hash != 0 {
            hooked_hash
        } else {
            equipped_hash_from_memory(self.base).unwrap_or(0)
        };
        if hash == 0 {
            return Ok(None);
        }
        // Only the equipped id is verified. The slot table and stat fields
        // still have no verified CWeaponInfo offsets, so leave those flags off.
        Ok(Some(WeaponState {
            weapon_id: hash,
            flags: WEAPON_EQUIPPED,
            ..WeaponState::default()
        }))
    }

    fn weapon_write(&mut self, _state: &WeaponState) -> Result<(), i32> {
        Err(UNSUPPORTED)
    }

    fn weapon_restore(&mut self, _weapon_id: u32) -> Result<(), i32> {
        Ok(())
    }

    fn sound_play(&mut self, path: &Path, _channel: SoundChannel, _volume: f32) -> Result<(), i32> {
        audio::play_wav(path)
    }

    fn gun_model(&mut self, weapon_id: u32) -> Option<GunModel> {
        if !self.model_functions_verified {
            return None;
        }
        let Some((key, info)) = hooks::last_model_lookup() else {
            self.note_missing_native("GET_ENTITY_MODEL");
            return None;
        };
        let Some((min, max)) = hooks::model_bounds_from_last_lookup() else {
            self.note_missing_native("GET_MODEL_DIMENSIONS");
            return None;
        };
        let bounds = GunBounds { min, max };
        self.log(
            LogLevel::Info,
            &format!(
                "game model: weapon {weapon_id} box {:.3} x {:.3} x {:.3} m from LookupModelByKey key=0x{key:016X} model_info=0x{info:X}",
                bounds.length(),
                bounds.height(),
                bounds.width()
            ),
        );
        // The model lookup gives the real box. It gives no attachment nodes;
        // the runtime places each part from the box edge and logs that fallback.
        self.note_missing_native("GET_ENTITY_BONE_COORDS");
        Some(GunModel {
            bounds,
            nodes: BTreeMap::new(),
        })
    }

    fn model_swap(&mut self, weapon_id: u32, model: &ModelSwap) -> Result<(), i32> {
        if !self.model_functions_verified {
            return Err(UNSUPPORTED);
        }
        self.note_missing_native("ATTACH_ENTITY_TO_ENTITY");
        if !self.model_note_logged {
            self.model_note_logged = true;
            let source = model
                .override_glb
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "game gun box".to_string());
            let line = format!(
                "model swap hook placed, but no verified native attach/draw call exists; fitted {} code shape(s) for weapon {weapon_id} from {source} (model lookups seen: {})",
                model.placements.len(),
                hooks::model_lookup_count()
            );
            self.log(LogLevel::Warn, &line);
        }
        Ok(())
    }

    fn poll_events(&mut self) -> u32 {
        let mut events = hooks::take_events();
        // Reload still uses the safe R-key edge until a verified reload hook
        // exists. Shot uses the hook when it is placed; otherwise LMB is the
        // fallback.
        if !self.sound_events_verified && cfg!(windows) {
            let lmb = platform_key_down(0x01);
            if lmb && !self.last_lmb {
                events |= EVENT_SHOT;
            }
            self.last_lmb = lmb;
        }
        if cfg!(windows) {
            let reload = platform_key_down(0x52);
            if reload && !self.last_reload_key {
                self.note_missing_native("MAKE_PED_RELOAD");
                events |= EVENT_RELOAD;
            }
            self.last_reload_key = reload;
        }
        events
    }

    fn key_down(&mut self, vk: u32) -> bool {
        platform_key_down(vk)
    }
}
