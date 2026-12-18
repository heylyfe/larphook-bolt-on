// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows end-to-end smoke support for the real DLL build.
//!
//! A small stub host loads `BoltOn.dll` with `LoadLibraryW` and drives this
//! module through exported C functions. The runtime uses the shared
//! `fake_host::FakeHost` from the robustness tests, so the same engine
//! behaviour (spawn, update, pose, free, boxes, self-check clock) applies.
//! No game process starting and no game file is touched.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::fake_host::{seed_bounds, FakeHost};
use crate::host::{Host, LogLevel, ModelBoxLookup, SoundChannel, EVENT_SHOT};
use crate::runtime::Runtime;
use crate::shape::GunBounds;
use crate::weapon::WeaponState;
use crate::{selfcheck, settings};

/// Magic and version of the C fake engine table passed by the stub host.
pub const SMOKE_ENGINE_MAGIC: u32 = 0x424F_4C54;
pub const SMOKE_ENGINE_VERSION: u32 = 1;

pub const ENGINE_FLAG_WEAPON: u32 = 1;
pub const ENGINE_FLAG_SOUND: u32 = 2;
pub const ENGINE_FLAG_MODEL: u32 = 4;
pub const ENGINE_FLAG_EVENTS: u32 = 8;

/// C-compatible fake engine description shared with the stub host.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SmokeEngineTable {
    pub magic: u32,
    pub version: u32,
    pub weapon_id: u32,
    pub rounds: u32,
    pub lookup_model_index: u32,
    pub flags: u32,
    pub gun_model_key: u64,
    pub lookup_handle: u64,
}

struct SmokeState {
    root: PathBuf,
    initial_config: String,
    runtime: Runtime,
    host: FakeHost,
}

fn tick_step(state: &mut SmokeState) {
    state.host.time_ms = state.host.time_ms.wrapping_add(16);
    state.runtime.tick(&mut state.host);
}

fn find_log_line<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.lines().find(|line| line.starts_with(prefix))
}

