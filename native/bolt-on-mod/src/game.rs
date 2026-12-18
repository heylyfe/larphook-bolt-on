// SPDX-License-Identifier: GPL-3.0-or-later
//! The real game host for stock LarpCity running through BBC-mods.
//!
//! On Windows the checked detours are placed by `hooks` and `detour`:
//! * `WeaponStatWriter` on `SetCurrentPedWeapon`
//! * `WeaponSpecLookup` on `FindWeaponSpec`
//! * `ShotEvent` on `InitWpnRef`
//! * `GunModelSwap` on `LookupModelByKey`
//! * `CameraFov` on the camera frame builder (optic zoom)
//!
//! The host reads the equipped weapon hash through the verified
//! `CPedWeaponManager` chain (`base+0x0AB56E38`, `ped + 0x10B8`, `+0x368`). Shot
//! events and model lookups come from the hooks. The real gun box comes from
//! the last `LookupModelByKey` result (`CBaseModelInfo +0x30` / `+0x40`).
//! Attachment parts are spawned as `CObject`s with BBC-mods' checked calls and
//! moved with `SetEntityMatrixFast` every frame. The 16-byte `EntityRef16` is
//! resolved with an inverse of `EntityToRef16` derived at runtime by
//! disassembling the verified function bytes with iced-x86. If the code does
//! not expose a safe pool base, stride and mask, the host turns the handle
//! path off once and keeps running.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::attach;
use crate::audio;
use crate::engine::{Engine, StreamState};
use crate::glb::GunModel;
use crate::hooks::{
    self, VerifyReport, FEATURE_ATTACHMENTS, FEATURE_CAMERA, FEATURE_MODEL, FEATURE_SOUND_EVENTS,
};
use crate::host::{
    platform_key_down, AttachError, GunPose, Host, LogLevel, ModelSwap, SoundChannel, EVENT_RELOAD,
    EVENT_SHOT, UNSUPPORTED,
};
#[cfg(windows)]
use crate::host::{HOOK_ATTACHMENTS, HOOK_CAMERA, HOOK_MODEL, HOOK_SOUND_EVENTS};
use crate::model_key::{self, NamedModel};
use crate::sdk;
#[cfg(windows)]
use crate::sdk::PluginApi;
use crate::shape::GunBounds;
use crate::sound::{gun_id_for_weapon_hash, gun_name_for_id, GUN_CLIP_NAMES};
use crate::weapon::{AccuracyBlock, WeaponState, WEAPON_EQUIPPED, WEAPON_STATS_VALID};

const RVA_PLAYER_PED: usize = 0x0AB5_6E38;
#[cfg(windows)]
const PED_WEAPON_MGR_OFF: usize = 0x10B8;
#[cfg(windows)]
const WEAPON_MGR_SELECTED_HASH_OFF: usize = 0x368;

/// Verified CWeaponInfo chain: `[def + 0x28]` -> CWeaponInfo, `[info + 0x68]`
/// -> accuracy stats block. Field offsets are Kerosene's in-game verified
/// floats (GTA VI 1.0.2.1).
const WEAPON_DEF_INFO_OFF: usize = 0x28;
const WEAPON_STATS_BLOCK_OFF: usize = 0x68;
const ACCURACY_FIELD_OFFSETS: [usize; 5] = [0x24, 0x50, 0x54, 0x58, 0x5C];
/// Public 1.0.2.1 Cheat Engine table (`GTA6_VIctory_v2.0.CT`) chain for raw
/// damage: `[CWeaponInfo + 0x10]` -> weapon data, `+0x0B0` Damage, `+0x0B8`
/// minimum damage. The table writes both for one-shot bullets and restores
/// them on disable.
const WEAPON_DATA_OFF: usize = 0x10;

/// Check that a cached `CWeaponInfo*` still points at readable weapon data.
/// A save reload or disconnect can free the old pointer, so a cached hash match
/// alone is not enough. A valid def must reach either a stats block or a data
/// block through the verified chain.
fn weapon_def_usable(engine: &Engine, pointer: usize) -> bool {
    let Some(info) = pointer
        .checked_add(WEAPON_DEF_INFO_OFF)
        .and_then(|at| engine.read_usize(at))
    else {
        return false;
    };
    if info < 0x1_0000 {
        return false;
    }
    let block = info
        .checked_add(WEAPON_STATS_BLOCK_OFF)
        .and_then(|at| engine.read_usize(at));
    let data = info
        .checked_add(WEAPON_DATA_OFF)
        .and_then(|at| engine.read_usize(at));
    matches!(block, Some(value) if value >= 0x1_0000)
        || matches!(data, Some(value) if value >= 0x1_0000)
}

/// Pick a usable cached weapon def or call the game lookup again. A failed
/// lookup clears the cache so the next tick retries after the save reload.
fn select_weapon_def(
    hash: u32,
    cached: Option<(u32, usize)>,
    usable: impl Fn(usize) -> bool,
    lookup: impl FnOnce(u32) -> Option<usize>,
) -> (Option<usize>, Option<(u32, usize)>) {
    if let Some((cached_hash, pointer)) = cached {
        if cached_hash == hash && usable(pointer) {
            return (Some(pointer), cached);
        }
    }
    match lookup(hash) {
        Some(pointer) => (Some(pointer), Some((hash, pointer))),
        None => (None, None),
    }
}

const RAW_DAMAGE_OFF: usize = 0x0B0;
const RAW_DAMAGE_MIN_OFF: usize = 0x0B8;
const RAW_DAMAGE_MAX: f32 = 50000.0;

