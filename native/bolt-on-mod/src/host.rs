// SPDX-License-Identifier: GPL-3.0-or-later
//! Host interface used by the runtime. The real host talks to the game through
//! checked hooks and Win32; tests use a fake host.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use crate::glb::GunModel;
use crate::model_key::NamedModel;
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

/// Hook feature bits passed to `Host::ensure_hooks`. A host installs only the
/// hooks for the features the running mod actually needs.
pub const HOOK_ATTACHMENTS: u32 = 1;
pub const HOOK_SOUND_EVENTS: u32 = 2;
pub const HOOK_MODEL: u32 = 4;
pub const HOOK_CAMERA: u32 = 8;

/// One `LookupModelByKey` result for the model box dump: the model table index,
/// the `CBaseModelInfo*` pointer as a handle, and the box when readable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelBoxLookup {
    pub model_index: u32,
    pub handle: u64,
    pub bounds: Option<GunBounds>,
}

/// One model update: code shapes fitted to the gun's own box and nodes. The
/// optional GLB is only a user override; default installs ship no gun models.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelSwap {
    pub override_glb: Option<PathBuf>,
    pub bounds: GunBounds,
    pub placements: Vec<PartPlacement>,
}

/// A gun or part pose in world space. `right`, `forward` and `up` are the
/// slot bone's world rotation basis; `position` is the bone or part origin.
/// `scale` scales the part model along its own axes and is `1` for a gun bone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunPose {
    pub right: [f32; 3],
    pub forward: [f32; 3],
    pub up: [f32; 3],
    pub position: [f32; 3],
    pub scale: [f32; 3],
}

/// Why one attachment-object call could not run. `Missing(call)` logs one
/// plain `attach: missing <call>` line and leaves the game running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachError {
    Missing(&'static str),
    Code(i32),
    /// The runtime-derived `EntityRef16ToEntity` path failed a safety check.
    /// The runtime logs `handle: path off` once and stops spawning parts.
    HandleOff,
}