impl SmokeState {
    fn new(root: PathBuf, log_path: PathBuf, table: SmokeEngineTable) -> Result<Self, String> {
        if table.magic != SMOKE_ENGINE_MAGIC || table.version != SMOKE_ENGINE_VERSION {
            return Err(format!(
                "fake engine table magic/version mismatch (magic 0x{:08X}, version {})",
                table.magic, table.version
            ));
        }
        if table.weapon_id == 0 || table.rounds == 0 {
            return Err("fake engine table has zero weapon id or rounds".to_string());
        }
        let config_path = root.join("config.toml");
        let initial_config = fs::read_to_string(&config_path)
            .map_err(|error| format!("cannot read {}: {error}", config_path.display()))?;
        if let Some(parent) = log_path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                format!("cannot create log folder {}: {error}", parent.display())
            })?;
        }
        let _ = fs::remove_file(&log_path);
        let _ = fs::remove_file(log_path.with_extension("log.old"));

        settings::reset();
        let mut host = FakeHost::normal(WeaponState::stock(table.weapon_id, table.rounds));
        host.log_path = Some(log_path.clone());
        host.has_weapon = table.flags & ENGINE_FLAG_WEAPON != 0;
        host.has_sound = table.flags & ENGINE_FLAG_SOUND != 0;
        host.has_model = table.flags & ENGINE_FLAG_MODEL != 0;
        host.has_events = table.flags & ENGINE_FLAG_EVENTS != 0;
        host.gun_key = Some(table.gun_model_key);
        host.gun_name = Some("Duke 556".to_string());
        host.family = Some("rifle".to_string());
        seed_bounds(&mut host);
        if table.lookup_handle != 0 {
            host.lookup_box = Some(ModelBoxLookup {
                model_index: table.lookup_model_index,
                handle: table.lookup_handle,
                bounds: Some(GunBounds {
                    min: [-0.15, -0.062, -0.023],
                    max: [0.462, 0.045, 0.023],
                }),
            });
        }
        host.log(
            LogLevel::Info,
            &format!(
                "Bolt-On plugin {} starting as a BBC-mods plugin (base=0x0, tls_index=0; fake engine table)",
                env!("CARGO_PKG_VERSION")
            ),
        );
        let keys_path = {
            let candidate = root.join("bolt-on-keys.ini");
            candidate.is_file().then_some(candidate)
        };
        let runtime = Runtime::new(Some(root.clone()), keys_path, &mut host);
        Ok(Self {
            root,
            initial_config,
            runtime,
            host,
        })
    }

    fn write_config(&mut self, text: &str) -> Result<(), String> {
        let path = self.root.join("config.toml");
        fs::write(&path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
    }

    fn select_part(&mut self, index: u32) -> Result<(), String> {
        let parts = selfcheck::parts();
        let part = parts
            .get(index as usize)
            .ok_or_else(|| format!("part index {index} is out of range (count {})", parts.len()))?;
        let config = format!(
            "family = \"rifle\"\nrounds = 30\n[items]\n{} = \"{}\"\n",
            part.slot, part.id
        );
        self.write_config(&config)?;
        self.runtime.smoke_reload_loadout(&mut self.host);
        let loaded =
            self.runtime.loadout.as_ref().ok_or_else(|| {
                format!("part {} {} had no loadout after reload", part.slot, part.id)
            })?;
        if loaded.config.items.get(part.slot).map(String::as_str) != Some(part.id) {
            return Err(format!(
                "part {} {} did not load into config.toml",
                part.slot, part.id
            ));
        }
        Ok(())
    }

    fn clear_parts(&mut self) -> Result<(), String> {
        self.write_config("family = \"rifle\"\nrounds = 30\n[items]\n")?;
        self.runtime.smoke_reload_loadout(&mut self.host);
        let loaded = self
            .runtime
            .loadout
            .as_ref()
            .ok_or_else(|| "no loadout after clearing parts".to_string())?;
        if !loaded.config.items.is_empty() {
            return Err("cleared config.toml still has items".to_string());
        }
        Ok(())
    }

    fn restore_config(&mut self) -> Result<(), String> {
        let config = self.initial_config.clone();
        self.write_config(&config)?;
        self.runtime.smoke_reload_loadout(&mut self.host);
        Ok(())
    }

    /// One shot event must call sound_play once with the gun's single clip,
    /// and an event bit that stays set over several ticks must not burst.
    fn check_sound(&mut self) -> Result<(), String> {
        self.write_config(
            "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
        )?;
        self.runtime.smoke_reload_loadout(&mut self.host);
        self.host.events.clear();
        tick_step(self);
        self.host.sounds.clear();

        self.host.events.push_back(EVENT_SHOT);
        tick_step(self);
        if self.host.sounds.len() != 1 {
            return Err(format!(
                "one shot event made {} sound_play call(s), expected 1: {:?}",
                self.host.sounds.len(),
                self.host.sounds
            ));
        }
        let expected = "assets/attachment_sounds/Duke 556_suppressor.wav";
        let (path, channel, _) = &self.host.sounds[0];
        if *channel != SoundChannel::Shot || !path.ends_with(expected) {
            return Err(format!(
                "one shot event played the wrong clip or channel: {:?}",
                self.host.sounds[0]
            ));
        }
        let first_path = path.clone();

        // Repeated event bits across ticks are one shot, not a burst of clips.
        for _ in 0..4 {
            self.host.events.push_back(EVENT_SHOT);
            tick_step(self);
        }
        if self.host.sounds.len() != 1 {
            return Err(format!(
                "a held shot event made {} sound_play call(s), expected 1: {:?}",
                self.host.sounds.len(),
                self.host.sounds
            ));
        }

        // After a clear tick, the next event plays the same one clip again.
        self.host.events.push_back(0);
        tick_step(self);
        self.host.events.push_back(EVENT_SHOT);
        tick_step(self);
        if self.host.sounds.len() != 2 || self.host.sounds[1].0 != first_path {
            return Err(format!(
                "second shot did not play the same single clip: {:?}",
                self.host.sounds
            ));
        }

        // A gun with no fitted sound part calls sound_play zero times.
        self.clear_parts()?;
        self.host.events.clear();
        self.host.events.push_back(0);
        tick_step(self);
        self.host.sounds.clear();
        self.host.events.push_back(EVENT_SHOT);
        tick_step(self);
        if !self.host.sounds.is_empty() {
            return Err(format!(
                "a stock gun with no fitted parts played mod sound(s): {:?}",
                self.host.sounds
            ));
        }
        self.host.events.clear();
        self.host.sounds.clear();
        self.restore_config()?;
        tick_step(self);
        self.host.sounds.clear();
        self.host.log(
            LogLevel::Info,
            "smoke: one shot event = one sound_play with one clip; held event not replayed; stock gun no sound",
        );
        Ok(())
    }

    fn note_selfcheck(&mut self) -> Result<(), String> {
        let path = selfcheck::log_path(Some(&self.root));
        let text = fs::read_to_string(&path)
            .map_err(|error| format!("cannot read self-check log {}: {error}", path.display()))?;
        let summary = find_log_line(&text, "summary:")
            .ok_or_else(|| "self-check log has no summary line".to_string())?;
        let leftover = find_log_line(&text, "test objects left:")
            .ok_or_else(|| "self-check log has no test objects line".to_string())?;
        self.host
            .log(LogLevel::Info, &format!("self-check summary: {summary}"));
        self.host
            .log(LogLevel::Info, &format!("self-check result: {leftover}"));
        Ok(())
    }

    fn shutdown_bits(&mut self) -> u32 {
        let mut bits = 0u32;
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.runtime.shutdown(&mut self.host);
        }))
        .is_err()
        {
            bits |= 1;
        }
        if !self.host.live_objects.is_empty() {
            bits |= 2;
        }
        if !self.host.bad_events.is_empty() {
            bits |= 4;
        }
        if self.host.freed_counts.values().any(|count| *count != 1) {
            bits |= 8;
        }
        if self
            .host
            .logs
            .iter()
            .any(|(level, _)| *level == LogLevel::Error)
        {
            bits |= 16;
        }
        if self.host.dropped_logs > 0 {
            bits |= 32;
        }
        if self.runtime.smoke_busy() != 0 {
            bits |= 64;
        }
        bits
    }
}

