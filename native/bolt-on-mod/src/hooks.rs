// SPDX-License-Identifier: GPL-3.0-or-later
//! Byte-pattern checks and detour placement for game hooks.
//!
//! The verified RVAs and entry bytes below come from BBC-mods' build 1.0.2.1
//! (stock LarpCity v1.2.2 - v1.3.x) table in `mods/chainsaw/src/rva.rs`. Each
//! pattern is checked against the mapped game image, then iced-x86 decodes
//! complete instructions from the call site, relocates any short/near branch
//! and checks the result before the patch is placed. A mismatch or scan
//! failure logs one plain line and places no patch, leaving the game running.

use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::host::{LogLevel, EVENT_SHOT, EVENT_WEAPON_CHANGED};
use crate::pattern::{GameImage, Pattern};
use crate::sdk::PluginApi;

/// One game function that Bolt-On checks before it uses or patches it.
#[derive(Clone, Copy, Debug)]
pub struct HookSpec {
    pub name: &'static str,
    /// Plain words used in the log line.
    pub label: &'static str,
    pub feature: &'static str,
    pub rva: usize,
    pub pattern: &'static str,
    /// True when the RVA and pattern are verified for stock build 1.0.2.1.
    pub verified: bool,
    pub note: &'static str,
}

const fn hook(
    name: &'static str,
    label: &'static str,
    feature: &'static str,
    rva: usize,
    pattern: &'static str,
) -> HookSpec {
    HookSpec {
        name,
        label,
        feature,
        rva,
        pattern,
        verified: true,
        note: "",
    }
}

const fn needs_game(
    name: &'static str,
    label: &'static str,
    feature: &'static str,
    note: &'static str,
) -> HookSpec {
    HookSpec {
        name,
        label,
        feature,
        rva: 0,
        pattern: "",
        verified: false,
        note,
    }
}

pub const FEATURE_WEAPON: &str = "weapon";
pub const FEATURE_ATTACHMENTS: &str = "attachments";
pub const FEATURE_SOUND_EVENTS: &str = "sound events";
pub const FEATURE_MODEL: &str = "model swap";
pub const FEATURE_CAMERA: &str = "camera FOV";

/// Stock build 1.0.2.1 hooks, in the order Bolt-On turns them on:
/// weapon-stat writer, weapon spec lookup, shot event, reload event, GLB model
/// swap. Each verified hook is patched only after the byte check, complete
/// instruction decode, branch relocation check and thread-safe patch succeed.
pub const SPECS: &[HookSpec] = &[
    hook(
        "WeaponStatWriter",
        "weapon-stat writer",
        FEATURE_ATTACHMENTS,
        0x04AA_2E50,
        "41 57 41 56 56 57 55 53 48 83",
    ),
    hook(
        "WeaponSpecLookup",
        "weapon spec lookup",
        FEATURE_ATTACHMENTS,
        0x011F_FE60,
        "48 83 EC 28 E8 27 19 E8 FE 48",
    ),
    hook(
        "ShotEvent",
        "shot event",
        FEATURE_SOUND_EVENTS,
        0x050E_1440,
        "56 57 48 83 EC 28 C5 F8 57 C0",
    ),
    needs_game(
        "ReloadEvent",
        "reload event",
        FEATURE_SOUND_EVENTS,
        "no verified reload function exists in the BBC-mods 1.0.2.1 table; reload sound keeps the R-key fallback",
    ),
    hook(
        "GunModelSwap",
        "GLB model swap",
        FEATURE_MODEL,
        0x000B_F810,
        "56 57 55 53 48 85 C9 74 4B 44",
    ),
    hook(
        "CameraFov",
        "camera FOV",
        FEATURE_CAMERA,
        0x04A2_47E0,
        "41 56 56 57 53",
    ),
];

static ORIG_SET_CURRENT_PED_WEAPON: AtomicUsize = AtomicUsize::new(0);
static ORIG_FIND_WEAPON_SPEC: AtomicUsize = AtomicUsize::new(0);
static ORIG_INIT_WPN_REF: AtomicUsize = AtomicUsize::new(0);
static ORIG_LOOKUP_MODEL: AtomicUsize = AtomicUsize::new(0);
static ORIG_CAMERA_FOV: AtomicUsize = AtomicUsize::new(0);

static SELECTED_WEAPON: Mutex<(usize, u32)> = Mutex::new((0, 0));
static LAST_SPEC: AtomicUsize = AtomicUsize::new(0);
static PENDING_EVENTS: AtomicU32 = AtomicU32::new(0);
static MODEL_LOOKUPS: AtomicUsize = AtomicUsize::new(0);
static LAST_MODEL_LOOKUP: Mutex<Option<(u64, usize)>> = Mutex::new(None);