pub trait Host {
    fn log(&mut self, level: LogLevel, message: &str);
    /// Show a short on-screen line, such as the F9 quick-test pick. Fake hosts
    /// keep the default no-op; the real host draws a transient toast.
    fn show_toast(&mut self, _text: &str) {}
    fn has_weapon_hook(&self) -> bool;
    fn has_sound_hook(&self) -> bool;
    fn has_model_hook(&self) -> bool;
    fn has_event_hook(&self) -> bool;
    /// Whether the camera FOV hook is placed. The default is false so fake
    /// hosts do not claim a game hook they do not have.
    fn has_camera_hook(&self) -> bool {
        false
    }
    /// Set the live optic zoom used by the camera FOV hook. 1.0 restores the
    /// stock view. Fake hosts keep the default no-op.
    fn optic_zoom(&mut self, _factor: f32) {}
    /// Install any missing hooks for these feature bits. The real host does
    /// this once per feature; fake hosts keep the default no-op.
    fn ensure_hooks(&mut self, _features: u32) {}
    /// `Ok(None)` means no weapon is equipped yet.
    fn weapon_read(&mut self) -> Result<Option<WeaponState>, i32>;
    /// Whether a gun is currently held, for gating sound shots and reloads.
    /// Kept cheap: called only on shot/reload events, not every frame. A host
    /// that cannot tell (no weapon hook) keeps the default `true`.
    fn weapon_present(&mut self) -> bool {
        true
    }
    fn weapon_write(&mut self, state: &WeaponState) -> Result<(), i32>;
    fn weapon_restore(&mut self, weapon_id: u32) -> Result<(), i32>;
    fn sound_play(&mut self, path: &Path, channel: SoundChannel, volume: f32) -> Result<(), i32>;
    /// Stop any WAV the mod started. Called when the mod, sounds, attachments
    /// or the held gun's allow state turns off, and on shutdown.
    fn sound_stop(&mut self) {}
    /// Read a clip into the audio cache ahead of a shot or reload tick.
    fn sound_preload(&mut self, _path: &Path) -> Result<(), i32> {
        Ok(())
    }
    /// Drain pending clip-cache eviction log lines.
    fn sound_cache_log(&mut self) -> Vec<String> {
        Vec::new()
    }
    /// The gun's own box and `attach:<slot>` nodes, when the game can supply
    /// them. A fake host supplies them in tests; the real host returns `None`
    /// until a verified geometry source exists.
    fn gun_model(&mut self, _weapon_id: u32) -> Option<GunModel> {
        None
    }
    fn model_swap(&mut self, weapon_id: u32, model: &ModelSwap) -> Result<(), i32>;
    fn poll_events(&mut self) -> u32;
    fn key_down(&mut self, vk: u32) -> bool;
    /// Drop pending game events and treat held keys as already seen when the
    /// master switch changes, so a stale shot or reload cannot fire on F8 on.
    fn reset_input_state(&mut self) {}
    /// Optional gun family from the game, for fit checks.
    fn weapon_family(&mut self) -> Option<String> {
        None
    }
    /// Gun display names the game exposes for matching the config's `[guns]`
    /// list. `None` means the game has no verified name source; the runtime
    /// then logs every config gun as unmatched and keeps running.
    fn gun_names(&mut self) -> Option<Vec<String>> {
        None
    }
    /// Pose of the gun's `attach:<slot>` bone in world space.
    fn gun_pose(&mut self, _slot: &str) -> Result<GunPose, AttachError> {
        Err(AttachError::Missing("GetCurWpnEnt"))
    }
    /// Pose of the held gun entity itself (no bone lookup), used to aim the
    /// visible laser beam along the barrel. Fake hosts fall back to their
    /// slot pose; the real host reads the verified weapon entity matrix.
    fn gun_aim_pose(&mut self) -> Result<GunPose, AttachError> {
        self.gun_pose("laser")
    }
    /// Cast a world ray for the laser dot. Returns the first hit world point,
    /// or `None` when nothing is hit. Fake hosts return `None` so the beam
    /// keeps its fixed fallback length.
    fn laser_raycast(
        &mut self,
        _start: [f32; 3],
        _end: [f32; 3],
    ) -> Result<Option<[f32; 3]>, AttachError> {
        Ok(None)
    }
    /// Display name of the currently held gun when the game exposes one.
    /// The default is `None`; the runtime then tries the model key and the
    /// exact weapon hash instead.
    fn gun_name(&mut self, _weapon_id: u32) -> Option<String> {
        None
    }
    /// The gun's own model key from the current weapon entity (`GetCurWpnEnt`)
    /// when available, also used for a code-shape fallback when a part has no
    /// game model.
    fn gun_model_key(&mut self, _weapon_id: u32) -> Option<u64> {
        None
    }
    /// Every model key the game exposes with a name. The runtime keeps the
    /// ones whose names look like attachments and logs the count and names.
    fn named_models(&mut self) -> Vec<NamedModel> {
        crate::model_key::game_model_catalog()
    }
    /// The game model's own bounding box, used to scale a game-model part to
    /// the gun box. `None` keeps the model at unit scale.
    fn part_model_bounds(&mut self, _model_key: u64) -> Option<GunBounds> {
        None
    }
    /// One checked `LookupModelByKey` lookup for the model box dump. Returns
    /// the model index, handle and real box; `None` means not found or the
    /// call is unavailable. The default keeps fake hosts without a lookup
    /// working, and the dump marks that name not found.
    fn lookup_model_box(&mut self, _model_key: u64) -> Option<ModelBoxLookup> {
        None
    }
    /// One-time handle layout line queued by the host after it disassembles
    /// `EntityToRef16`. The runtime logs it once before the first matrix line.
    fn take_handle_message(&mut self) -> Option<String> {
        None
    }
    /// Log the equipped gun model key at startup. Read only; the runtime logs
    /// the named attachment models it gets from `named_models`.
    fn log_startup_model_keys(&mut self) {}
    /// Create one CObject for a fitted part and return its engine pointer.
    fn attach_spawn(
        &mut self,
        _slot: &str,
        _model_key: u64,
        _pose: &GunPose,
    ) -> Result<usize, AttachError> {
        Err(AttachError::Missing("CObjCreateSync"))
    }
    /// Optional recipe tint. No verified game tint call exists yet, so the
    /// default keeps the tint in recipe data, editor preview and logs.
    fn attach_tint(&mut self, _object: usize, _tint: [f32; 4]) {}
    /// Move one spawned part to the current gun bone pose.
    fn attach_update(&mut self, _object: usize, _pose: &GunPose) -> Result<(), AttachError> {
        Err(AttachError::Missing("SetEntityMatrixFast"))
    }
    /// Free one spawned part with `QueueDestroyObject`.
    fn attach_free(&mut self, _object: usize) -> Result<(), AttachError> {
        Err(AttachError::Missing("QueueDestroyObject"))
    }
    /// Read a spawned part object's current world pose, used by the
    /// self-check to prove the object exists in the world and its final
    /// position. `None` means the game has no readable matrix for it.
    fn attach_pose(&mut self, _object: usize) -> Option<GunPose> {
        None
    }
    /// Monotonic milliseconds for the self-check step delay and time cap.
    /// Tests replace this with a virtual clock.
    fn now_ms(&mut self) -> u64 {
        monotonic_ms()
    }
    /// Build text for the self-check log header. The real host reads the
    /// running game executable's file version; a fake host returns its label.
    fn game_build(&mut self) -> String {
        "unknown".to_string()
    }
}

pub fn monotonic_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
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