static SMOKE: Mutex<Option<SmokeState>> = Mutex::new(None);
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

fn clear_error() {
    *LAST_ERROR.lock().unwrap_or_else(|error| error.into_inner()) = None;
}

fn set_error(message: impl Into<String>) {
    *LAST_ERROR.lock().unwrap_or_else(|error| error.into_inner()) = Some(message.into());
}

fn with_state<T>(fallback: T, run: impl FnOnce(&mut SmokeState) -> Result<T, String>) -> T {
    clear_error();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut guard = SMOKE.lock().unwrap_or_else(|error| error.into_inner());
        let state = guard
            .as_mut()
            .ok_or_else(|| "smoke session is not initialized".to_string())?;
        run(state)
    }));
    match result {
        Ok(Ok(value)) => value,
        Ok(Err(message)) => {
            set_error(message);
            fallback
        }
        Err(_) => {
            set_error("smoke export panicked");
            fallback
        }
    }
}

/// Last smoke error message for the stub host's failure summary.
#[allow(clippy::not_unsafe_ptr_arg_deref)] // C ABI export: caller provides a valid buffer; null is checked.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_last_error(out: *mut u8, cap: usize) -> usize {
    let message = LAST_ERROR
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
        .unwrap_or_default();
    let bytes = message.as_bytes();
    if out.is_null() || cap == 0 {
        return bytes.len();
    }
    let copy = bytes.len().min(cap.saturating_sub(1));
    // SAFETY: the caller provided a writable buffer of `cap` bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, copy);
        *out.add(copy) = 0;
    }
    copy
}

/// Start one smoke session with a fake engine table. Returns 0 on success.
#[allow(clippy::not_unsafe_ptr_arg_deref)] // C ABI export: caller provides valid wide-string and table pointers; null is checked.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_init(
    root: *const u16,
    log_path: *const u16,
    table: *const SmokeEngineTable,
) -> i32 {
    clear_error();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if root.is_null() || log_path.is_null() || table.is_null() {
            return Err("smoke init received a null pointer".to_string());
        }
        let root = decode_wide(root)?;
        let log_path = decode_wide(log_path)?;
        // SAFETY: the stub host keeps the table alive for this call.
        let table_value = unsafe { *table };
        let mut guard = SMOKE.lock().unwrap_or_else(|error| error.into_inner());
        if guard.is_some() {
            return Err("smoke session is already initialized".to_string());
        }
        let state = SmokeState::new(PathBuf::from(root), PathBuf::from(log_path), table_value)?;
        *guard = Some(state);
        Ok(())
    }));
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(message)) => {
            set_error(message);
            1
        }
        Err(_) => {
            set_error("smoke init panicked");
            1
        }
    }
}

/// Drive this many runtime ticks. Each tick advances the fake clock by 16 ms.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_tick(ticks: u32) -> i32 {
    with_state(1, |state| {
        for _ in 0..ticks {
            tick_step(state);
        }
        Ok(0)
    })
}

/// Set a fake key state (virtual-key code).
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_set_key(vk: u32, down: u32) -> i32 {
    with_state(1, |state| {
        state.host.set_key(vk, down != 0);
        Ok(0)
    })
}