fn interior_offset(entity: usize) -> Option<usize> {
    (entity >= 0x1_0000)
        .then(|| entity.checked_add(0xA0))
        .flatten()
}

/// Keep only a gun-sized model box for the held gun model. Part models use
/// their own small boxes and do not pass through this filter.
fn gun_bounds_filter(min: [f32; 3], max: [f32; 3]) -> Option<GunBounds> {
    hooks::sane_gun_box(min, max).then_some(GunBounds { min, max })
}

#[derive(Clone, Copy)]
struct SavedWeapon {
    block: Option<usize>,
    base_accuracy: AccuracyBlock,
    data: Option<usize>,
    base_raw_damage: f32,
    base_raw_damage_min: f32,
}

pub struct GameHost {
    pub base: usize,
    pub weapon_functions_verified: bool,
    pub model_functions_verified: bool,
    pub sound_events_verified: bool,
    pub camera_hook_verified: bool,
    last_lmb: bool,
    last_reload_key: bool,
    model_note_logged: bool,
    missing_natives: BTreeSet<&'static str>,
    engine: Engine,
    stream: StreamState,
    model_keys_logged: bool,
    equipped_model_key_logged: bool,
    game_build: String,
    saved_weapon: BTreeMap<u32, SavedWeapon>,
    #[cfg_attr(not(windows), allow(dead_code))]
    report: VerifyReport,
    hook_features_attempted: u32,
    /// Cached `CWeaponInfo` pointer for the last held weapon hash. It is
    /// refreshed only when the gun changes, so a steady gun does not call
    /// `lookup_weapon_info` again on every read or write.
    weapon_info: Option<(u32, usize)>,
}

/// Plugin API adapter used for lazy hook installs after startup. It sends
/// each line to BBC-mods and to `logs\bolt-on.log`, like `GameHost::log`.
#[cfg(windows)]
struct LoggingApi {
    inner: sdk::RawSdk,
}

#[cfg(windows)]
impl PluginApi for LoggingApi {
    fn log(&mut self, level: LogLevel, message: &str) {
        self.inner.log(level, message);
        let clean = message.strip_prefix("Bolt-On: ").unwrap_or(message);
        crate::append_log(clean);
    }

    fn register_switch(
        &mut self,
        group: &str,
        key: &str,
        label: &str,
        help: &str,
        get: extern "C" fn() -> bool,
        set: extern "C" fn(bool),
    ) {
        self.inner
            .register_switch(group, key, label, help, get, set);
    }

    fn detour(
        &mut self,
        target: usize,
        plan: &crate::detour::DetourPlan,
        hook: usize,
        original_out: &mut usize,
    ) -> Result<(), String> {
        self.inner.detour(target, plan, hook, original_out)
    }

    fn detour_with_publish(
        &mut self,
        target: usize,
        plan: &crate::detour::DetourPlan,
        hook: usize,
        original_out: &mut usize,
        publish: &mut dyn FnMut(usize),
    ) -> Result<(), String> {
        self.inner
            .detour_with_publish(target, plan, hook, original_out, publish)
    }
}

impl GameHost {
    pub fn new(base: usize, report: &VerifyReport) -> Self {
        Self {
            base,
            weapon_functions_verified: report.feature_ready(FEATURE_ATTACHMENTS),
            model_functions_verified: report.feature_ready(FEATURE_MODEL),
            sound_events_verified: report.feature_ready(FEATURE_SOUND_EVENTS),
            camera_hook_verified: report.feature_ready(FEATURE_CAMERA),
            last_lmb: false,
            last_reload_key: false,
            model_note_logged: false,
            missing_natives: BTreeSet::new(),
            engine: Engine::new(base),
            stream: StreamState::default(),
            model_keys_logged: false,
            equipped_model_key_logged: false,
            game_build: detect_game_build(),
            saved_weapon: BTreeMap::new(),
            report: report.clone(),
            hook_features_attempted: 0,
            weapon_info: None,
        }
    }

    fn weapon_info_for(&mut self, hash: u32) -> Option<usize> {
        let engine = &self.engine;
        let (pointer, cache) = select_weapon_def(
            hash,
            self.weapon_info,
            |pointer| weapon_def_usable(engine, pointer),
            |hash| engine.lookup_weapon_info(hash),
        );
        self.weapon_info = cache;
        pointer
    }

    fn weapon_stats_block(&mut self, hash: u32) -> Option<usize> {
        let def = self.weapon_info_for(hash)?;
        let info = self.engine.read_usize(def.checked_add(WEAPON_DEF_INFO_OFF)?)?;
        if info < 0x1_0000 {
            return None;
        }
        let block = self
            .engine
            .read_usize(info.checked_add(WEAPON_STATS_BLOCK_OFF)?)?;
        (block >= 0x1_0000).then_some(block)
    }

    fn weapon_data(&mut self, hash: u32) -> Option<usize> {
        let def = self.weapon_info_for(hash)?;
        let info = self.engine.read_usize(def.checked_add(WEAPON_DEF_INFO_OFF)?)?;
        if info < 0x1_0000 {
            return None;
        }
        let data = self.engine.read_usize(info.checked_add(WEAPON_DATA_OFF)?)?;
        (data >= 0x1_0000).then_some(data)
    }

    fn read_raw_damage(&self, data: usize) -> Option<(f32, f32)> {
        let damage = self.engine.read_f32(data.checked_add(RAW_DAMAGE_OFF)?)?;
        if !damage.is_finite() || !(0.0..=RAW_DAMAGE_MAX).contains(&damage) {
            return None;
        }
        let min = data
            .checked_add(RAW_DAMAGE_MIN_OFF)
            .and_then(|address| self.engine.read_f32(address))
            .unwrap_or(0.0);
        let min = if min.is_finite() && (0.0..=RAW_DAMAGE_MAX).contains(&min) {
            min
        } else {
            0.0
        };
        Some((damage, min))
    }