thread_local! {
    /// Nonzero while the worker calls `LookupModelByKey` for its own box or
    /// part queries on this thread. The hook must not let those probes replace
    /// the last real game lookup that `gun_model` and `gun_model_key` use.
    static MODEL_LOOKUP_PROBE: Cell<u32> = const { Cell::new(0) };
}

/// Keeps worker-side `LookupModelByKey` probes from overwriting the last
/// gameplay lookup. The guard is thread-local and panic-safe, so a failed
/// probe never clears the saved game result or leaks state to the next call.
pub struct PreserveLastModelLookup {
    active: bool,
}

impl Drop for PreserveLastModelLookup {
    fn drop(&mut self) {
        if self.active {
            MODEL_LOOKUP_PROBE.with(|depth| depth.set(depth.get().saturating_sub(1)));
        }
    }
}

pub fn preserve_last_model_lookup() -> PreserveLastModelLookup {
    MODEL_LOOKUP_PROBE.with(|depth| depth.set(depth.get().saturating_add(1)));
    PreserveLastModelLookup { active: true }
}

fn model_lookup_probe_active() -> bool {
    MODEL_LOOKUP_PROBE.with(|depth| depth.get() != 0)
}

/// Store one lookup result unless it is invalid or it came from a worker probe.
/// Kept separate from the raw hook so the guard has a direct unit test.
pub fn record_model_lookup_result(key: u64, result: usize) {
    if !crate::engine::valid_game_pointer(result) || model_lookup_probe_active() {
        return;
    }
    *LAST_MODEL_LOOKUP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((key, result));
}

fn record_selected_weapon(ped: usize, hash: u32) {
    *SELECTED_WEAPON
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = (ped, hash);
}

/// Run mod-side hook logic inside a panic boundary. The original game function
/// is always called outside this guard, so a panic never unwinds across FFI.
fn ffi_guard<T>(fallback: T, run: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(run)).unwrap_or(fallback)
}

fn store_original(name: &str, original: usize) {
    match name {
        "WeaponStatWriter" => ORIG_SET_CURRENT_PED_WEAPON.store(original, Ordering::Release),
        "WeaponSpecLookup" => ORIG_FIND_WEAPON_SPEC.store(original, Ordering::Release),
        "ShotEvent" => ORIG_INIT_WPN_REF.store(original, Ordering::Release),
        "GunModelSwap" => ORIG_LOOKUP_MODEL.store(original, Ordering::Release),
        "CameraFov" => ORIG_CAMERA_FOV.store(original, Ordering::Release),
        _ => {}
    }
}

/// Address of the hook callback for a spec name, or 0 for no hook.
pub fn hook_address(name: &str) -> usize {
    match name {
        "WeaponStatWriter" => hook_set_current_ped_weapon as *const () as usize,
        "WeaponSpecLookup" => hook_find_weapon_spec as *const () as usize,
        "ShotEvent" => hook_init_wpn_ref as *const () as usize,
        "GunModelSwap" => hook_lookup_model_by_key as *const () as usize,
        "CameraFov" => hook_camera_fov as *const () as usize,
        _ => 0,
    }
}

/// `SET_CURRENT_PED_WEAPON(ped, weapon_hash, force, ...)`. Calls the original
/// first, then records the equipped weapon and wakes the worker for a reapply.
extern "system" fn hook_set_current_ped_weapon(
    ped: usize,
    weapon_hash: u32,
    force: u8,
    arg4: u32,
    arg5: u8,
    arg6: u8,
    arg7: u32,
) -> u8 {
    let original = ORIG_SET_CURRENT_PED_WEAPON.load(Ordering::Acquire);
    if original == 0 {
        return 0;
    }
    // SAFETY: trampoline has the original function's signature and lifetime.
    let f: extern "system" fn(usize, u32, u8, u32, u8, u8, u32) -> u8 =
        unsafe { std::mem::transmute(original) };
    let result = f(ped, weapon_hash, force, arg4, arg5, arg6, arg7);
    ffi_guard((), || {
        record_selected_weapon(ped, weapon_hash);
        if crate::user_settings::mod_enabled() {
            PENDING_EVENTS.fetch_or(EVENT_WEAPON_CHANGED, Ordering::AcqRel);
        }
    });
    result
}

/// `FindWeaponSpec(spec_hash) -> spec`. Calls the original and remembers the
/// last spec pointer for the worker.
extern "system" fn hook_find_weapon_spec(spec_hash: u32) -> usize {
    let original = ORIG_FIND_WEAPON_SPEC.load(Ordering::Acquire);
    if original == 0 {
        return 0;
    }
    // SAFETY: trampoline has the original function's signature and lifetime.
    let f: extern "system" fn(u32) -> usize = unsafe { std::mem::transmute(original) };
    let spec = f(spec_hash);
    ffi_guard((), || {
        if spec != 0 && crate::user_settings::mod_enabled() {
            LAST_SPEC.store(spec, Ordering::Release);
        }
    });
    spec
}