/// Close the editor panel if the runtime opened a real Windows panel.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_editor_close() -> i32 {
    with_state(1, |_| {
        if std::panic::catch_unwind(crate::editor_win::close).is_err() {
            return Err("editor close panicked".to_string());
        }
        Ok(0)
    })
}

/// Build and install an editor fallback session for stage/remove controls.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_editor_fallback_begin() -> i32 {
    with_state(1, |state| {
        let session = state
            .runtime
            .build_editor_session(&mut state.host)
            .map_err(|why| format!("editor session failed: {why}"))?;
        state.runtime.editor_fallback = Some(session);
        Ok(0)
    })
}

/// Queue one Mod Settings editor fallback control:
/// 0 next slot, 1 next part, 2 stage, 3 remove.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_editor_action(action: u32) -> i32 {
    with_state(1, |_| {
        match action {
            0 => settings::request_editor_next_slot(),
            1 => settings::request_editor_next_part(),
            2 => settings::request_editor_stage_part(),
            3 => settings::request_editor_remove_part(),
            other => return Err(format!("unknown editor action {other}")),
        }
        Ok(0)
    })
}

/// Number of non-stock parts in the smoke walk list (expected: 58).
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_part_count() -> u32 {
    selfcheck::parts().len() as u32
}

/// Write config.toml for one part and reload the runtime loadout.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_select_part(index: u32) -> i32 {
    with_state(1, |state| {
        state.select_part(index)?;
        Ok(0)
    })
}

/// Write an empty config.toml and reload the runtime loadout.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_clear_parts() -> i32 {
    with_state(1, |state| {
        state.clear_parts()?;
        Ok(0)
    })
}

/// Restore the original config.toml from the temp package and reload.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_restore_config() -> i32 {
    with_state(1, |state| {
        state.restore_config()?;
        Ok(0)
    })
}

/// Check one shot event plays one sound_play with the gun's single clip, a
/// held event bit does not burst, and a stock gun plays no mod clip.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_sound_check() -> i32 {
    with_state(1, |state| {
        state.check_sound()?;
        Ok(0)
    })
}

/// Number of host objects still alive in the fake engine.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_live_objects() -> u32 {
    with_state(u32::MAX, |state| Ok(state.host.live_objects.len() as u32))
}

/// Busy bits: 1 self-check running, 2 model box dump running.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_busy() -> u32 {
    with_state(u32::MAX, |state| Ok(state.runtime.smoke_busy()))
}

/// Copy the self-check summary lines into bolt-on.log for the smoke check.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_note_selfcheck() -> i32 {
    with_state(1, |state| {
        state.note_selfcheck()?;
        Ok(0)
    })
}

/// Shut the runtime down, drop the session, and return a failure bit mask:
/// 1 shutdown panic, 2 live objects, 4 bad host calls, 8 bad free count,
/// 16 error log lines, 32 dropped log lines, 64 still busy.
#[unsafe(no_mangle)]
pub extern "C" fn bolt_on_smoke_shutdown() -> u32 {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut guard = SMOKE.lock().unwrap_or_else(|error| error.into_inner());
        let mut state = guard
            .take()
            .ok_or_else(|| "smoke session is not initialized".to_string())?;
        let bits = state.shutdown_bits();
        drop(state);
        Ok::<u32, String>(bits)
    }));
    match result {
        Ok(Ok(bits)) => bits,
        Ok(Err(message)) => {
            set_error(message);
            u32::MAX
        }
        Err(_) => {
            set_error("smoke shutdown panicked");
            u32::MAX
        }
    }
}

#[cfg(windows)]
fn decode_wide(ptr: *const u16) -> Result<String, String> {
    use std::os::windows::ffi::OsStringExt;
    if ptr.is_null() {
        return Err("null wide string".to_string());
    }
    let mut len = 0usize;
    // SAFETY: the caller passed a NUL-terminated wide string.
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
        if len > 32_768 {
            return Err("wide string is too long".to_string());
        }
    }
    // SAFETY: the range above is inside the caller's NUL-terminated string.
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    Ok(std::ffi::OsString::from_wide(slice)
        .to_string_lossy()
        .into_owned())
}

#[cfg(not(windows))]
fn decode_wide(ptr: *const u16) -> Result<String, String> {
    if ptr.is_null() {
        return Err("null wide string".to_string());
    }
    let mut len = 0usize;
    // SAFETY: the caller passed a NUL-terminated wide string.
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
        if len > 32_768 {
            return Err("wide string is too long".to_string());
        }
    }
    // SAFETY: the range above is inside the caller's NUL-terminated string.
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    Ok(String::from_utf16_lossy(slice))
}