    fn write_raw_damage(&self, data: usize, damage: f32, min: f32) -> bool {
        if !damage.is_finite() || !(0.0..=RAW_DAMAGE_MAX).contains(&damage) {
            return false;
        }
        let Some(address) = data.checked_add(RAW_DAMAGE_OFF) else {
            return false;
        };
        let min_address = if min > 0.0 {
            if !min.is_finite() || !(0.0..=RAW_DAMAGE_MAX).contains(&min) {
                return false;
            }
            let Some(min_address) = data.checked_add(RAW_DAMAGE_MIN_OFF) else {
                return false;
            };
            Some(min_address)
        } else {
            None
        };
        let old_damage = self.engine.read_f32(address);
        if !self.engine.write_f32(address, damage) {
            return false;
        }
        if let Some(min_address) = min_address {
            if !self.engine.write_f32(min_address, min) {
                if let Some(old) = old_damage {
                    let _ = self.engine.write_f32(address, old);
                }
                return false;
            }
        }
        true
    }

    fn read_accuracy_block(&self, block: usize) -> Option<AccuracyBlock> {
        let mut values = [0.0f32; 5];
        for (value, offset) in values.iter_mut().zip(ACCURACY_FIELD_OFFSETS) {
            *value = self.engine.read_f32(block.checked_add(offset)?)?;
            if !value.is_finite() {
                return None;
            }
        }
        Some(AccuracyBlock {
            accuracy_spread: values[0],
            recoil_accuracy_max: values[1],
            recoil_error_time: values[2],
            recoil_recovery_rate: values[3],
            bloom_per_shot: values[4],
        })
    }

    fn write_accuracy_block(&self, block: usize, values: AccuracyBlock) -> bool {
        let floats = [
            values.accuracy_spread,
            values.recoil_accuracy_max,
            values.recoil_error_time,
            values.recoil_recovery_rate,
            values.bloom_per_shot,
        ];
        if floats.iter().any(|value| !value.is_finite()) {
            return false;
        }
        let mut addresses = [0usize; 5];
        for (address, offset) in addresses.iter_mut().zip(ACCURACY_FIELD_OFFSETS) {
            let Some(found) = block.checked_add(offset) else {
                return false;
            };
            *address = found;
        }
        let mut old_values = [0.0f32; 5];
        for (old, address) in old_values.iter_mut().zip(addresses) {
            let Some(value) = self.engine.read_f32(address) else {
                return false;
            };
            *old = value;
        }
        for (written, (value, address)) in floats.iter().zip(addresses).enumerate() {
            if !self.engine.write_f32(address, *value) {
                for (old, old_address) in old_values[..written].iter().zip(addresses) {
                    let _ = self.engine.write_f32(old_address, *old);
                }
                return false;
            }
        }
        true
    }

    /// Current held weapon hash from live memory, with the hook fallback only
    /// when memory cannot be read. A readable zero means no weapon is held.
    fn selected_weapon_hash(&self) -> Option<u32> {
        let (ped, hooked_hash) = hooks::selected_weapon();
        reconcile_weapon_hash(ped, hooked_hash, equipped_hash_from_memory(self.base))
    }

    fn local_player_ped(&self) -> Option<usize> {
        let (hooked, _) = hooks::selected_weapon();
        let live = self
            .base
            .checked_add(RVA_PLAYER_PED)
            .and_then(|address| self.engine.read_usize(address))
            .ok_or(());
        reconcile_player_ped(live, hooked)
    }

    fn entity_interior(&self, entity: usize) -> u32 {
        let Some(at) = interior_offset(entity) else {
            return self.engine.default_interior();
        };
        match self.engine.read_u32(at) {
            Some(0) | None => self.engine.default_interior(),
            Some(location) => location,
        }
    }