/// `InitWpnRef(out, arg)`. Calls the original, then marks the shot event.
extern "system" fn hook_init_wpn_ref(out: *mut u8, arg: u32) {
    let original = ORIG_INIT_WPN_REF.load(Ordering::Acquire);
    if original == 0 {
        return;
    }
    // SAFETY: trampoline has the original function's signature and lifetime.
    let f: extern "system" fn(*mut u8, u32) = unsafe { std::mem::transmute(original) };
    f(out, arg);
    ffi_guard((), || {
        if crate::user_settings::mod_enabled() {
            PENDING_EVENTS.fetch_or(EVENT_SHOT, Ordering::AcqRel);
        }
    });
}

/// `LookupModelByKey(key, out_idx, allow_non_resident) -> model_info`. Calls
/// the original and counts model lookups so the worker can report the hook.
extern "system" fn hook_lookup_model_by_key(key: u64, out_idx: *mut u32, allow: u8) -> usize {
    let original = ORIG_LOOKUP_MODEL.load(Ordering::Acquire);
    if original == 0 {
        return 0;
    }
    // SAFETY: trampoline has the original function's signature and lifetime.
    let f: extern "system" fn(u64, *mut u32, u8) -> usize =
        unsafe { std::mem::transmute(original) };
    let result = f(key, out_idx, allow);
    // Keep the last model lookup fresh even while the mod is off, so a later
    // F8 enable or F1 editor does not reuse a stale gun model box. Worker
    // probes for part models or the F7 box dump are excluded by the guard.
    ffi_guard((), || {
        record_model_lookup_result(key, result);
        if crate::user_settings::mod_enabled() {
            MODEL_LOOKUPS.fetch_add(1, Ordering::Relaxed);
        }
    });
    result
}

/// `CameraFov(cam_frame, cam_mgr, viewport)`. The game's per-frame camera
/// viewport builder. Before the original runs, narrow the local camera frame's
/// vertical FOV (`+0x50`) by the fitted optic's zoom while the game is aiming.
/// The title's own camera frame is not written, so the change does not
/// compound and stock returns as soon as the optic is removed or the mod is
/// off. Any read/write failure leaves the FOV untouched and the game running.
extern "system" fn hook_camera_fov(cam_frame: usize, cam_mgr: usize, viewport: usize) {
    let original = ORIG_CAMERA_FOV.load(Ordering::Acquire);
    if original == 0 {
        return;
    }
    ffi_guard((), || {
        let zoom = crate::optics::zoom();
        if zoom > 1.0
            && crate::user_settings::mod_enabled()
            && crate::user_settings::gun_allowed()
        {
            if let Some(at) = cam_frame.checked_add(0x50) {
                let mut bytes = [0u8; 4];
                if crate::engine::read_game_bytes(at, &mut bytes) {
                    let fov = f32::from_le_bytes(bytes);
                    let made = crate::optics::zoomed_fov(fov, zoom);
                    if made < fov {
                        let _ = crate::engine::write_game_bytes(at, &made.to_le_bytes());
                    }
                }
            }
        }
    });
    // SAFETY: the trampoline has the original function's signature and
    // lifetime; the byte check and detour planner placed it for this function.
    let f: extern "system" fn(usize, usize, usize) = unsafe { std::mem::transmute(original) };
    f(cam_frame, cam_mgr, viewport);
}

/// Event bits raised by the game hooks since the last call.
pub fn take_events() -> u32 {
    PENDING_EVENTS.swap(0, Ordering::AcqRel)
}

/// Drop event bits raised before the mod was turned off, so F8 on does not
/// replay an old shot or reload.
pub fn clear_events() {
    PENDING_EVENTS.store(0, Ordering::Release);
}

/// Last equipped ped and weapon hash seen by the `SetCurrentPedWeapon` hook.
pub fn selected_weapon() -> (usize, u32) {
    *SELECTED_WEAPON
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn last_weapon_spec() -> usize {
    LAST_SPEC.load(Ordering::Acquire)
}

pub fn model_lookup_count() -> usize {
    MODEL_LOOKUPS.load(Ordering::Relaxed)
}

/// The last model key and `CBaseModelInfo*` seen by the `LookupModelByKey`
/// hook. The pointer is only read while it is still in the game image's
/// address range; a stale or zero pointer is refused.
pub fn last_model_lookup() -> Option<(u64, usize)> {
    let pair = *LAST_MODEL_LOOKUP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    match pair {
        Some((key, info)) if key != 0 && crate::engine::valid_game_pointer(info) => {
            Some((key, info))
        }
        _ => None,
    }
}

/// Read `m_bbMin` / `m_bbMax` from one checked `CBaseModelInfo` pointer.
/// BBC-mods verifies `+0x30` and `+0x40` as three `f32` values each.
pub fn model_bounds_at(info: usize) -> Option<([f32; 3], [f32; 3])> {
    if !crate::engine::valid_game_pointer(info) {
        return None;
    }
    let mut min_bytes = [0u8; 12];
    let mut max_bytes = [0u8; 12];
    let min_at = info.checked_add(0x30)?;
    let max_at = info.checked_add(0x40)?;
    if !crate::engine::read_game_bytes(min_at, &mut min_bytes)
        || !crate::engine::read_game_bytes(max_at, &mut max_bytes)
    {
        return None;
    }
    let min = [
        f32::from_le_bytes(min_bytes[0..4].try_into().ok()?),
        f32::from_le_bytes(min_bytes[4..8].try_into().ok()?),
        f32::from_le_bytes(min_bytes[8..12].try_into().ok()?),
    ];
    let max = [
        f32::from_le_bytes(max_bytes[0..4].try_into().ok()?),
        f32::from_le_bytes(max_bytes[4..8].try_into().ok()?),
        f32::from_le_bytes(max_bytes[8..12].try_into().ok()?),
    ];
    if !min.iter().chain(max.iter()).all(|value| value.is_finite()) {
        return None;
    }
    let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    if !size.iter().all(|value| *value > 0.0 && *value <= 5.0) {
        return None;
    }
    Some((min, max))
}

/// The real model box from the last `LookupModelByKey` result. BBC-mods'
/// `CBaseModelInfo` layout is verified at `+0x30` (`m_bbMin`) and `+0x40`
/// (`m_bbMax`), each three `f32` values. A box that is not finite, not
/// positive on every axis, or not gun-sized is refused.
pub fn model_bounds_from_last_lookup() -> Option<([f32; 3], [f32; 3])> {
    let (_, info) = last_model_lookup()?;
    let (min, max) = model_bounds_at(info)?;
    sane_gun_box(min, max).then_some((min, max))
}

/// A model box is accepted only when it is finite, positive on every axis and
/// shaped like a gun: 0.15 m to 2.5 m long, at most 0.8 m high and 0.5 m wide.
/// This keeps a random prop lookup from being used as the gun box.
pub fn sane_gun_box(min: [f32; 3], max: [f32; 3]) -> bool {
    if !min.iter().chain(max.iter()).all(|v| v.is_finite()) {
        return false;
    }
    let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    size.iter().all(|v| *v > 0.0)
        && (0.15..=2.5).contains(&size[0])
        && size[1] <= 0.8
        && size[2] <= 0.5
}

#[derive(Clone, Debug, Default)]
pub struct VerifyReport {
    pub verified: Vec<&'static str>,
    pub mismatched: Vec<String>,
    pub unverified: Vec<&'static str>,
    pub patched: Vec<&'static str>,
    pub failed: Vec<String>,
}

impl VerifyReport {
    /// A feature is on when at least one verified hook for it was placed and
    /// every verified hook for that feature was placed. An unverified scan
    /// logs its reason and does not stop the game or other hooks.
    pub fn feature_ready(&self, feature: &str) -> bool {
        let specs: Vec<&HookSpec> = SPECS
            .iter()
            .filter(|spec| spec.feature == feature && spec.verified)
            .collect();
        !specs.is_empty() && specs.iter().all(|spec| self.patched.contains(&spec.name))
    }

    pub fn any_unverified(&self) -> bool {
        !self.unverified.is_empty()
    }
}

/// Merge a later hook install report into the startup report.
pub fn merge_report(into: &mut VerifyReport, from: VerifyReport) {
    into.verified.extend(from.verified);
    into.mismatched.extend(from.mismatched);
    into.unverified.extend(from.unverified);
    into.patched.extend(from.patched);
    into.failed.extend(from.failed);
}

fn read_window(image: &dyn GameImage, rva: usize, want: usize) -> Option<Vec<u8>> {
    for len in (1..=want).rev() {
        let mut buffer = vec![0u8; len];
        if image.read(rva, &mut buffer) {
            return Some(buffer);
        }
    }
    None
}

/// Check every spec's bytes at its RVA and, when a hook address is given for a
/// verified spec, plan and place the detour. A mismatch or scan failure logs
/// one plain line and places nothing.
pub fn verify_and_install(
    api: &mut dyn PluginApi,
    image: &dyn GameImage,
    base: usize,
    specs: &[HookSpec],
    hooks: &[usize],
) -> VerifyReport {
    let mut report = VerifyReport::default();
    for (index, spec) in specs.iter().enumerate() {
        if !spec.verified {
            api.log(
                LogLevel::Warn,
                &format!(
                    "Bolt-On: {} scan failed: {}; no patch placed, game keeps running",
                    spec.label, spec.note
                ),
            );
            report.unverified.push(spec.name);
            continue;
        }
        let pattern = match Pattern::parse(spec.pattern) {
            Ok(pattern) => pattern,
            Err(why) => {
                let line = format!(
                    "Bolt-On: {} scan failed: invalid byte pattern for {} ({why}); no patch placed, game keeps running",
                    spec.label, spec.name
                );
                api.log(LogLevel::Error, &line);
                report.failed.push(spec.name.to_string());
                continue;
            }
        };
        let Some(window) = read_window(image, spec.rva, 64) else {
            let line = format!(
                "Bolt-On: {} scan failed: cannot read game bytes at +0x{:X}; no patch placed, game keeps running",
                spec.label, spec.rva
            );
            api.log(LogLevel::Warn, &line);
            report.mismatched.push(spec.name.to_string());
            continue;
        };
        if window.len() < pattern.len() || !pattern.matches_bytes(&window) {
            let line = format!(
                "Bolt-On: {} scan failed: game bytes do not match {} at +0x{:X} (wanted {}); no patch placed, game keeps running",
                spec.label,
                spec.name,
                spec.rva,
                pattern.text()
            );
            api.log(LogLevel::Warn, &line);
            report.mismatched.push(spec.name.to_string());
            continue;
        }
        if pattern.exact_bytes().is_none() {
            let line = format!(
                "Bolt-On: {} scan failed: {} pattern has wildcards, so it cannot be checked as detour bytes; no patch placed, game keeps running",
                spec.label, spec.name
            );
            api.log(LogLevel::Warn, &line);
            report.failed.push(spec.name.to_string());
            continue;
        }
        if base == 0 {
            let line = format!(
                "Bolt-On: {} scan failed: game base address is 0; no patch placed, game keeps running",
                spec.label
            );
            api.log(LogLevel::Warn, &line);
            report.failed.push(spec.name.to_string());
            continue;
        }
        let Some(target) = base.checked_add(spec.rva) else {
            let line = format!(
                "Bolt-On: {} scan failed: target address +0x{:X} overflows the address space; no patch placed, game keeps running",
                spec.label, spec.rva
            );
            api.log(LogLevel::Warn, &line);
            report.failed.push(spec.name.to_string());
            continue;
        };
        let plan = match crate::detour::plan_window(&window, target, pattern.len(), pattern.len()) {
            Ok(plan) => plan,
            Err(why) => {
                let line = format!(
                    "Bolt-On: {} scan failed: {why}; no patch placed, game keeps running",
                    spec.label
                );
                api.log(LogLevel::Warn, &line);
                report.failed.push(spec.name.to_string());
                continue;
            }
        };
        // Check relocation before touching the game image.
        let Some(relocation) = target.checked_add(0x1000_0000) else {
            let line = format!(
                "Bolt-On: {} scan failed: relocation address overflows the address space; no patch placed, game keeps running",
                spec.label
            );
            api.log(LogLevel::Warn, &line);
            report.failed.push(spec.name.to_string());
            continue;
        };
        if let Err(why) = plan.relocate(relocation) {
            let line = format!(
                "Bolt-On: {} scan failed: {why}; no patch placed, game keeps running",
                spec.label
            );
            api.log(LogLevel::Warn, &line);
            report.failed.push(spec.name.to_string());
            continue;
        }
        report.verified.push(spec.name);

        let hook = hooks.get(index).copied().unwrap_or(0);
        if hook == 0 {
            api.log(
                LogLevel::Warn,
                &format!(
                    "Bolt-On: {} check passed, but no hook callback is wired; no patch placed, game keeps running",
                    spec.label
                ),
            );
            continue;
        }
        let mut original = 0usize;
        let mut publish = |value: usize| store_original(spec.name, value);
        match api.detour_with_publish(target, &plan, hook, &mut original, &mut publish) {
            Ok(()) => {
                report.patched.push(spec.name);
                api.log(
                    LogLevel::Info,
                    &format!(
                        "Bolt-On: {} hook placed at {} (+0x{:X}): {} bytes moved, {} branch(es) relocated",
                        spec.label, spec.name, spec.rva, plan.entry_len, plan.branch_count
                    ),
                );
            }
            Err(why) => {
                api.log(
                    LogLevel::Warn,
                    &format!(
                        "Bolt-On: {} hook placement failed: {why}; no patch placed, game keeps running",
                        spec.label
                    ),
                );
                report.failed.push(spec.name.to_string());
            }
        }
    }
    report
}

/// View of the mapped game image on Windows. Reads use `ReadProcessMemory`,
/// like BBC-mods' startup prologue checks. On other systems reads fail and
/// tests use `SliceImage`.
pub struct WinImage {
    pub base: usize,
}

#[cfg(windows)]
impl GameImage for WinImage {
    fn read(&self, rva: usize, out: &mut [u8]) -> bool {
        if self.base == 0 || out.is_empty() {
            return false;
        }
        let Some(address) = self.base.checked_add(rva) else {
            return false;
        };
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
        // SAFETY: reading the mapped title image; buffer is valid for out.len() bytes.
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
}

#[cfg(not(windows))]
impl GameImage for WinImage {
    fn read(&self, _rva: usize, _out: &mut [u8]) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detour::DetourPlan;
    use crate::pattern::SliceImage;

    static MODEL_LOOKUP_TEST_LOCK: Mutex<()> = Mutex::new(());
    static SELECTED_WEAPON_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[derive(Default)]
    struct FakeApi {
        logs: Vec<String>,
        detours: Vec<(usize, usize)>,
        fail_detour: bool,
        publish_calls: usize,
        observed_original: Option<usize>,
        orig_camera_after_publish: Option<usize>,
    }

    impl PluginApi for FakeApi {
        fn log(&mut self, _level: LogLevel, message: &str) {
            self.logs.push(message.to_string());
        }
        fn register_switch(
            &mut self,
            _g: &str,
            _k: &str,
            _l: &str,
            _h: &str,
            _get: extern "C" fn() -> bool,
            _set: extern "C" fn(bool),
        ) {
        }
        fn detour(
            &mut self,
            target: usize,
            plan: &DetourPlan,
            _hook: usize,
            original_out: &mut usize,
        ) -> Result<(), String> {
            if self.fail_detour {
                return Err("test failure".to_string());
            }
            *original_out = target + 0x100;
            self.detours.push((target, plan.entry_len));
            Ok(())
        }
        fn detour_with_publish(
            &mut self,
            target: usize,
            plan: &DetourPlan,
            hook: usize,
            original_out: &mut usize,
            publish: &mut dyn FnMut(usize),
        ) -> Result<(), String> {
            self.detour(target, plan, hook, original_out)?;
            publish(*original_out);
            self.publish_calls += 1;
            self.observed_original = Some(*original_out);
            self.orig_camera_after_publish = Some(ORIG_CAMERA_FOV.load(Ordering::Acquire));
            Ok(())
        }
    }

    fn image_with(layout: &[(usize, &[u8])]) -> Vec<u8> {
        let mut image = vec![0x90u8; 0x200];
        for (rva, bytes) in layout {
            image[*rva..*rva + bytes.len()].copy_from_slice(bytes);
        }
        image
    }

    #[test]
    fn verifies_pattern_before_patch_and_skips_on_mismatch() {
        let specs = &[
            hook(
                "Good",
                "good hook",
                FEATURE_ATTACHMENTS,
                0x10,
                "48 83 EC 28 48 85 C0",
            ),
            hook(
                "Bad",
                "bad hook",
                FEATURE_ATTACHMENTS,
                0x40,
                "48 89 5C 24 08 57",
            ),
            needs_game(
                "Later",
                "later hook",
                FEATURE_MODEL,
                "needs a verified model hook",
            ),
        ];
        let image = image_with(&[
            (0x10, &[0x48, 0x83, 0xEC, 0x28, 0x48, 0x85, 0xC0]),
            (0x40, &[0x90, 0x90, 0x90, 0x90, 0x90, 0x90]),
        ]);
        let fake_image = SliceImage { bytes: &image };
        let mut api = FakeApi::default();
        let report = verify_and_install(
            &mut api,
            &fake_image,
            0x1_4000_0000,
            specs,
            &[0x1_5000_0000, 0x1_5000_1000, 0],
        );
        assert_eq!(report.verified, vec!["Good"]);
        assert!(report.mismatched.contains(&"Bad".to_string()));
        assert_eq!(report.unverified, vec!["Later"]);
        assert_eq!(report.patched, vec!["Good"]);
        assert_eq!(api.detours, vec![(0x1_4000_0010, 7)]);
        let text = api.logs.join("\n");
        assert!(text.contains("bad hook scan failed"), "{text}");
        assert!(text.contains("game bytes do not match"), "{text}");
        assert!(text.contains("no patch placed"), "{text}");
        assert!(text.contains("later hook scan failed"), "{text}");
    }

    #[test]
    fn invalid_or_wrapping_base_places_no_patch() {
        let specs = &[hook(
            "Good",
            "good hook",
            FEATURE_ATTACHMENTS,
            0x10,
            "48 83 EC 28 48 85 C0",
        )];
        let image = image_with(&[(0x10, &[0x48, 0x83, 0xEC, 0x28, 0x48, 0x85, 0xC0])]);
        let fake_image = SliceImage { bytes: &image };

        // A zero base or a base + RVA that wraps must not become a low patch target.
        for base in [0usize, usize::MAX - 0x10 + 1, usize::MAX - 0x10] {
            let mut api = FakeApi::default();
            let report = verify_and_install(&mut api, &fake_image, base, specs, &[0x2000]);
            assert!(report.patched.is_empty(), "base {base:#x}: {report:?}");
            assert!(report.failed.contains(&"Good".to_string()), "{report:?}");
            assert!(api.detours.is_empty(), "base {base:#x}: {:?}", api.detours);
            let text = api.logs.join("\n");
            assert!(text.contains("good hook scan failed"), "{text}");
            assert!(text.contains("no patch placed"), "{text}");
        }

        // A valid target whose relocation copy address overflows is refused.
        let base = usize::MAX - 0x1000_0000 - 0x10 + 1;
        let mut api = FakeApi::default();
        let report = verify_and_install(&mut api, &fake_image, base, specs, &[0x2000]);
        assert!(report.patched.is_empty(), "{report:?}");
        assert!(report.failed.contains(&"Good".to_string()), "{report:?}");
        assert!(api.detours.is_empty());
        assert!(api.logs.join("\n").contains("relocation address overflows"));
    }

    #[test]
    fn wildcard_pattern_verifies_but_is_not_patched() {
        let specs = &[hook(
            "Wild",
            "wildcard hook",
            FEATURE_WEAPON,
            0x0,
            "48 8B 05 ?? ?? ?? ??",
        )];
        let mut image = vec![0u8; 64];
        image[0..7].copy_from_slice(&[0x48, 0x8B, 0x05, 1, 2, 3, 4]);
        let fake_image = SliceImage { bytes: &image };
        let mut api = FakeApi::default();
        let report = verify_and_install(&mut api, &fake_image, 0x1000, specs, &[0x2000]);
        assert!(report.verified.is_empty());
        assert!(report.patched.is_empty());
        assert!(api.detours.is_empty());
        assert!(api.logs.join("\n").contains("wildcards"));
    }

    #[test]
    fn worker_lookup_probe_does_not_replace_the_last_game_lookup() {
        let _serial = MODEL_LOOKUP_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let old = *LAST_MODEL_LOOKUP
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *LAST_MODEL_LOOKUP
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((0x1111, 0x2_2222));
        record_model_lookup_result(0x3333, 0x4_4444);
        assert_eq!(last_model_lookup(), Some((0x3333, 0x4_4444)));
        {
            let _guard = preserve_last_model_lookup();
            record_model_lookup_result(0xAAAA, 0xB_BBBB);
            let _nested = preserve_last_model_lookup();
            record_model_lookup_result(0xCCCC, 0xD_DDDD);
            assert_eq!(last_model_lookup(), Some((0x3333, 0x4_4444)));
        }
        record_model_lookup_result(0x5555, 0x6_6666);
        assert_eq!(last_model_lookup(), Some((0x5555, 0x6_6666)));
        // A panic inside a guarded probe still releases the thread-local guard.
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let _guard = preserve_last_model_lookup();
            panic!("probe failure");
        }));
        record_model_lookup_result(0x7777, 0x8_8888);
        assert_eq!(last_model_lookup(), Some((0x7777, 0x8_8888)));
        *LAST_MODEL_LOOKUP
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = old;
    }

    #[test]
    fn model_lookup_pair_never_tears_under_concurrent_updates() {
        let _serial = MODEL_LOOKUP_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let old = *LAST_MODEL_LOOKUP
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        record_model_lookup_result(0x1_0000, 0x2_0000);
        let done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                for i in 0..100_000u64 {
                    record_model_lookup_result(0x1_0000 + i, 0x2_0000 + i as usize);
                }
                done.store(true, Ordering::Release);
            });
            let mut seen = 0usize;
            while !done.load(Ordering::Acquire) {
                if let Some((key, info)) = last_model_lookup() {
                    assert_eq!(
                        info as u64 - key,
                        0x1_0000,
                        "torn model lookup snapshot: key=0x{key:X} info=0x{info:X}"
                    );
                    seen += 1;
                }
            }
            assert!(seen > 0, "reader never observed a lookup pair");
        });
        *LAST_MODEL_LOOKUP
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = old;
    }

    #[test]
    fn selected_weapon_pair_never_tears_under_concurrent_updates() {
        let _serial = SELECTED_WEAPON_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let old = *SELECTED_WEAPON
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        record_selected_weapon(0x1_0000, 0);
        let done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                for i in 0..100_000u32 {
                    record_selected_weapon(0x1_0000 + i as usize, i);
                }
                done.store(true, Ordering::Release);
            });
            let mut seen = 0usize;
            while !done.load(Ordering::Acquire) {
                let (ped, hash) = selected_weapon();
                assert_eq!(
                    ped as u64 - hash as u64,
                    0x1_0000,
                    "torn selected weapon snapshot: ped=0x{ped:X} hash=0x{hash:X}"
                );
                seen += 1;
            }
            assert!(seen > 0, "reader never observed a weapon pair");
        });
        *SELECTED_WEAPON
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = old;
    }

    #[test]
    fn hook_install_publishes_original_before_detour_returns() {
        let specs = &[hook(
            "CameraFov",
            "camera FOV",
            FEATURE_CAMERA,
            0x10,
            "48 83 EC 28 48 85 C0",
        )];
        let image = image_with(&[(0x10, &[0x48, 0x83, 0xEC, 0x28, 0x48, 0x85, 0xC0])]);
        let old = ORIG_CAMERA_FOV.swap(0, Ordering::AcqRel);
        let mut api = FakeApi::default();
        let report = verify_and_install(
            &mut api,
            &SliceImage { bytes: &image },
            0x1_4000_0000,
            specs,
            &[0x2000],
        );
        ORIG_CAMERA_FOV.store(old, Ordering::Release);
        assert_eq!(report.patched, vec!["CameraFov"]);
        assert_eq!(api.publish_calls, 1);
        assert_eq!(api.observed_original, Some(0x1_4000_0110));
        assert_eq!(
            api.orig_camera_after_publish,
            Some(0x1_4000_0110),
            "original trampoline was not published before detour returned"
        );
    }

    #[test]
    fn ffi_guard_contains_panics_and_keeps_the_fallback() {
        assert_eq!(ffi_guard(7, || 9), 9);
        assert_eq!(ffi_guard(7, || panic!("hook body failed")), 7);
    }

    #[test]
    fn gun_box_filter_accepts_rifles_and_rejects_props() {
        assert!(sane_gun_box([-0.6, -0.15, -0.05], [0.8, 0.15, 0.05]));
        assert!(sane_gun_box([-0.2, -0.08, -0.03], [0.35, 0.08, 0.03]));
        // A crate or a building is too tall or too wide.
        assert!(!sane_gun_box([-1.0, -1.0, -1.0], [1.0, 1.0, 1.0]));
        // A tiny prop is too short.
        assert!(!sane_gun_box([-0.01, -0.01, -0.01], [0.01, 0.01, 0.01]));
        // A flat or inverted box is refused.
        assert!(!sane_gun_box([0.0, 0.0, 0.0], [0.0, 0.1, 0.1]));
        assert!(!sane_gun_box([0.5, 0.0, 0.0], [-0.5, 0.1, 0.1]));
        // A non-finite value is refused.
        assert!(!sane_gun_box([f32::NAN, 0.0, 0.0], [0.5, 0.1, 0.1]));
    }

    #[test]
    fn camera_fov_spec_is_verified_and_wired() {
        let spec = SPECS
            .iter()
            .find(|spec| spec.name == "CameraFov")
            .expect("CameraFov spec");
        assert_eq!(spec.feature, FEATURE_CAMERA);
        assert_eq!(spec.rva, 0x04A2_47E0);
        assert_eq!(spec.pattern, "41 56 56 57 53");
        assert!(spec.verified);
        assert_ne!(hook_address("CameraFov"), 0);
    }

    #[test]
    fn stock_patterns_include_branch_and_incomplete_instruction_cases() {
        let mut image = vec![0x90u8; 0x600];
        // WeaponStatWriter: pattern ends mid `sub rsp, ...`.
        image[0x20..0x2C].copy_from_slice(&[
            0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28,
        ]);
        // WeaponSpecLookup: contains a near call.
        image[0x80..0x8C].copy_from_slice(&[
            0x48, 0x83, 0xEC, 0x28, 0xE8, 0x27, 0x19, 0xE8, 0xFE, 0x48, 0x85, 0xC0,
        ]);
        // ShotEvent: complete prologue, no branch.
        image[0x100..0x10A]
            .copy_from_slice(&[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0xC5, 0xF8, 0x57, 0xC0]);
        // GunModelSwap: short je inside the pattern window.
        image[0x180..0x190].copy_from_slice(&[
            0x56, 0x57, 0x55, 0x53, 0x48, 0x85, 0xC9, 0x74, 0x4B, 0x44, 0x8B, 0x1D, 0, 0, 0, 0,
        ]);
        let specs = &[
            HookSpec {
                rva: 0x20,
                ..SPECS[0]
            },
            HookSpec {
                rva: 0x80,
                ..SPECS[1]
            },
            HookSpec {
                rva: 0x100,
                ..SPECS[2]
            },
            HookSpec {
                rva: 0x180,
                ..SPECS[4]
            },
        ];
        let fake_image = SliceImage { bytes: &image };
        let mut api = FakeApi::default();
        let report = verify_and_install(
            &mut api,
            &fake_image,
            0x1_4000_0000,
            specs,
            &[0x2000, 0x2010, 0x2020, 0x2030],
        );
        assert_eq!(report.patched.len(), 4, "{:?}", report);
        let entry_lengths: Vec<usize> = api.detours.iter().map(|(_, len)| *len).collect();
        assert_eq!(entry_lengths, vec![12, 12, 10, 16]);
        let log = api.logs.join("\n");
        assert!(log.contains("weapon-stat writer hook placed"), "{log}");
        assert!(log.contains("weapon spec lookup hook placed"), "{log}");
        assert!(log.contains("shot event hook placed"), "{log}");
        assert!(log.contains("GLB model swap hook placed"), "{log}");
        assert!(
            !report.feature_ready(FEATURE_SOUND_EVENTS) || report.patched.contains(&"ShotEvent")
        );
    }
}