    fn note_equipped_model_key(&mut self, key: u64) {
        if !self.equipped_model_key_logged {
            self.equipped_model_key_logged = true;
            self.log(
                LogLevel::Info,
                &format!("model key: equipped gun 0x{key:016X}"),
            );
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
fn detect_game_build() -> String {
    use std::ffi::{c_char, c_void};
    use std::os::windows::ffi::OsStrExt;

    const FALLBACK: &str = "unknown (hooks verified for 1.0.2.1)";
    let Ok(exe) = std::env::current_exe() else {
        return FALLBACK.to_string();
    };
    let path: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let name = exe
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "game".to_string());

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> usize;
        fn GetProcAddress(module: usize, name: *const c_char) -> usize;
        fn FreeLibrary(module: usize) -> i32;
    }

    let version_dll: Vec<u16> = "version.dll"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: LoadLibraryW loads a system DLL by a NUL-terminated wide string.
    let module = unsafe { LoadLibraryW(version_dll.as_ptr()) };
    if module == 0 {
        return FALLBACK.to_string();
    }
    let proc = |symbol: &[u8]| -> usize {
        // SAFETY: GetProcAddress reads a NUL-terminated symbol name.
        unsafe { GetProcAddress(module, symbol.as_ptr().cast::<c_char>()) }
    };
    let size_ptr = proc(b"GetFileVersionInfoSizeW\0");
    let info_ptr = proc(b"GetFileVersionInfoW\0");
    let query_ptr = proc(b"VerQueryValueW\0");

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct VsFixedFileInfo {
        signature: u32,
        struct_version: u32,
        file_version_ms: u32,
        file_version_ls: u32,
        product_version_ms: u32,
        product_version_ls: u32,
        flags_mask: u32,
        flags: u32,
        os: u32,
        file_type: u32,
        subtype: u32,
        date_ms: u32,
        date_ls: u32,
    }

    let mut version = None;
    if size_ptr != 0 && info_ptr != 0 && query_ptr != 0 {
        type SizeFn = unsafe extern "system" fn(*const u16, *mut u32) -> u32;
        type InfoFn = unsafe extern "system" fn(*const u16, u32, u32, *mut u8) -> i32;
        type QueryFn =
            unsafe extern "system" fn(*mut u8, u32, *const u16, *mut *mut c_void, *mut u32) -> i32;
        // SAFETY: the symbols are the version.dll functions named above.
        let size_fn: SizeFn = unsafe { std::mem::transmute(size_ptr) };
        // SAFETY: the symbols are the version.dll functions named above.
        let info_fn: InfoFn = unsafe { std::mem::transmute(info_ptr) };
        // SAFETY: the symbols are the version.dll functions named above.
        let query_fn: QueryFn = unsafe { std::mem::transmute(query_ptr) };
        let mut handle = 0u32;
        // SAFETY: path is a valid NUL-terminated wide string and handle is valid.
        let size = unsafe { size_fn(path.as_ptr(), &mut handle) };
        if size > 0 {
            let mut data = vec![0u8; size as usize];
            // SAFETY: data has the size returned for this file.
            let ok = unsafe { info_fn(path.as_ptr(), handle, size, data.as_mut_ptr()) };
            if ok != 0 {
                let root = [b'\\' as u16, 0];
                let mut value: *mut c_void = std::ptr::null_mut();
                let mut value_len = 0u32;
                // SAFETY: root is a valid wide sub-block name; query writes value/value_len.
                let ok = unsafe {
                    query_fn(
                        data.as_mut_ptr(),
                        handle,
                        root.as_ptr(),
                        &mut value,
                        &mut value_len,
                    )
                };
                if ok != 0 && !value.is_null() && value_len as usize >= 52 {
                    // SAFETY: query returned a VS_FIXEDFILEINFO block of at least 52 bytes.
                    let info = unsafe { std::ptr::read_unaligned(value.cast::<VsFixedFileInfo>()) };
                    if info.signature == 0xFEEF04BD {
                        version = Some(format!(
                            "{}.{}.{}.{}",
                            info.file_version_ms >> 16,
                            info.file_version_ms & 0xFFFF,
                            info.file_version_ls >> 16,
                            info.file_version_ls & 0xFFFF
                        ));
                    }
                }
            }
        }
    }
    // SAFETY: module was loaded above.
    unsafe { FreeLibrary(module) };
    match version {
        Some(version) => format!("{version} ({name})"),
        None => FALLBACK.to_string(),
    }
}

#[cfg(not(windows))]
fn detect_game_build() -> String {
    "not readable on this OS (hooks verified for 1.0.2.1)".to_string()
}

/// Live memory says whether a weapon is held, including a readable zero for a
/// stowed/unarmed player. Only fall back to the last hook value when memory is
/// unreadable (chain not ready), where a hook zero still means unarmed.
fn reconcile_weapon_hash(
    ped: usize,
    hooked_hash: u32,
    memory: Result<Option<u32>, ()>,
) -> Option<u32> {
    match memory {
        Ok(hash) => hash,
        Err(()) => (ped != 0 && hooked_hash != 0).then_some(hooked_hash),
    }
}

/// Pick the live local player pointer when the game memory is readable.
/// A readable zero or tiny pointer means the world is not ready, not a read
/// failure, so a hook ped from an earlier session is not used.
fn reconcile_player_ped(memory: Result<usize, ()>, hooked: usize) -> Option<usize> {
    match memory {
        Ok(ped) => (ped >= 0x1_0000).then_some(ped),
        Err(()) => (hooked >= 0x1_0000).then_some(hooked),
    }
}

/// Follow the player -> weapon manager -> selected hash chain. A readable
/// zero player or manager means no weapon is held; only a failed read is an
/// error that lets the caller fall back to the hook value.
#[cfg(any(windows, test))]
fn memory_weapon_state(
    ped: Result<usize, ()>,
    manager: impl FnOnce(usize) -> Result<usize, ()>,
    hash: impl FnOnce(usize) -> Result<u32, ()>,
) -> Result<Option<u32>, ()> {
    let ped = ped?;
    if ped < 0x1_0000 {
        return Ok(None);
    }
    let manager = manager(ped)?;
    if manager < 0x1_0000 {
        return Ok(None);
    }
    let hash = hash(manager)?;
    Ok((hash != 0).then_some(hash))
}

#[cfg(windows)]
fn equipped_hash_from_memory(base: usize) -> Result<Option<u32>, ()> {
    if base == 0 {
        return Err(());
    }
    let engine = Engine::new(base);
    memory_weapon_state(
        engine
            .read_usize(base.checked_add(RVA_PLAYER_PED).ok_or(())?)
            .ok_or(()),
        |ped| {
            engine
                .read_usize(ped.checked_add(PED_WEAPON_MGR_OFF).ok_or(())?)
                .ok_or(())
        },
        |manager| {
            engine
                .read_u32(manager.checked_add(WEAPON_MGR_SELECTED_HASH_OFF).ok_or(())?)
                .ok_or(())
        },
    )
}

#[cfg(not(windows))]
fn equipped_hash_from_memory(_base: usize) -> Result<Option<u32>, ()> {
    Err(())
}

impl Host for GameHost {
    fn log(&mut self, level: LogLevel, message: &str) {
        sdk::forward_log(level, message);
        crate::append_log(message);
    }

    fn show_toast(&mut self, text: &str) {
        crate::toast_win::show(text);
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

    fn has_camera_hook(&self) -> bool {
        self.camera_hook_verified
    }

    fn optic_zoom(&mut self, factor: f32) {
        crate::optics::set_zoom(factor);
    }

    fn reset_input_state(&mut self) {
        hooks::clear_events();
        self.last_lmb = true;
        self.last_reload_key = true;
    }

    fn ensure_hooks(&mut self, features: u32) {
        let wanted = features & !self.hook_features_attempted;
        if wanted == 0 {
            return;
        }
        self.hook_features_attempted |= wanted;
        #[cfg(windows)]
        {
            let specs: Vec<hooks::HookSpec> = hooks::SPECS
                .iter()
                .copied()
                .filter(|spec| {
                    let bit = if spec.feature == FEATURE_ATTACHMENTS {
                        HOOK_ATTACHMENTS
                    } else if spec.feature == FEATURE_SOUND_EVENTS {
                        HOOK_SOUND_EVENTS
                    } else if spec.feature == FEATURE_MODEL {
                        HOOK_MODEL
                    } else if spec.feature == FEATURE_CAMERA {
                        HOOK_CAMERA
                    } else {
                        0
                    };
                    wanted & bit != 0
                        && !self.report.patched.contains(&spec.name)
                        && !self.report.unverified.contains(&spec.name)
                        && !self.report.failed.iter().any(|name| name == spec.name)
                        && !self
                            .report
                            .mismatched
                            .iter()
                            .any(|name| name == spec.name)
                })
                .collect();
            if specs.is_empty() {
                return;
            }
            let Some(inner) = sdk::resolve() else {
                return;
            };
            let mut api = LoggingApi { inner };
            let image = hooks::WinImage { base: self.base };
            let hook_addrs: Vec<usize> = specs
                .iter()
                .map(|spec| hooks::hook_address(spec.name))
                .collect();
            let report = hooks::verify_and_install(
                &mut api,
                &image,
                self.base,
                &specs,
                &hook_addrs,
            );
            hooks::merge_report(&mut self.report, report);
            self.weapon_functions_verified = self.report.feature_ready(FEATURE_ATTACHMENTS);
            self.model_functions_verified = self.report.feature_ready(FEATURE_MODEL);
            self.sound_events_verified = self.report.feature_ready(FEATURE_SOUND_EVENTS);
            self.camera_hook_verified = self.report.feature_ready(FEATURE_CAMERA);
            let line = format!(
                "hooks placed {}/{}, scan failures {}, features weapon={} events={} model={} camera={}; game keeps running",
                self.report.patched.len(),
                hooks::SPECS.iter().filter(|spec| spec.verified).count(),
                self.report.failed.len() + self.report.mismatched.len(),
                self.report.feature_ready(FEATURE_ATTACHMENTS),
                self.report.feature_ready(FEATURE_SOUND_EVENTS),
                self.report.feature_ready(FEATURE_MODEL),
                self.report.feature_ready(FEATURE_CAMERA)
            );
            self.log(LogLevel::Info, &line);
        }
    }

    fn weapon_read(&mut self) -> Result<Option<WeaponState>, i32> {
        if !self.weapon_functions_verified {
            return Err(UNSUPPORTED);
        }
        let Some(hash) = self.selected_weapon_hash() else {
            return Ok(None);
        };
        let name = self.gun_name(hash).unwrap_or_default();
        let mut game = crate::stats::stock_for_game(hash, &name);
        // Verified runtime fields: the accuracy block and the raw damage
        // block. The four menu stat rows still have no verified runtime
        // address, so they stay modelled in the editor only.
        let accuracy_block = self
            .weapon_stats_block(hash)
            .and_then(|block| self.read_accuracy_block(block));
        let raw = self
            .weapon_data(hash)
            .and_then(|data| self.read_raw_damage(data));
        let mut raw_damage_min = 0.0;
        if let Some((damage, min)) = raw {
            game.raw_damage = damage;
            raw_damage_min = min;
        }
        let stats_valid = accuracy_block.is_some() || raw.is_some();
        Ok(Some(WeaponState {
            weapon_id: hash,
            flags: WEAPON_EQUIPPED | if stats_valid { WEAPON_STATS_VALID } else { 0 },
            game,
            accuracy_block: accuracy_block.unwrap_or_default(),
            raw_damage_min,
            ..WeaponState::default()
        }))
    }

    fn weapon_present(&mut self) -> bool {
        if !self.weapon_functions_verified {
            return true;
        }
        self.selected_weapon_hash().is_some()
    }

    fn weapon_write(&mut self, state: &WeaponState) -> Result<(), i32> {
        if state.flags & WEAPON_STATS_VALID == 0 {
            return Err(UNSUPPORTED);
        }
        let block = self.weapon_stats_block(state.weapon_id);
        let data = self.weapon_data(state.weapon_id);
        if block.is_none() && data.is_none() {
            return Err(3);
        }
        let existing = self.saved_weapon.get(&state.weapon_id).copied();
        let mut saved = existing.unwrap_or(SavedWeapon {
            block: None,
            base_accuracy: AccuracyBlock::default(),
            data: None,
            base_raw_damage: 0.0,
            base_raw_damage_min: 0.0,
        });
        let mut changed = existing.is_none();
        if let Some(block) = block {
            if saved.block != Some(block) {
                saved.block = Some(block);
                saved.base_accuracy = match self.read_accuracy_block(block) {
                    Some(values) => values,
                    None => return Err(3),
                };
                changed = true;
            }
        } else if existing.is_none() {
            saved.block = None;
            changed = true;
        }
        if let Some(data) = data {
            if saved.data != Some(data) {
                saved.data = Some(data);
                let (base_raw_damage, base_raw_damage_min) = match self.read_raw_damage(data) {
                    Some(values) => values,
                    None => return Err(3),
                };
                saved.base_raw_damage = base_raw_damage;
                saved.base_raw_damage_min = base_raw_damage_min;
                changed = true;
            }
        } else if existing.is_none() {
            saved.data = None;
            changed = true;
        }
        if changed {
            self.saved_weapon.insert(state.weapon_id, saved);
        }
        if let Some(block) = block {
            if !self.write_accuracy_block(block, state.accuracy_block) {
                let _ = self.write_accuracy_block(block, saved.base_accuracy);
                return Err(4);
            }
        }
        if let Some(data) = data {
            if !self.write_raw_damage(data, state.game.raw_damage, state.raw_damage_min) {
                if let Some(block) = block {
                    let _ = self.write_accuracy_block(block, saved.base_accuracy);
                }
                let _ = self.write_raw_damage(
                    data,
                    saved.base_raw_damage,
                    saved.base_raw_damage_min,
                );
                return Err(4);
            }
        }
        Ok(())
    }

    fn weapon_restore(&mut self, weapon_id: u32) -> Result<(), i32> {
        let Some(saved) = self.saved_weapon.get(&weapon_id).copied() else {
            return Ok(());
        };
        let current_block = self.weapon_stats_block(weapon_id);
        let current_data = self.weapon_data(weapon_id);
        if let Some(block) = saved.block {
            match current_block {
                Some(current) if current == block => {
                    if !self.write_accuracy_block(block, saved.base_accuracy) {
                        return Err(4);
                    }
                }
                Some(_) => {}
                None => return Err(4),
            }
        }
        if let Some(data) = saved.data {
            match current_data {
                Some(current) if current == data => {
                    if !self.write_raw_damage(data, saved.base_raw_damage, saved.base_raw_damage_min) {
                        return Err(4);
                    }
                }
                Some(_) => {}
                None => return Err(4),
            }
        }
        self.saved_weapon.remove(&weapon_id);
        Ok(())
    }

    fn sound_play(&mut self, path: &Path, _channel: SoundChannel, _volume: f32) -> Result<(), i32> {
        audio::play_wav(path)
    }

    fn sound_stop(&mut self) {
        audio::stop_wav();
    }

    fn sound_preload(&mut self, path: &Path) -> Result<(), i32> {
        audio::preload_wav(path)
    }

    fn sound_cache_log(&mut self) -> Vec<String> {
        audio::take_cache_log()
    }

    fn gun_model(&mut self, weapon_id: u32) -> Option<GunModel> {
        if !self.model_functions_verified {
            return None;
        }
        let entity_key = self
            .local_player_ped()
            .and_then(|ped| self.engine.current_weapon_entity(ped).ok())
            .and_then(|entity| self.engine.model_key_from_entity(entity));
        let (key, info, bounds) = if let Some(key) = entity_key {
            // Prefer the equipped weapon entity's own model key. The game's
            // last lookup can still be a different model when no gameplay
            // lookup happened since the weapon changed.
            let last_match = hooks::last_model_lookup()
                .filter(|(last_key, _)| *last_key == key)
                .and_then(|(_, last_info)| {
                    hooks::model_bounds_at(last_info)
                        .and_then(|(min, max)| gun_bounds_filter(min, max))
                        .map(|bounds| (last_info, bounds))
                });
            if let Some(found) = self.lookup_model_box(key) {
                let found_bounds = found
                    .bounds
                    .and_then(|bounds| gun_bounds_filter(bounds.min, bounds.max));
                if let Some(bounds) = found_bounds {
                    (key, found.handle as usize, bounds)
                } else if let Some((_, bounds)) = last_match {
                    (key, found.handle as usize, bounds)
                } else {
                    self.note_missing_native("GET_MODEL_DIMENSIONS");
                    return None;
                }
            } else if let Some((last_info, bounds)) = last_match {
                (key, last_info, bounds)
            } else {
                self.note_missing_native("GET_MODEL_DIMENSIONS");
                return None;
            }
        } else {
            let Some((key, info)) = hooks::last_model_lookup() else {
                self.note_missing_native("GET_ENTITY_MODEL");
                return None;
            };
            let Some(bounds) = hooks::model_bounds_at(info)
                .and_then(|(min, max)| gun_bounds_filter(min, max))
            else {
                self.note_missing_native("GET_MODEL_DIMENSIONS");
                return None;
            };
            (key, info, bounds)
        };
        self.note_equipped_model_key(key);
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
        if !self.model_note_logged {
            self.model_note_logged = true;
            let source = model
                .override_glb
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "game gun box".to_string());
            let modeled = model
                .placements
                .iter()
                .filter(|placement| placement.model_key.is_some())
                .count();
            let shapes = model.placements.len() - modeled;
            let line = format!(
                "fitted {modeled} game model(s) and {shapes} code shape fallback(s) for weapon {weapon_id} from {source}; spawn path creates one CObject per part (model lookups seen: {})",
                hooks::model_lookup_count()
            );
            self.log(LogLevel::Info, &line);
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
            if lmb && !self.last_lmb && self.weapon_present() {
                events |= EVENT_SHOT;
            }
            self.last_lmb = lmb;
        }
        if cfg!(windows) {
            let reload = platform_key_down(0x52);
            if reload && !self.last_reload_key && self.weapon_present() {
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

    fn gun_pose(&mut self, slot: &str) -> Result<GunPose, AttachError> {
        let ped = self.local_player_ped().ok_or(AttachError::Code(1))?;
        self.engine.gun_pose(ped, slot)
    }

    fn gun_aim_pose(&mut self) -> Result<GunPose, AttachError> {
        let ped = self.local_player_ped().ok_or(AttachError::Code(1))?;
        self.engine.weapon_pose(ped)
    }

    fn laser_raycast(
        &mut self,
        start: [f32; 3],
        end: [f32; 3],
    ) -> Result<Option<[f32; 3]>, AttachError> {
        self.engine.probe_ray(start, end)
    }

    fn gun_name(&mut self, weapon_id: u32) -> Option<String> {
        gun_id_for_weapon_hash(weapon_id)
            .and_then(gun_name_for_id)
            .map(str::to_string)
    }

    fn gun_names(&mut self) -> Option<Vec<String>> {
        Some(
            GUN_CLIP_NAMES
                .iter()
                .map(|(_, name)| (*name).to_string())
                .collect(),
        )
    }

    fn gun_model_key(&mut self, _weapon_id: u32) -> Option<u64> {
        if let Some(ped) = self.local_player_ped() {
            if let Ok(entity) = self.engine.current_weapon_entity(ped) {
                if let Some(key) = self.engine.model_key_from_entity(entity) {
                    self.note_equipped_model_key(key);
                    return Some(key);
                }
            }
        }
        let key = hooks::last_model_lookup().map(|(key, _)| key)?;
        self.note_equipped_model_key(key);
        Some(key)
    }

    fn named_models(&mut self) -> Vec<NamedModel> {
        model_key::game_model_catalog()
    }

    fn part_model_bounds(&mut self, model_key: u64) -> Option<GunBounds> {
        self.lookup_model_box(model_key)
            .and_then(|found| found.bounds)
    }

    fn lookup_model_box(&mut self, model_key: u64) -> Option<crate::host::ModelBoxLookup> {
        if !self.model_functions_verified {
            return None;
        }
        // This call goes through the hooked LookupModelByKey. Keep it from
        // replacing the last real gameplay lookup used by gun_model/key.
        let _preserve = hooks::preserve_last_model_lookup();
        let (model_index, info) = self.engine.lookup_model(model_key, true).ok().flatten()?;
        let bounds = hooks::model_bounds_at(info).map(|(min, max)| GunBounds { min, max });
        Some(crate::host::ModelBoxLookup {
            model_index,
            handle: info as u64,
            bounds,
        })
    }

    fn take_handle_message(&mut self) -> Option<String> {
        self.engine.take_handle_message()
    }

    fn log_startup_model_keys(&mut self) {
        if self.model_keys_logged {
            return;
        }
        self.model_keys_logged = true;
        if let Some((key, _)) = hooks::last_model_lookup() {
            self.note_equipped_model_key(key);
        } else {
            self.log(
                LogLevel::Info,
                "model key: equipped gun pending LookupModelByKey",
            );
        }
    }

    fn attach_spawn(
        &mut self,
        _slot: &str,
        model_key: u64,
        pose: &GunPose,
    ) -> Result<usize, AttachError> {
        if model_key == 0 {
            return Err(AttachError::Code(3));
        }
        if !attach::pose_is_sane(pose) {
            return Err(AttachError::Code(2));
        }
        let model_idx = if let Some((model_idx, _)) = self.engine.lookup_model(model_key, false)? {
            model_idx
        } else {
            self.engine.stream_request(&mut self.stream, model_key)?;
            let Some((model_idx, _)) = self.engine.lookup_model(model_key, true)? else {
                return Err(AttachError::Code(4));
            };
            if self.stream.key == model_key && !self.engine.stream_ready(&self.stream)? {
                return Err(AttachError::Code(4));
            }
            model_idx
        };
        let interior = self
            .local_player_ped()
            .map(|ped| self.entity_interior(ped))
            .unwrap_or_else(|| self.engine.default_interior());
        self.engine
            .spawn_object(model_idx, model_key, pose, interior)
    }

    fn attach_pose(&mut self, object: usize) -> Option<GunPose> {
        self.engine.read_pose(object)
    }

    fn game_build(&mut self) -> String {
        self.game_build.clone()
    }

    fn attach_update(&mut self, object: usize, pose: &GunPose) -> Result<(), AttachError> {
        self.engine.set_matrix(object, pose)
    }

    fn attach_free(&mut self, object: usize) -> Result<(), AttachError> {
        self.engine.free_object(object)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        gun_bounds_filter, interior_offset, memory_weapon_state, reconcile_player_ped,
        reconcile_weapon_hash,
    };

    #[test]
    fn interior_offset_rejects_null_and_overflowing_entities() {
        assert_eq!(interior_offset(0), None);
        assert_eq!(interior_offset(0xFFFF), None);
        assert_eq!(interior_offset(0x1_0000), Some(0x1_00A0));
        assert_eq!(interior_offset(usize::MAX), None);
        assert_eq!(interior_offset(usize::MAX - 0x9F), None);
        assert_eq!(interior_offset(usize::MAX - 0xA0), Some(usize::MAX));
    }

    #[test]
    fn gun_model_bounds_reject_large_and_tiny_boxes() {
        let rifle = gun_bounds_filter([-0.6, -0.15, -0.05], [0.8, 0.15, 0.05])
            .expect("rifle box");
        assert!((rifle.length() - 1.4).abs() < 0.001);
        // A 1 m crate passes the generic model bounds check but is not a gun.
        assert!(gun_bounds_filter([-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]).is_none());
        // A tiny prop is not a gun either.
        assert!(gun_bounds_filter([0.0, 0.0, 0.0], [0.05, 0.05, 0.05]).is_none());
        // Invalid and inverted boxes are refused.
        assert!(gun_bounds_filter([0.0, 0.0, 0.0], [0.0, 0.1, 0.1]).is_none());
        assert!(gun_bounds_filter([0.5, 0.0, 0.0], [-0.5, 0.1, 0.1]).is_none());
        assert!(gun_bounds_filter([f32::NAN, 0.0, 0.0], [0.5, 0.1, 0.1]).is_none());
    }

    #[test]
    fn stale_cached_weapon_def_is_replaced_after_save_reload() {
        use super::select_weapon_def;
        let mut lookups = 0;
        // A cached pointer whose backing memory went away must not be reused.
        let (pointer, cache) = select_weapon_def(
            0x1234,
            Some((0x1234, 0xAAAA)),
            |_| false,
            |_| {
                lookups += 1;
                Some(0xBBBB)
            },
        );
        assert_eq!(lookups, 1);
        assert_eq!(pointer, Some(0xBBBB));
        assert_eq!(cache, Some((0x1234, 0xBBBB)));
        // A live cached pointer for the same hash stays cached.
        let (pointer, cache) = select_weapon_def(
            0x1234,
            Some((0x1234, 0xBBBB)),
            |pointer| pointer == 0xBBBB,
            |_| panic!("lookup must not run while cache is usable"),
        );
        assert_eq!(pointer, Some(0xBBBB));
        assert_eq!(cache, Some((0x1234, 0xBBBB)));
        // A failed lookup clears the cache so the next tick retries.
        let (pointer, cache) = select_weapon_def(0x1234, Some((0x1234, 0xBBBB)), |_| false, |_| None);
        assert_eq!(pointer, None);
        assert_eq!(cache, None);
        // A different gun hash never reuses the old gun's cache entry.
        let (pointer, cache) = select_weapon_def(
            0x9999,
            Some((0x1234, 0xBBBB)),
            |_| panic!("wrong gun cache must not be validated"),
            |hash| Some(usize::from(hash == 0x9999) * 0xCCCC),
        );
        assert_eq!(pointer, Some(0xCCCC));
        assert_eq!(cache, Some((0x9999, 0xCCCC)));
    }

    #[test]
    fn player_ped_prefers_live_memory_and_ignores_stale_hook_ped() {
        // Live memory wins over a ped left by the hook from an earlier session.
        assert_eq!(reconcile_player_ped(Ok(0x20000), 0x10000), Some(0x20000));
        // A readable zero means main menu or loading, not a read failure.
        assert_eq!(reconcile_player_ped(Ok(0), 0x10000), None);
        assert_eq!(reconcile_player_ped(Ok(0x100), 0x10000), None);
        // Only an unreadable pointer falls back to the hook value.
        assert_eq!(reconcile_player_ped(Err(()), 0x10000), Some(0x10000));
        assert_eq!(reconcile_player_ped(Err(()), 0), None);
    }

    #[test]
    fn weapon_hash_chain_treats_readable_zero_pointers_as_no_weapon() {
        assert_eq!(
            memory_weapon_state(Ok(0), |_| panic!("manager read"), |_| panic!("hash read")),
            Ok(None)
        );
        assert_eq!(
            memory_weapon_state(Ok(0x10000), |_| Ok(0), |_| panic!("hash read")),
            Ok(None)
        );
        assert_eq!(
            memory_weapon_state(Ok(0x10000), |_| Ok(0x20000), |_| Ok(0)),
            Ok(None)
        );
        assert_eq!(
            memory_weapon_state(Ok(0x10000), |_| Ok(0x20000), |_| Ok(9)),
            Ok(Some(9))
        );
        assert_eq!(
            memory_weapon_state(Err(()), |_| Ok(0x20000), |_| Ok(9)),
            Err(())
        );
        assert_eq!(
            memory_weapon_state(Ok(0x10000), |_| Err(()), |_| Ok(9)),
            Err(())
        );
        assert_eq!(
            reconcile_weapon_hash(
                0,
                7,
                memory_weapon_state(Ok(0), |_| Ok(0), |_| Ok(0))
            ),
            None
        );
    }

    #[test]
    fn weapon_hash_prefers_live_memory_and_honors_stow_zero() {
        // Live memory wins over a stale hook value after a script change.
        assert_eq!(reconcile_weapon_hash(0x1000, 7, Ok(Some(9))), Some(9));
        // Readable memory zero means unarmed even when the hook still has 7.
        assert_eq!(reconcile_weapon_hash(0x1000, 7, Ok(None)), None);
        // A hook zero is a real stow, not an uninitialized fallback.
        assert_eq!(reconcile_weapon_hash(0x1000, 0, Ok(None)), None);
        // Unreadable memory falls back to a nonzero hook value.
        assert_eq!(reconcile_weapon_hash(0x1000, 7, Err(())), Some(7));
        assert_eq!(reconcile_weapon_hash(0x1000, 0, Err(())), None);
        assert_eq!(reconcile_weapon_hash(0, 7, Err(())), None);
        assert_eq!(reconcile_weapon_hash(0, 0, Ok(None)), None);
    }
}
