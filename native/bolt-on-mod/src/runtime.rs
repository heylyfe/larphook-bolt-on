// SPDX-License-Identifier: GPL-3.0-or-later
//! The mod runtime: applies the loadout through the game hooks, plays shot
//! and reload sounds, swaps the model and handles keybind actions. Every
//! missing hook or failed call is logged and skipped; the game keeps running.
//! The Mod Settings switches control this runtime live.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::attach;
use crate::boxdump;
use crate::catalogue::SLOTS;
use crate::config::{
    build_write_state, filter_for_family, filter_for_gun, items_text, load_keybinds_from_settings,
    match_gun_names, plan_for_items_with_effects, plan_with_effects, quick_cycle_step_for_gun,
    save_items_to_config, KeyBinds, LoadedLoadout, ACTION_COUNT, ACTION_DUMP_BOXES,
    ACTION_OPEN_EDITOR, ACTION_QUICK_CYCLE, ACTION_RELOAD, ACTION_SELFCHECK,
    ACTION_STATS_READOUT, ACTION_TOGGLE,
};
use crate::editor::{
    pretty_item_name, pretty_slot, EditorGun, EditorReload, EditorSession, PreviewSource,
};
use crate::editor_win;
use crate::glb::{self, GunModel};
use crate::host::{
    AttachError, GunPose, Host, LogLevel, ModelSwap, SoundChannel, EVENT_RELOAD, EVENT_SHOT,
    EVENT_WEAPON_CHANGED, HOOK_ATTACHMENTS, HOOK_CAMERA, HOOK_MODEL, HOOK_SOUND_EVENTS, NO_WEAPON,
    UNSUPPORTED,
};
use crate::model_key::{self, NamedModel};
use crate::selfcheck::{self, PartSpec, SelfCheckLog};
use crate::sets;
use crate::settings;
use crate::shape;
use crate::sound::{
    gun_id_for_weapon_hash, gun_name_for_id, match_gun_identity, reload_spec_for_items,
    shot_spec_for_items, SoundBank, GUN_CLIP_NAMES,
};
use crate::stats;
use crate::toast_win;
use crate::user_settings::{self, IniSettings};
use crate::weapon::{
    WeaponState, STAT_NAMES, WEAPON_EQUIPPED, WEAPON_STATS_VALID,
};

/// Fixed key for the master switch: F8. F1/F2/F3/F5/F7/F9/F10 are the keybind actions.
const KEY_MOD_TOGGLE: u32 = 0x77;

/// Visible laser beam and dot. The beam is a scaled, thin game-model entity
/// running from the rail laser unit along the gun aim axis; the dot is a
/// small game-model entity at the `WorldProbe` hit point, or at a fixed
/// distance when the probe is unavailable or hits nothing. The game has no
/// verified emissive/tint hook, so both use ordinary part models.
const LASER_BEAM_MODEL: &str = "w_at_sr_suppressor_01";
const LASER_DOT_MODEL: &str = "w_at_pi_muzzle_03";
const LASER_BEAM_FALLBACK_DIMS: [f32; 3] = [0.205, 0.042, 0.042];
const LASER_DOT_FALLBACK_DIMS: [f32; 3] = [0.040, 0.028, 0.028];
const LASER_BEAM_THICKNESS: f32 = 0.012;
const LASER_DOT_DIAMETER: f32 = 0.05;
const LASER_FIXED_RANGE: f32 = 25.0;
const LASER_MAX_RANGE: f32 = 60.0;
const LASER_MIN_LENGTH: f32 = 0.20;
const LASER_ANCHOR_FORWARD: f32 = 0.04;
const LASER_RAY_INTERVAL_MS: u64 = 50;
const LASER_RETRY_MS: u64 = 500;
/// Flashlight beam and dot reuse the laser entities and follow code with a
/// wider, shorter beam. There is no verified dynamic light call.
const FLASHLIGHT_BEAM_THICKNESS: f32 = 0.055;
const FLASHLIGHT_DOT_DIAMETER: f32 = 0.18;
const FLASHLIGHT_FIXED_RANGE: f32 = 14.0;
const FLASHLIGHT_MAX_RANGE: f32 = 35.0;
const FLASHLIGHT_MIN_LENGTH: f32 = 0.20;
/// How often the worker logs the tick timing summary, in milliseconds.
const TIMING_LOG_INTERVAL_MS: u128 = 60_000;

type AttachedPiece = (u64, Option<String>, [f32; 3], [f32; 4], [f32; 3], [f32; 4]);

#[derive(Clone, Debug)]
struct SpawnedModel {
    object: usize,
    local_origin: [f32; 3],
    rotation: [f32; 4],
    scale: [f32; 3],
}

/// One fitted-part sound selection, already resolved to one absolute path.
/// One shot or reload event plays this one clip; there is no per-event
/// variant list or cycling.
struct PreparedClip {
    path: PathBuf,
    case_id: &'static str,
    source: &'static str,
}

struct PreparedSounds {
    shot: Option<PreparedClip>,
    reload: Option<PreparedClip>,
}

struct BeamSpec {
    slot: &'static str,
    name: &'static str,
    beam_label: &'static str,
    dot_label: &'static str,
    beam_model: &'static str,
    dot_model: &'static str,
    beam_fallback: [f32; 3],
    dot_fallback: [f32; 3],
    beam_thickness: f32,
    dot_diameter: f32,
    fixed_range: f32,
    max_range: f32,
    min_length: f32,
    anchor_forward: f32,
    off_log: &'static str,
}

const LASER_BEAM_SPEC: BeamSpec = BeamSpec {
    slot: "laser",
    name: "laser",
    beam_label: "laser_beam",
    dot_label: "laser_dot",
    beam_model: LASER_BEAM_MODEL,
    dot_model: LASER_DOT_MODEL,
    beam_fallback: LASER_BEAM_FALLBACK_DIMS,
    dot_fallback: LASER_DOT_FALLBACK_DIMS,
    beam_thickness: LASER_BEAM_THICKNESS,
    dot_diameter: LASER_DOT_DIAMETER,
    fixed_range: LASER_FIXED_RANGE,
    max_range: LASER_MAX_RANGE,
    min_length: LASER_MIN_LENGTH,
    anchor_forward: LASER_ANCHOR_FORWARD,
    off_log: "laser: off (no laser part fitted)",
};

const FLASHLIGHT_BEAM_SPEC: BeamSpec = BeamSpec {
    slot: "flashlight",
    name: "flashlight",
    beam_label: "flashlight_beam",
    dot_label: "flashlight_dot",
    beam_model: LASER_BEAM_MODEL,
    dot_model: LASER_DOT_MODEL,
    beam_fallback: LASER_BEAM_FALLBACK_DIMS,
    dot_fallback: LASER_DOT_FALLBACK_DIMS,
    beam_thickness: FLASHLIGHT_BEAM_THICKNESS,
    dot_diameter: FLASHLIGHT_DOT_DIAMETER,
    fixed_range: FLASHLIGHT_FIXED_RANGE,
    max_range: FLASHLIGHT_MAX_RANGE,
    min_length: FLASHLIGHT_MIN_LENGTH,
    anchor_forward: LASER_ANCHOR_FORWARD,
    off_log: "flashlight: off (no flashlight part fitted)",
};

const BEAMS: [BeamSpec; 2] = [LASER_BEAM_SPEC, FLASHLIGHT_BEAM_SPEC];

struct LaserFx {
    spec_index: usize,
    beam: usize,
    dot: usize,
    beam_dims: [f32; 3],
    beam_center: [f32; 3],
    dot_dims: [f32; 3],
    dot_center: [f32; 3],
    last_beam_pose: Option<GunPose>,
    last_dot_pose: Option<GunPose>,
    last_ray_ms: Option<u64>,
    last_ray_start: [f32; 3],
    last_ray_dir: [f32; 3],
    hit: Option<[f32; 3]>,
    probe_off: bool,
    probe_warned: bool,
}

#[derive(Clone, Debug)]
struct SpawnedPart {
    item: String,
    objects: Vec<SpawnedModel>,
    placement: shape::PartPlacement,
    last_pose: Option<GunPose>,
}

#[derive(Clone)]
struct SelfCheckSaved {
    loadout: Option<LoadedLoadout>,
    active: bool,
    spawn_parts_on: bool,
    set_index: usize,
    resolved_gun_id: Option<String>,
    gun_identity_seen: Option<(u32, Option<String>, Option<u64>)>,
    applied_weapons: Vec<u32>,
    attach_disabled: bool,
}

#[derive(Clone)]
struct SelfCheckHeld {
    weapon_id: u32,
    name: String,
    family: String,
    model: GunModel,
}

#[derive(Clone, Debug)]
struct SelfCheckModelInfo {
    name: String,
    key: u64,
    local_offset: [f32; 3],
}

#[derive(Clone, Debug)]
struct SelfCheckModelPrepared {
    info: SelfCheckModelInfo,
    pose: GunPose,
}

struct SelfCheckPrepared {
    placement: shape::PartPlacement,
    model_key: u64,
    gun_pose: GunPose,
    part_pose: GunPose,
    models: Vec<SelfCheckModelPrepared>,
    details: Vec<String>,
}

struct SelfCheckFailure {
    reason: String,
    lines: Vec<String>,
    model: Option<String>,
    scale: Option<[f32; 3]>,
    models: Vec<SelfCheckModelInfo>,
}

#[derive(Clone)]
struct SelfCheckProbe {
    object: usize,
    part: PartSpec,
    placement: shape::PartPlacement,
    computed_pose: GunPose,
    initial_pose: GunPose,
    gun_pose: GunPose,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SelfCheckStage {
    NoAttachments,
    ProbeSpawn,
    ProbeMove,
    ProbeShotSound,
    Part(usize),
    Restore,
}

enum BoxDumpAction {
    Wait,
    Lookup,
    Finish,
}

struct BoxDumpRun {
    names: Vec<NamedModel>,
    next_index: usize,
    next_step_ms: u64,
    started_ms: u64,
    started_at: String,
    rows: Vec<boxdump::DumpRow>,
    stopped_reason: Option<String>,
}

struct SelfCheckRun {
    log: SelfCheckLog,
    saved: SelfCheckSaved,
    held: SelfCheckHeld,
    parts: Vec<PartSpec>,
    stage: SelfCheckStage,
    started_ms: u64,
    next_step_ms: u64,
    step: usize,
    total_parts: usize,
    parts_spawned: usize,
    total_models: usize,
    models_spawned: usize,
    errors: usize,
    failures: Vec<String>,
    tracked_objects: Vec<usize>,
    probe: Option<SelfCheckProbe>,
    stop_requested: bool,
    stop_reason: Option<String>,
    gun_key_at_start: Option<u64>,
}

/// Cap every persistent key set so host-supplied strings (family names,
/// model keys, item ids) cannot grow memory without limit.
const MAX_CACHED_KEYS: usize = 512;
/// Log dedupe cache limits. A noisy slot gets a small per-slot budget, so it
/// cannot fill the global cache or stop another slot from logging its error.
const MAX_LOG_KEYS: usize = 256;
const MAX_LOG_KEYS_PER_BUCKET: usize = 8;
const MAX_LOG_BUCKETS: usize = 32;
/// Objects whose free call failed are kept for a later retry, but never more
/// than this many if the game keeps failing free.
const MAX_ORPHAN_OBJECTS: usize = 1024;

#[derive(Default)]
struct BoundedKeys {
    keys: BTreeSet<String>,
}

impl BoundedKeys {
    fn from_keys(keys: BTreeSet<String>) -> Self {
        let mut bounded = Self::default();
        for key in keys {
            if !bounded.insert(key) {
                break;
            }
        }
        bounded
    }

    fn insert(&mut self, key: String) -> bool {
        if self.keys.contains(&key) {
            return false;
        }
        if self.keys.len() >= MAX_CACHED_KEYS {
            return false;
        }
        self.keys.insert(key);
        true
    }

    fn clear(&mut self) {
        self.keys.clear();
    }
}

#[derive(Default)]
struct LogLimiter {
    seen: BTreeSet<String>,
    buckets: BTreeMap<String, usize>,
}

impl LogLimiter {
    fn allow(&mut self, bucket: &str, detail: &str) -> bool {
        let key = format!("{bucket}\u{1f}{detail}");
        if self.seen.contains(&key) {
            return false;
        }
        if self.seen.len() >= MAX_LOG_KEYS {
            return false;
        }
        let existing_bucket = self.buckets.contains_key(bucket);
        if !existing_bucket && self.buckets.len() >= MAX_LOG_BUCKETS {
            return false;
        }
        let count = self.buckets.get(bucket).copied().unwrap_or(0);
        if count >= MAX_LOG_KEYS_PER_BUCKET {
            return false;
        }
        self.seen.insert(key);
        self.buckets.insert(bucket.to_string(), count + 1);
        true
    }
}

/// Resolved held gun used for fit checks in the editor and runtime. The same
/// config `[guns]` class and `[gun_slots]` list that the game auto-match
/// selects is kept here; a gun with no class falls back to its family.
#[derive(Clone, Debug, PartialEq, Eq)]
struct HeldGunInfo {
    name: String,
    gun_id: Option<String>,
    family: String,
    class: Option<String>,
    supported_slots: Option<Vec<String>>,
}

fn normalize_gun_lookup(name: &str) -> &str {
    name.trim().trim_end_matches('*').trim()
}

/// Broad family used for fit fallback and stats when a `[guns]` class is
/// known. Launcher and stun keep their class name as their family and rely on
/// the exact `[gun_slots]` list for fit.
fn family_for_gun_class(class: &str) -> Option<&'static str> {
    match class.trim().to_ascii_lowercase().as_str() {
        "pistol" | "revolver" => Some("pistol"),
        "smg" => Some("smg"),
        "assault-rifle" | "rifle" => Some("rifle"),
        "sniper" => Some("sniper"),
        "machine-gun" | "lmg" => Some("lmg"),
        "shotgun" => Some("shotgun"),
        "launcher" => Some("launcher"),
        "stun" => Some("stun"),
        _ => None,
    }
}

pub struct Runtime {
    pub root: Option<PathBuf>,
    pub keys_path: Option<PathBuf>,
    pub keys: KeyBinds,
    pub loadout: Option<LoadedLoadout>,
    pub sounds: Option<SoundBank>,
    game_models: Vec<NamedModel>,
    attachment_table: BTreeMap<String, String>,
    pub active: bool,
    pub mod_enabled: bool,
    pub gun_allowed: bool,
    mod_settings: IniSettings,
    f8_prev: bool,
    pub needs_apply: bool,
    pub baselines: BTreeMap<u32, WeaponState>,
    pub applied: BTreeSet<u32>,
    restore_failed: BTreeSet<u32>,
    restore_warned: BTreeSet<u32>,
    pub swapped: Option<(u32, ModelSwap)>,
    shot_event_active: bool,
    reload_event_active: bool,
    prepared_sounds: Option<PreparedSounds>,
    sound_dirty: bool,
    /// True after a successful mod sound_play until the next stop. Stop paths
    /// use this so a transition before any mod clip never calls sound_stop.
    sound_playing: bool,
    /// True while the held weapon is missing or unreadable; prevents stale
    /// prepared clips from playing until the gun returns.
    gun_lost: bool,
    /// Last real weapon id resolved while held, used to notice gun switches
    /// without treating a duplicate weapon-changed event as a switch.
    sound_weapon_id: Option<u32>,
    sounds_on: bool,
    sounds_loaded: bool,
    sound_unmatched: usize,
    hooks_requested: u32,
    timing_window_start: Instant,
    timing_ticks: u64,
    timing_total_us: u64,
    timing_worst_us: u64,
    sound_preload_warned: BoundedKeys,
    pub set_index: usize,
    family_warned: BoundedKeys,
    missing_nodes: BoundedKeys,
    model_unsupported: bool,
    model_warned: bool,
    sound_unsupported: bool,
    sound_warned: bool,
    write_warned: bool,
    read_warned: bool,
    stats_warned: bool,
    optic_warned: bool,
    parts: BTreeMap<String, SpawnedPart>,
    beams: Vec<LaserFx>,
    next_beam_ms: u64,
    attach_logged: LogLimiter,
    attach_missing: BTreeSet<&'static str>,
    attach_warned: LogLimiter,
    resolved_gun_id: Option<String>,
    /// Current held gun from the last weapon read; `None` when nothing is held.
    held_gun: Option<HeldGunInfo>,
    /// Last gun that was successfully resolved while held; the editor falls
    /// back to this when no gun is held right now.
    last_known_gun: Option<HeldGunInfo>,
    /// Last held-gun snapshot pushed to an open editor or fallback session.
    editor_gun_synced: Option<(Option<HeldGunInfo>, bool, bool)>,
    /// Whether the click-through BOLT-ON ON badge is currently shown.
    badge_visible: bool,
    gun_identity_seen: Option<(u32, Option<String>, Option<u64>)>,
    matrix_logged: bool,
    handle_pool_logged: bool,
    handle_off_logged: bool,
    part_no_model_logged: BoundedKeys,
    attachment_fallback_logged: BoundedKeys,
    model_size_warned: BoundedKeys,
    spawn_parts_on: bool,
    attach_disabled: bool,
    parts_dirty: bool,
    next_sync_ms: u64,
    live_objects: usize,
    objects_spawned: usize,
    objects_freed: usize,
    orphan_objects: Vec<usize>,
    key_prev: [bool; ACTION_COUNT],
    quick_cycle_slot: usize,
    quick_cycle_weapon: Option<u32>,
    selfcheck: Option<SelfCheckRun>,
    box_dump: Option<BoxDumpRun>,
    /// Session kept for the Mod Settings fallback controls when the window
    /// cannot be created or fails to open. The mod keeps running.
    pub editor_fallback: Option<EditorSession>,
}

fn is_stock_item(item: &str) -> bool {
    item.ends_with(".none") || item.ends_with(".standard") || item.ends_with(".irons")
}

fn laser_add(a: [f32; 3], b: [f32; 3], scale: f32) -> [f32; 3] {
    [
        a[0] + b[0] * scale,
        a[1] + b[1] * scale,
        a[2] + b[2] * scale,
    ]
}

fn laser_dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

fn laser_direction(gun: &GunPose) -> [f32; 3] {
    let len = (gun.right[0] * gun.right[0]
        + gun.right[1] * gun.right[1]
        + gun.right[2] * gun.right[2])
        .sqrt();
    if len.is_finite() && len > 1e-6 {
        [
            gun.right[0] / len,
            gun.right[1] / len,
            gun.right[2] / len,
        ]
    } else {
        [1.0, 0.0, 0.0]
    }
}

fn laser_start(gun: &GunPose, anchor: [f32; 3], forward: f32) -> [f32; 3] {
    let anchor = attach::place_local_on_bone(
        gun,
        anchor,
        [0.0, 0.0, 0.0, 1.0],
        [1.0, 1.0, 1.0],
    );
    laser_add(anchor.position, laser_direction(gun), forward)
}

fn laser_model_extents(
    host: &mut dyn Host,
    model_key: u64,
    fallback: [f32; 3],
) -> ([f32; 3], [f32; 3]) {
    let bounds = host.part_model_bounds(model_key).filter(|b| b.is_sane());
    let (min, max) = match bounds {
        Some(b) => (b.min, b.max),
        None => (
            [-fallback[0] * 0.5, -fallback[1] * 0.5, -fallback[2] * 0.5],
            [fallback[0] * 0.5, fallback[1] * 0.5, fallback[2] * 0.5],
        ),
    };
    let mut dims = [0.0f32; 3];
    let mut center = [0.0f32; 3];
    for axis in 0..3 {
        dims[axis] = (max[axis] - min[axis]).abs().max(0.001);
        center[axis] = (max[axis] + min[axis]) * 0.5;
    }
    (dims, center)
}

fn laser_fit_scale(dims: [f32; 3], target: [f32; 3]) -> [f32; 3] {
    let mut scale = [1.0f32; 3];
    for axis in 0..3 {
        let value = target[axis] / dims[axis].max(0.001);
        scale[axis] = if value.is_finite() {
            value.clamp(0.001, 100_000.0)
        } else {
            1.0
        };
    }
    scale
}

// Per-frame laser path: keep the fixed axis loop for stable hot-path timing.
#[allow(clippy::needless_range_loop)]
fn laser_pose(
    gun: &GunPose,
    center_world: [f32; 3],
    scale: [f32; 3],
    local_center: [f32; 3],
) -> GunPose {
    let mut position = center_world;
    for axis in 0..3 {
        position[axis] -=
            gun.right[axis] * local_center[0] * scale[0]
                + gun.forward[axis] * local_center[1] * scale[1]
                + gun.up[axis] * local_center[2] * scale[2];
    }
    GunPose {
        right: gun.right,
        forward: gun.forward,
        up: gun.up,
        position,
        scale,
    }
}

/// Move clip-cache eviction lines into the host log. In steady state the
/// cache log is empty, so this allocates nothing.
fn log_sound_cache_events(host: &mut dyn Host) {
    for message in host.sound_cache_log() {
        host.log(LogLevel::Info, &message);
    }
}

fn preload_clip_paths(
    host: &mut dyn Host,
    label: &str,
    paths: Vec<PathBuf>,
    warned: &mut BoundedKeys,
    preload_count: &mut usize,
) -> Vec<PathBuf> {
    let mut kept = Vec::new();
    for path in paths {
        match crate::sound::validate_wav(&path) {
            Ok(_) => match host.sound_preload(&path) {
                Ok(()) => {
                    *preload_count += 1;
                    kept.push(path);
                }
                Err(code) => {
                    let key = format!("{label}:{}", path.display());
                    if warned.insert(key) {
                        host.log(
                            LogLevel::Warn,
                            &format!(
                                "sound preload failed for {} (code {code}); game keeps running",
                                path.display()
                            ),
                        );
                    }
                }
            },
            Err(why) => {
                let key = format!("{label}:{}", path.display());
                if warned.insert(key) {
                    host.log(
                        LogLevel::Warn,
                        &format!(
                            "sound clip invalid for {}: {why}; game keeps running",
                            path.display()
                        ),
                    );
                }
            }
        }
    }
    kept
}

/// Log one real model key per part, or one clear missing-model line, and
/// return the part ids that need the code-shape fallback. This runs at startup
/// and after a table reload so the log always shows the current coverage.
fn log_attachment_coverage(
    host: &mut dyn Host,
    models: &[NamedModel],
    table: &BTreeMap<String, String>,
) -> BTreeSet<String> {
    let mut missing = BTreeSet::new();
    let mut named = 0usize;
    let mut total = 0usize;
    for item in crate::catalogue::ITEMS {
        if is_stock_item(item.id) {
            continue;
        }
        total += 1;
        match model_key::resolve_attachment_model_choice(item.slot, item.id, models, table) {
            Some(choice) => {
                named += 1;
                let tag = match choice.source {
                    model_key::ModelChoiceSource::Table => "table",
                    model_key::ModelChoiceSource::GeometryFallback => "closest game geometry",
                    model_key::ModelChoiceSource::NameMatch => "name match",
                };
                host.log(
                    LogLevel::Info,
                    &format!(
                        "part model: {} {} -> {} 0x{:016X} ({tag})",
                        item.slot, item.id, choice.model.name, choice.model.key
                    ),
                );
            }
            None => {
                let kind = shape::shape_for_item(item.id, item.slot).kind.name();
                missing.insert(item.id.to_string());
                host.log(
                    LogLevel::Warn,
                    &format!("part {}: no game model (code shape {kind})", item.id),
                );
            }
        }
    }
    host.log(
        LogLevel::Info,
        &format!(
            "attachment coverage: {named} of {total} parts have a game model; {} use code shape fallback",
            total - named
        ),
    );
    missing
}

fn log_gun_matches(host: &mut dyn Host, guns: &[crate::config::GunEntry]) -> usize {
    if guns.is_empty() {
        return 0;
    }
    let Some(game_names) = host.gun_names() else {
        host.log(
            LogLevel::Warn,
            &format!(
                "guns: game gun name list not available; {} configured gun(s) not checked, settings.ini allow list still applies",
                guns.len()
            ),
        );
        return 0;
    };
    let (matched, unmatched) = match_gun_names(guns, &game_names);
    let unmatched_count = unmatched.len();
    for name in unmatched {
        host.log(LogLevel::Warn, &format!("gun unmatched: {name}"));
    }
    host.log(
        LogLevel::Info,
        &format!("guns: {matched} of {} matched", guns.len()),
    );
    unmatched_count
}

/// Log only extras that are on. The badge is on by default; the optional
/// editor extras default to off.
fn log_enabled_extras(host: &mut dyn Host, extras: user_settings::Extras) {
    let mut names = Vec::new();
    if extras.badge {
        names.push("badge");
    }
    if extras.photo_mode {
        names.push("photo_mode");
    }
    if extras.loadout_card {
        names.push("loadout_card");
    }
    if names.is_empty() {
        return;
    }
    host.log(
        LogLevel::Info,
        &format!("settings.ini: extras enabled: {}", names.join(", ")),
    );
}

impl Runtime {
    pub fn new(root: Option<PathBuf>, keys_path: Option<PathBuf>, host: &mut dyn Host) -> Runtime {
        host.log(
            LogLevel::Info,
            &format!(
                "Bolt-On plugin {} (BBC-mods tab Bolt-On, GPL-3.0-or-later; credit BBC-mods)",
                env!("CARGO_PKG_VERSION")
            ),
        );

        let mod_settings = user_settings::load_settings(root.as_deref());
        for warning in &mod_settings.warnings {
            host.log(LogLevel::Warn, warning);
        }
        if !mod_settings.part_effects.is_empty() {
            host.log(
                LogLevel::Info,
                &format!(
                    "settings.ini: part effects tuned for {} field(s)",
                    mod_settings.part_effects.field_count()
                ),
            );
        }
        let mod_enabled = mod_settings.mod_enabled;
        user_settings::set_mod_enabled(mod_enabled);
        user_settings::set_gun_allowed(true);

        let settings_path = root
            .as_ref()
            .map(|root| root.join(user_settings::SETTINGS_FILE));
        let keys = load_keybinds_from_settings(settings_path.as_deref(), keys_path.as_deref());
        for warning in &keys.warnings {
            host.log(LogLevel::Warn, warning);
        }
        log_enabled_extras(host, mod_settings.extras);
        host.log(
            LogLevel::Info,
            &format!(
                "keys: {} (open_editor 0x{:02X}, toggle 0x{:02X}, reload 0x{:02X}, selfcheck 0x{:02X}, dump_boxes 0x{:02X}, quick_cycle 0x{:02X}, stats_readout 0x{:02X}, stand_in_model {})",
                if keys.from_file {
                    "keybind file"
                } else {
                    "defaults"
                },
                keys.keys[ACTION_OPEN_EDITOR],
                keys.keys[ACTION_TOGGLE],
                keys.keys[ACTION_RELOAD],
                keys.keys[ACTION_SELFCHECK],
                keys.keys[ACTION_DUMP_BOXES],
                keys.keys[ACTION_QUICK_CYCLE],
                keys.keys[ACTION_STATS_READOUT],
                keys.stand_in_model
                    .map(|key| format!("0x{key:016X}"))
                    .unwrap_or_else(|| "gun".to_string())
            ),
        );

        let set_index = settings::set_index();
        let loadout = match sets::load_set(set_index, root.as_deref()) {
            Ok(mut loaded) => {
                if let Ok(plan) = plan_with_effects(&loaded.config, &mod_settings.part_effects) {
                    loaded.plan = plan;
                }
                host.log(LogLevel::Info, &loadout_line(&loaded));
                Some(loaded)
            }
            Err(why) => {
                host.log(
                    LogLevel::Error,
                    &format!("loadout set `{}`: {why}", sets::SET_NAMES[set_index]),
                );
                match sets::stock_loadout() {
                    Ok(stock) => {
                        host.log(
                            LogLevel::Warn,
                            "config fallback: using the Stock set; game keeps running",
                        );
                        Some(stock)
                    }
                    Err(fallback) => {
                        host.log(
                            LogLevel::Error,
                            &format!("config fallback failed: {fallback}; no loadout applied"),
                        );
                        None
                    }
                }
            }
        };
        let mut gun_names_unmatched = 0usize;
        if let Some(loaded) = &loadout {
            gun_names_unmatched = log_gun_matches(host, &loaded.config.guns);
        }
        let total_guns = loadout
            .as_ref()
            .map(|loaded| loaded.config.guns.len())
            .unwrap_or(0);
        if mod_enabled {
            host.log(
                LogLevel::Info,
                &format!(
                    "settings.ini: mod enabled; only_listed={}; {} of {} guns allowed",
                    if mod_settings.only_listed { 1 } else { 0 },
                    mod_settings.allowed_gun_count(total_guns),
                    total_guns
                ),
            );
        } else {
            host.log(LogLevel::Info, "mod disabled by settings.ini");
        }
        let (resolved_gun_id, gun_id_unmatched) = match loadout.as_ref() {
            Some(loaded) => (
                loaded.config.gun.clone(),
                loaded
                    .config
                    .gun_ids
                    .values()
                    .filter(|id| gun_name_for_id(id).is_none())
                    .count(),
            ),
            None => (None, 0),
        };

        let sound_unmatched = gun_names_unmatched + gun_id_unmatched;
        if root.is_none() {
            host.log(
                LogLevel::Warn,
                "asset root not found; loadout, sounds and models are off",
            );
        }

        if mod_enabled {
            if !host.has_weapon_hook() {
                host.log(
                    LogLevel::Warn,
                    "weapon slot/stat hook not verified; attachments stay planned only, game keeps running",
                );
            }
            if !host.has_sound_hook() {
                host.log(
                    LogLevel::Warn,
                    "sound playback not available; shot and reload sounds off",
                );
            }
            if !host.has_model_hook() {
                host.log(
                    LogLevel::Warn,
                    "gun model swap hook not verified; model swap off, game keeps running",
                );
            }
            if !host.has_event_hook() {
                host.log(
                    LogLevel::Warn,
                    "event hook not available; shot and reload sounds will not trigger",
                );
            }
        }

        let (attachment_table, table_warnings) =
            model_key::load_attachment_model_table(root.as_deref());
        for warning in &table_warnings {
            host.log(LogLevel::Warn, warning);
        }
        let all_named = host.named_models();
        let game_models = all_named;
        let attachment_models = model_key::attachment_models(&game_models);
        host.log(
            LogLevel::Info,
            &format!(
                "attachment models: {} of {} named game models",
                attachment_models.len(),
                game_models.len()
            ),
        );
        for model in &attachment_models {
            host.log(
                LogLevel::Info,
                &format!("model key: {} 0x{:016X}", model.name, model.key),
            );
        }
        host.log_startup_model_keys();
        let missing_models = log_attachment_coverage(host, &game_models, &attachment_table);

        let active = settings::attachments();
        Runtime {
            parts: BTreeMap::new(),
            beams: Vec::new(),
            next_beam_ms: 0,
            attach_logged: LogLimiter::default(),
            attach_missing: BTreeSet::new(),
            attach_warned: LogLimiter::default(),
            matrix_logged: false,
            handle_pool_logged: false,
            handle_off_logged: false,
            part_no_model_logged: BoundedKeys::from_keys(missing_models),
            attachment_fallback_logged: BoundedKeys::default(),
            model_size_warned: BoundedKeys::default(),
            spawn_parts_on: settings::spawn_parts(),
            attach_disabled: false,
            parts_dirty: true,
            next_sync_ms: 0,
            live_objects: 0,
            objects_spawned: 0,
            objects_freed: 0,
            orphan_objects: Vec::new(),
            root,
            keys_path,
            keys,
            mod_settings,
            mod_enabled,
            gun_allowed: true,
            f8_prev: false,
            loadout,
            sounds: None,
            game_models,
            attachment_table,
            resolved_gun_id,
            held_gun: None,
            last_known_gun: None,
            editor_gun_synced: None,
            badge_visible: false,
            gun_identity_seen: None,
            active,
            needs_apply: active && mod_enabled,
            baselines: BTreeMap::new(),
            applied: BTreeSet::new(),
            restore_failed: BTreeSet::new(),
            restore_warned: BTreeSet::new(),
            swapped: None,
            shot_event_active: false,
            reload_event_active: false,
            prepared_sounds: None,
            sound_dirty: true,
            sound_playing: false,
            gun_lost: false,
            sound_weapon_id: None,
            sounds_on: settings::sounds(),
            sounds_loaded: false,
            sound_unmatched,
            hooks_requested: 0,
            timing_window_start: Instant::now(),
            timing_ticks: 0,
            timing_total_us: 0,
            timing_worst_us: 0,
            sound_preload_warned: BoundedKeys::default(),
            set_index,
            family_warned: BoundedKeys::default(),
            missing_nodes: BoundedKeys::default(),
            model_unsupported: false,
            model_warned: false,
            sound_unsupported: false,
            sound_warned: false,
            write_warned: false,
            read_warned: false,
            stats_warned: false,
            optic_warned: false,
            key_prev: [false; ACTION_COUNT],
            quick_cycle_slot: 0,
            quick_cycle_weapon: None,
            selfcheck: None,
            box_dump: None,
            editor_fallback: None,
        }
    }

    /// One runtime step. Call repeatedly from the worker thread.
    pub fn tick(&mut self, host: &mut dyn Host) {
        let started = Instant::now();
        self.tick_inner(host);
        self.record_tick_timing(host, started);
    }

    fn tick_inner(&mut self, host: &mut dyn Host) {
        let f8_down = host.key_down(KEY_MOD_TOGGLE);
        let toggled = f8_down && !self.f8_prev;
        if toggled {
            self.toggle_mod_enabled(host);
        }
        self.f8_prev = f8_down;
        if !self.mod_enabled {
            // Off path: only F8 (above), a pending restore retry and the
            // configured reload key are checked. No gun lookup, stat write,
            // sound work, event poll or editor work runs while the mod is off.
            if !toggled {
                self.retry_pending_restores(host);
                self.retry_orphans(host);
            }
            if settings::keybinds() {
                let vk = self.keys.keys[ACTION_RELOAD];
                if vk != 0 {
                    let down = host.key_down(vk);
                    let pressed = down && !self.key_prev[ACTION_RELOAD];
                    self.key_prev[ACTION_RELOAD] = down;
                    if pressed {
                        self.reload(host);
                    }
                } else {
                    self.key_prev[ACTION_RELOAD] = false;
                }
            } else {
                self.key_prev[ACTION_RELOAD] = false;
            }
            return;
        }
        if !toggled {
            self.retry_pending_restores(host);
            self.retry_orphans(host);
        }
        self.ensure_hooks(host);
        if settings::take_selfcheck_stop() {
            self.stop_selfcheck(host, "stop switch");
        }
        if settings::take_selfcheck_request() {
            if self.selfcheck.is_some() {
                if let Some(run) = self.selfcheck.as_mut() {
                    run.log
                        .line("start request ignored: self-check already running");
                }
            } else {
                self.start_selfcheck(host);
            }
        }
        if settings::take_box_dump_stop() {
            self.stop_box_dump(host, "stop switch");
        }
        if settings::take_box_dump_request() {
            if self.box_dump.is_some() {
                host.log(
                    LogLevel::Warn,
                    "model box dump: already running; start request ignored",
                );
            } else {
                self.start_box_dump(host);
            }
        }
        if settings::keybinds() {
            self.handle_keys(host);
        } else {
            self.key_prev = [false; ACTION_COUNT];
        }
        if self.box_dump.is_some() {
            self.tick_box_dump(host);
        }
        if self.selfcheck.is_some() {
            self.tick_selfcheck(host);
            let _ = catch_unwind(AssertUnwindSafe(toast_win::pump));
            self.sync_badge();
            return;
        }
        if settings::take_editor_request() {
            self.open_editor(host, "Mod Settings");
        }
        if let Some(session) = self.editor_fallback.as_mut() {
            session.mod_enabled = self.mod_enabled;
            session.gun_allowed = self.gun_allowed;
            session.only_listed = self.mod_settings.only_listed;
            session.apply_extras(self.mod_settings.extras);
            if session.part_effects != self.mod_settings.part_effects {
                session.part_effects = self.mod_settings.part_effects.clone();
            }
            if session.keys != self.keys.editor {
                session.keys = self.keys.editor.clone();
            }
            if session.settings_path.is_none() {
                session.settings_path = self
                    .root
                    .as_ref()
                    .map(|root| root.join(user_settings::SETTINGS_FILE));
            }
        }
        self.handle_editor_fallback(host);
        let attachments_on = settings::attachments();
        if attachments_on != self.active {
            self.active = attachments_on;
            self.sound_dirty = true;
            if !self.active {
                host.optic_zoom(1.0);
                let ids: Vec<u32> = self.applied.iter().copied().collect();
                let mut restored = 0usize;
                for weapon_id in &ids {
                    if self.restore_weapon(host, *weapon_id) {
                        restored += 1;
                    }
                }
                self.swapped = None;
                self.free_all_parts(host);
                self.parts_dirty = false;
                self.needs_apply = false;
                self.prepared_sounds = None;
                self.shot_event_active = false;
                self.reload_event_active = false;
                self.stop_mod_sound(host);
                host.log(
                    LogLevel::Info,
                    &format!("attachments: off; restored {restored} weapon(s)"),
                );
            } else {
                self.needs_apply = true;
                host.log(LogLevel::Info, "attachments: on");
            }
        }

        let spawn_parts_on = settings::spawn_parts();
        if spawn_parts_on != self.spawn_parts_on {
            self.spawn_parts_on = spawn_parts_on;
            if spawn_parts_on {
                self.attach_disabled = false;
                self.needs_apply = true;
                self.parts_dirty = true;
                host.log(LogLevel::Info, "attach: on");
            } else {
                self.swapped = None;
                self.free_all_parts(host);
                self.parts_dirty = false;
                host.log(LogLevel::Info, "attach: off");
            }
        }

        let sounds_on = settings::sounds();
        if sounds_on != self.sounds_on {
            self.sounds_on = sounds_on;
            self.sound_dirty = true;
            if !sounds_on {
                self.prepared_sounds = None;
                self.shot_event_active = false;
                self.reload_event_active = false;
                self.stop_mod_sound(host);
            }
        }

        let set_index = settings::set_index();
        if set_index != self.set_index {
            self.set_index = set_index;
            self.reload_loadout(host, true);
        }

        let _ = catch_unwind(AssertUnwindSafe(|| {
            editor_win::sync_extras(self.mod_settings.extras)
        }));
        let pump = match catch_unwind(AssertUnwindSafe(editor_win::pump)) {
            Ok(pump) => pump,
            Err(_) => {
                let _ = catch_unwind(AssertUnwindSafe(editor_win::close));
                host.log(
                    LogLevel::Error,
                    "editor: window loop failed safely; mod keeps running; Mod Settings menu still works",
                );
                editor_win::EditorPump::default()
            }
        };
        if let Some(changed) = pump.changed {
            if self.set_index != 0 {
                settings::set_set_index(0);
                self.set_index = 0;
            }
            host.log(LogLevel::Info, &format!("editor: {changed}"));
            self.reload_loadout(host, false);
        }
        if let Some(message) = pump.message {
            host.log(LogLevel::Info, &format!("editor: {message}"));
        }
        if pump.closed {
            host.log(LogLevel::Info, "editor: panel closed");
        }
        let _ = catch_unwind(AssertUnwindSafe(toast_win::pump));

        if host.has_event_hook() {
            let events = host.poll_events();
            if events & EVENT_WEAPON_CHANGED != 0 {
                self.needs_apply = true;
                self.swapped = None;
                self.parts_dirty = true;
                self.gun_identity_seen = None;
                self.free_all_parts(host);
            }
            if self.needs_apply || self.gun_identity_seen.is_none() {
                self.resolve_gun(host);
            }
            if self.sound_dirty {
                self.prepare_sounds(host);
            }
            if settings::sounds() && self.effects_active() {
                // Play only on the rising edge of each event bit. One shot
                // whose hook stays set across several ticks, or fires several
                // times in the same shot, must play one sound, not a burst.
                if events & EVENT_SHOT != 0 {
                    if !self.shot_event_active
                        && events & EVENT_RELOAD == 0
                        && !self.gun_lost
                    {
                        self.play_shot(host);
                    }
                    self.shot_event_active = true;
                } else {
                    self.shot_event_active = false;
                }
                if events & EVENT_RELOAD != 0 {
                    if !self.reload_event_active && !self.gun_lost {
                        self.play_reload(host);
                    }
                    self.reload_event_active = true;
                } else {
                    self.reload_event_active = false;
                }
            } else {
                self.shot_event_active = false;
                self.reload_event_active = false;
            }
        } else {
            if self.needs_apply || self.gun_identity_seen.is_none() {
                self.resolve_gun(host);
            }
            if self.sound_dirty {
                self.prepare_sounds(host);
            }
        }

        self.sync_editor_gun(host);

        if self.effects_active() && self.needs_apply {
            self.apply_weapon(host);
        }
        if settings::spawn_parts() && self.effects_active() {
            if self.parts_dirty && host.now_ms() >= self.next_sync_ms {
                if let Some((weapon_id, plan)) = self.swapped.clone() {
                    let complete = self.sync_parts(host, weapon_id, &plan.placements);
                    self.parts_dirty = !complete;
                    if !complete {
                        self.next_sync_ms = host.now_ms().saturating_add(500);
                    }
                }
            }
            self.follow_parts(host);
            self.sync_beams(host);
            self.follow_beams(host);
        } else {
            self.free_beams(host);
        }
        self.sync_badge();
    }

    /// Ask the host for hooks only for the features that are on. The host
    /// installs each feature once and never adds or removes hooks per frame.
    fn ensure_hooks(&mut self, host: &mut dyn Host) {
        let mut features = 0u32;
        if settings::attachments() {
            features |= HOOK_ATTACHMENTS | HOOK_MODEL | HOOK_CAMERA;
        }
        if settings::sounds() {
            features |= HOOK_SOUND_EVENTS;
        }
        if self.editor_fallback.is_some() {
            features |= HOOK_MODEL;
        }
        if features != self.hooks_requested {
            host.ensure_hooks(features);
            self.hooks_requested = features;
        }
    }

    /// Build the sound bank once, on first fitted sound use. Startup and the
    /// off path do no sound folder scan, WAV validation or recipe writes.
    fn ensure_sounds(&mut self, host: &mut dyn Host) {
        if self.sounds_loaded {
            return;
        }
        let Some(root) = self.root.clone() else {
            return;
        };
        self.sounds_loaded = true;
        let bank = SoundBank::load(&root, None);
        for warning in &bank.warnings {
            host.log(LogLevel::Warn, &format!("sound: {warning}"));
        }
        host.log(
            LogLevel::Info,
            &format!(
                "sounds: 1 base shot + {} generated variants, {} magazine reload variants, 1 base reload; clips: {} shot, {} reload, {} attachment variants",
                bank.shot_file_count(),
                bank.reload_file_count(),
                bank.clip_shot_count(),
                bank.clip_reload_count(),
                bank.clip_variant_count()
            ),
        );
        for line in bank.clip_log_lines() {
            host.log(LogLevel::Info, &line);
        }
        let with_clip = bank.clip_variant_gun_count();
        let without_clip = GUN_CLIP_NAMES.len().saturating_sub(with_clip);
        host.log(
            LogLevel::Info,
            &format!(
                "sound clips: {with_clip} guns have a clip, {without_clip} have no clip and use recipes, {} had no match",
                self.sound_unmatched
            ),
        );
        self.sounds = Some(bank);
    }

    fn record_tick_timing(&mut self, host: &mut dyn Host, started: Instant) {
        let micros = started.elapsed().as_micros().min(u64::MAX as u128) as u64;
        self.timing_ticks = self.timing_ticks.saturating_add(1);
        self.timing_total_us = self.timing_total_us.saturating_add(micros);
        if micros > self.timing_worst_us {
            self.timing_worst_us = micros;
        }
        let window_ms = self.timing_window_start.elapsed().as_millis();
        if window_ms >= TIMING_LOG_INTERVAL_MS {
            let ticks = self.timing_ticks;
            let line = timing_line(
                ticks,
                self.timing_total_us,
                self.timing_worst_us,
                window_ms,
            );
            host.log(LogLevel::Info, &line);
            self.timing_window_start = Instant::now();
            self.timing_ticks = 0;
            self.timing_total_us = 0;
            self.timing_worst_us = 0;
        }
    }

    /// Smoke helper: reload the current loadout from config.toml.
    pub fn smoke_reload_loadout(&mut self, host: &mut dyn Host) {
        self.reload_loadout(host, false);
    }

    /// Smoke helper: running work bits (1 self-check, 2 model box dump).
    pub fn smoke_busy(&self) -> u32 {
        let mut bits = 0;
        if self.selfcheck.is_some() {
            bits |= 1;
        }
        if self.box_dump.is_some() {
            bits |= 2;
        }
        bits
    }

    /// Free every normal part object and any self-check object on mod
    /// shutdown. Every recipe model is tracked under its part and freed here.
    pub fn shutdown(&mut self, host: &mut dyn Host) {
        let _ = catch_unwind(AssertUnwindSafe(editor_win::close));
        self.badge_visible = false;
        let _ = catch_unwind(AssertUnwindSafe(toast_win::close_all));
        host.optic_zoom(1.0);
        let applied_ids: Vec<u32> = self.applied.iter().copied().collect();
        for weapon_id in applied_ids {
            self.restore_weapon(host, weapon_id);
        }
        self.swapped = None;
        self.needs_apply = false;
        self.prepared_sounds = None;
        self.shot_event_active = false;
        self.reload_event_active = false;
        self.stop_mod_sound(host);
        if !self.applied.is_empty() {
            host.log(
                LogLevel::Warn,
                &format!(
                    "shutdown: {} weapon(s) could not be restored",
                    self.applied.len()
                ),
            );
        }
        let tracked = if let Some(run) = self.selfcheck.as_mut() {
            run.probe = None;
            std::mem::take(&mut run.tracked_objects)
        } else {
            Vec::new()
        };
        for object in tracked {
            match catch_unwind(AssertUnwindSafe(|| host.attach_free(object))) {
                Ok(Ok(())) => {
                    self.live_objects = self.live_objects.saturating_sub(1);
                    self.objects_freed += 1;
                }
                _ => self.remember_orphan(object),
            }
        }
        let parts = self.parts.len();
        let models: usize = self.parts.values().map(|part| part.objects.len()).sum();
        self.free_all_parts(host);
        let orphans = std::mem::take(&mut self.orphan_objects);
        for object in orphans {
            match catch_unwind(AssertUnwindSafe(|| host.attach_free(object))) {
                Ok(Ok(())) => {
                    self.live_objects = self.live_objects.saturating_sub(1);
                    self.objects_freed += 1;
                }
                _ => self.remember_orphan(object),
            }
        }
        if parts > 0 || models > 0 {
            host.log(
                LogLevel::Info,
                &format!("shutdown: freed {models} model(s) in {parts} part(s)"),
            );
        }
        host.log(
            LogLevel::Info,
            &format!(
                "objects: spawned {}, freed {}, live {} at shutdown",
                self.objects_spawned, self.objects_freed, self.live_objects
            ),
        );
        if self.live_objects > 0 {
            host.log(
                LogLevel::Warn,
                &format!(
                    "objects: {} object(s) have no matching free; possible orphan",
                    self.live_objects
                ),
            );
        }
    }

    // Per-frame input poll: keep the fixed-index loop for stable hot-path timing.
    #[allow(clippy::needless_range_loop)]
    fn handle_keys(&mut self, host: &mut dyn Host) {
        let mut pressed = [false; ACTION_COUNT];
        for index in 0..ACTION_COUNT {
            let vk = self.keys.keys[index];
            if vk == 0 {
                continue;
            }
            let down = host.key_down(vk);
            pressed[index] = down && !self.key_prev[index];
            self.key_prev[index] = down;
        }
        if pressed[ACTION_DUMP_BOXES] {
            if self.box_dump.is_some() {
                self.stop_box_dump(host, "dump key");
            } else {
                self.start_box_dump(host);
            }
        }
        let running = self.selfcheck.is_some();
        if pressed[ACTION_SELFCHECK] {
            if running {
                self.stop_selfcheck(host, "self-check key");
            } else {
                self.start_selfcheck(host);
            }
            return;
        }
        if running {
            return;
        }
        if pressed[ACTION_OPEN_EDITOR] {
            self.open_editor(host, "F1 key");
        }
        if pressed[ACTION_TOGGLE] {
            self.toggle(host);
        }
        if pressed[ACTION_RELOAD] {
            self.reload(host);
        }
        if pressed[ACTION_QUICK_CYCLE] {
            self.quick_cycle(host);
        }
        if pressed[ACTION_STATS_READOUT] {
            self.stats_readout(host);
        }
    }

    fn stop_selfcheck(&mut self, host: &mut dyn Host, why: &str) {
        if let Some(run) = self.selfcheck.as_mut() {
            if !run.stop_requested {
                run.stop_requested = true;
                run.stop_reason = Some(why.to_string());
            }
            run.next_step_ms = host.now_ms();
        }
    }

    fn start_box_dump(&mut self, host: &mut dyn Host) {
        if self.box_dump.is_some() {
            return;
        }
        let names: Vec<NamedModel> = boxdump::dump_names()
            .into_iter()
            .take(boxdump::MAX_MODELS)
            .collect();
        if names.is_empty() {
            host.log(LogLevel::Warn, "model box dump: no model names to look up");
            return;
        }
        let now = host.now_ms();
        self.box_dump = Some(BoxDumpRun {
            names,
            next_index: 0,
            next_step_ms: now,
            started_ms: now,
            started_at: boxdump::utc_timestamp_now(),
            rows: Vec::new(),
            stopped_reason: None,
        });
    }

    fn stop_box_dump(&mut self, host: &mut dyn Host, why: &str) {
        if let Some(run) = self.box_dump.as_mut() {
            if run.stopped_reason.is_none() {
                run.stopped_reason = Some(why.to_string());
            }
            run.next_step_ms = host.now_ms();
        }
    }

    fn tick_box_dump(&mut self, host: &mut dyn Host) {
        let now = host.now_ms();
        let action = match self.box_dump.as_mut() {
            Some(run) => {
                if run.stopped_reason.is_some() || run.next_index >= run.names.len() {
                    BoxDumpAction::Finish
                } else if now.saturating_sub(run.started_ms) > boxdump::MAX_TIME_MS {
                    run.stopped_reason =
                        Some(format!("time cap {} ms reached", boxdump::MAX_TIME_MS));
                    BoxDumpAction::Finish
                } else if now < run.next_step_ms {
                    BoxDumpAction::Wait
                } else {
                    BoxDumpAction::Lookup
                }
            }
            None => return,
        };
        match action {
            BoxDumpAction::Wait => {}
            BoxDumpAction::Finish => self.finish_box_dump(host),
            BoxDumpAction::Lookup => {
                let Some((name, key)) = self.box_dump.as_ref().and_then(|run| {
                    run.names
                        .get(run.next_index)
                        .map(|model| (model.name.clone(), model.key))
                }) else {
                    return;
                };
                let lookup =
                    catch_unwind(AssertUnwindSafe(|| host.lookup_model_box(key))).unwrap_or(None);
                let row =
                    boxdump::DumpRow::from_lookup(&name, key, lookup, boxdump::utc_timestamp_now());
                if let Some(run) = self.box_dump.as_mut() {
                    run.rows.push(row);
                    run.next_index += 1;
                    run.next_step_ms = now.saturating_add(boxdump::STEP_DELAY_MS);
                }
            }
        }
    }

    fn finish_box_dump(&mut self, host: &mut dyn Host) {
        let Some(run) = self.box_dump.take() else {
            return;
        };
        let planned = run.names.len();
        let found = run.rows.iter().filter(|row| row.found).count();
        let missing = run.rows.len() - found;
        let stop_note = run
            .stopped_reason
            .as_ref()
            .map(|reason| format!(", stopped ({reason})"))
            .unwrap_or_default();
        match boxdump::write_result(
            self.root.as_deref(),
            &run.started_at,
            planned,
            &run.rows,
            run.stopped_reason.as_deref(),
        ) {
            Ok((json_path, text_path)) => host.log(
                LogLevel::Info,
                &format!(
                    "model box dump: {} of {} names checked, {found} found, {missing} missing{stop_note}; wrote {} and {}",
                    run.rows.len(),
                    planned,
                    json_path.display(),
                    text_path.display()
                ),
            ),
            Err(why) => host.log(
                LogLevel::Error,
                &format!(
                    "model box dump: {} of {} names checked, {found} found, {missing} missing{stop_note}; write failed: {why}",
                    run.rows.len(),
                    planned
                ),
            ),
        }
    }

    fn open_editor(&mut self, host: &mut dyn Host, source: &str) {
        host.log(
            LogLevel::Info,
            &format!("editor: open requested from {source}"),
        );
        match self.loadout.as_ref() {
            Some(loaded) => {
                host.log(LogLevel::Info, &format!("editor: {}", loadout_line(loaded)));
                host.log(
                    LogLevel::Info,
                    &format!(
                        "editor: keys open_editor=0x{:02X} toggle=0x{:02X} reload=0x{:02X}",
                        self.keys.keys[0], self.keys.keys[1], self.keys.keys[2]
                    ),
                );
            }
            None => host.log(
                LogLevel::Warn,
                "editor: no valid config.toml loadout is loaded",
            ),
        }
        host.ensure_hooks(HOOK_MODEL);
        match self.build_editor_session(host) {
            Ok(session) => {
                host.log(
                    LogLevel::Info,
                    &format!(
                        "editor: gun {} · family {} · preview {}",
                        session.gun.name,
                        session.gun.family,
                        session.gun.source.label()
                    ),
                );
                match session.gun.source {
                    PreviewSource::GameBounds => host.log(
                        LogLevel::Info,
                        "editor: game renderer is not reachable from Mod Settings; side preview drawn from real gun model bounds from LookupModelByKey",
                    ),
                    PreviewSource::OverrideGlb => host.log(
                        LogLevel::Info,
                        "editor: game renderer is not reachable from Mod Settings; side preview drawn from the optional gun GLB override",
                    ),
                    PreviewSource::Missing => host.log(
                        LogLevel::Warn,
                        "editor: no gun model box from the game yet; preview stays empty until LookupModelByKey sees the held gun",
                    ),
                }
                let hints = session.key_hints();
                let fallback = session.clone();
                match catch_unwind(AssertUnwindSafe(|| editor_win::open(session))) {
                    Ok(Ok(())) => {
                        self.editor_fallback = None;
                        host.log(
                            LogLevel::Info,
                            &format!("editor: panel opened ({hints}; opened from {source})"),
                        );
                    }
                    Ok(Err(why)) if why.contains("already open") => {
                        host.log(LogLevel::Info, "editor: panel is already open");
                    }
                    Ok(Err(why)) => {
                        self.editor_fallback = Some(fallback);
                        host.log(
                            LogLevel::Error,
                            &format!(
                                "editor: window could not be created: {why}; mod keeps running; Mod Settings fallback controls are ready"
                            ),
                        );
                    }
                    Err(_) => {
                        self.editor_fallback = Some(fallback);
                        host.log(
                            LogLevel::Error,
                            "editor: window could not be created (window error); mod keeps running; Mod Settings fallback controls are ready",
                        );
                    }
                }
            }
            Err(why) => host.log(
                LogLevel::Error,
                &format!(
                    "editor: assets or config missing: {why}; mod keeps running; Mod Settings menu still works"
                ),
            ),
        }
    }

    /// Mod Settings fallback controls. They let the player choose every slot
    /// and part, stage a part and remove it with the same EditorSession rules,
    /// even when the Windows panel cannot be created.
    fn handle_editor_fallback(&mut self, host: &mut dyn Host) {
        let next_slot = settings::take_editor_next_slot();
        let next_part = settings::take_editor_next_part();
        let stage = settings::take_editor_stage_part();
        let remove = settings::take_editor_remove_part();
        if !(next_slot || next_part || stage || remove) {
            return;
        }
        let mut changed = false;
        let Some(session) = self.editor_fallback.as_mut() else {
            host.log(
                LogLevel::Warn,
                "editor fallback: no editor session is ready; open the editor once, then use the fallback switches",
            );
            return;
        };
        if next_slot {
            session.move_slot(1);
            let slot = session.selected_slot();
            let focused = session
                .focused_item_id()
                .map(crate::editor::pretty_item_name)
                .unwrap_or("Part");
            host.log(
                LogLevel::Info,
                &format!(
                    "editor fallback: slot {}/{} {} · part {focused}",
                    session.selected_slot + 1,
                    SLOTS.len(),
                    crate::editor::pretty_slot(slot)
                ),
            );
        }
        if next_part {
            session.move_part(1);
            let slot = session.selected_slot();
            let count = session.slot_items(slot).len();
            let focused = session
                .focused_item_id()
                .map(crate::editor::pretty_item_name)
                .unwrap_or("Part");
            host.log(
                LogLevel::Info,
                &format!(
                    "editor fallback: slot {} · part {}/{} {focused}",
                    crate::editor::pretty_slot(slot),
                    session.focused_index() + 1,
                    count
                ),
            );
        }
        if stage {
            match session.stage_focused() {
                Ok(()) => {
                    changed = true;
                    host.log(
                        LogLevel::Info,
                        &format!(
                            "editor fallback: {}",
                            session.notice.clone().unwrap_or_default()
                        ),
                    );
                }
                Err(why) => host.log(LogLevel::Warn, &format!("editor fallback: {why}")),
            }
        }
        if remove {
            match session.remove_selected_slot() {
                Ok(true) => {
                    changed = true;
                    host.log(
                        LogLevel::Info,
                        &format!(
                            "editor fallback: {}",
                            session.notice.clone().unwrap_or_default()
                        ),
                    );
                }
                Ok(false) => host.log(
                    LogLevel::Info,
                    &format!(
                        "editor fallback: {}",
                        session.notice.clone().unwrap_or_default()
                    ),
                ),
                Err(why) => host.log(LogLevel::Warn, &format!("editor fallback: {why}")),
            }
        }
        if changed {
            if self.set_index != 0 {
                settings::set_set_index(0);
                self.set_index = 0;
            }
            self.reload_loadout(host, false);
        }
    }

    /// Build the attachment editor state for the held gun. The editor always
    /// edits `config.toml` (set 0) and resolves part models with the runtime's
    /// own table and catalog, so editor and runtime agree.
    pub fn build_editor_session(&mut self, host: &mut dyn Host) -> Result<EditorSession, String> {
        let root = self
            .root
            .clone()
            .ok_or_else(|| "asset root not found, so config.toml cannot be edited".to_string())?;
        let loaded = sets::load_set(0, Some(&root))?;
        let config_path = root.join("config.toml");
        let gun = self.build_editor_gun(host, &loaded, &root);
        let mut part_bounds = BTreeMap::new();
        for item in crate::catalogue::ITEMS {
            if crate::config::is_stock_item(item.id) {
                continue;
            }
            let Some(choice) = model_key::resolve_attachment_recipe_choice(
                item.slot,
                item.id,
                &self.game_models,
                &self.attachment_table,
            ) else {
                continue;
            };
            for found in &choice.models {
                if part_bounds.contains_key(&found.key) {
                    continue;
                }
                if let Some(bounds) = host.part_model_bounds(found.key) {
                    if bounds.is_sane() {
                        part_bounds.insert(found.key, bounds);
                    }
                }
            }
        }
        let gun_detected = gun.detected;
        let gun_name = gun.name.clone();
        let mut session = EditorSession::new(
            loaded.config,
            Some(config_path),
            gun,
            self.game_models.clone(),
            self.attachment_table.clone(),
            part_bounds,
        );
        session.keys = self.keys.editor.clone();
        let list_allowed = if gun_detected {
            let allowed = self.mod_settings.gun_allowed(&gun_name);
            user_settings::set_gun_allowed(allowed);
            allowed
        } else {
            self.gun_allowed
        };
        session.mod_enabled = self.mod_enabled;
        session.gun_allowed = list_allowed;
        session.only_listed = self.mod_settings.only_listed;
        session.apply_extras(self.mod_settings.extras);
        session.part_effects = self.mod_settings.part_effects.clone();
        session.settings_path = self
            .root
            .as_ref()
            .map(|root| root.join(user_settings::SETTINGS_FILE));
        session.screenshot_dir = self
            .root
            .as_ref()
            .map(|root| root.join("screenshots").join("bolt-on"));
        self.editor_gun_synced = Some(self.editor_gun_key());
        Ok(session)
    }

    fn effects_active(&self) -> bool {
        self.active && self.mod_enabled && self.gun_allowed
    }

    /// The badge shows only while the mod is on and effects are active, and
    /// while the optional `[extras] badge` switch is on.
    pub fn badge_wanted(&self) -> bool {
        self.mod_settings.extras.badge && self.effects_active()
    }

    /// Current public badge state (also updated by the runtime sync paths).
    pub fn badge_visible(&self) -> bool {
        self.badge_visible
    }

    /// Update the visible badge only when its wanted state changes, so the
    /// steady tick does no Win32 call and the badge never flickers.
    fn sync_badge(&mut self) {
        let wanted = self.badge_wanted();
        if self.badge_visible == wanted {
            return;
        }
        self.badge_visible = wanted;
        let _ = catch_unwind(AssertUnwindSafe(|| toast_win::set_badge(wanted)));
    }

    fn held_gun_info_for(
        &self,
        loaded: &LoadedLoadout,
        display: &str,
        gun_id: Option<&str>,
        host_family: Option<String>,
    ) -> HeldGunInfo {
        let wanted = normalize_gun_lookup(display);
        let lookup_name = |name: &str| normalize_gun_lookup(name).eq_ignore_ascii_case(wanted);
        let mut entry = if wanted.is_empty() {
            None
        } else {
            loaded.config.guns.iter().find(|gun| lookup_name(&gun.name))
        };
        if entry.is_none() {
            if let Some(id) = gun_id {
                if let Some(id_name) = gun_name_for_id(id) {
                    let wanted_id = normalize_gun_lookup(id_name);
                    entry = loaded.config.guns.iter().find(|gun| {
                        normalize_gun_lookup(&gun.name).eq_ignore_ascii_case(wanted_id)
                    });
                }
            }
        }
        let class = entry.map(|gun| gun.class.clone());
        let supported_slots = entry.map(|gun| gun.slots.clone());
        let family = class
            .as_deref()
            .and_then(family_for_gun_class)
            .map(str::to_string)
            .or_else(|| host_family.filter(|family| !family.trim().is_empty()))
            .unwrap_or_else(|| loaded.config.family.clone());
        let name = if !display.trim().is_empty() {
            display.trim().to_string()
        } else if let Some(name) = gun_id.and_then(gun_name_for_id) {
            name.to_string()
        } else if let Some(id) = gun_id {
            id.to_string()
        } else {
            "Held gun".to_string()
        };
        HeldGunInfo {
            name,
            gun_id: gun_id.map(str::to_string),
            family,
            class,
            supported_slots,
        }
    }

    fn current_or_last_gun(&self) -> Option<(&HeldGunInfo, bool)> {
        if let Some(info) = self.held_gun.as_ref() {
            Some((info, false))
        } else {
            self.last_known_gun.as_ref().map(|info| (info, true))
        }
    }

    fn editor_gun_key(&self) -> (Option<HeldGunInfo>, bool, bool) {
        match self.current_or_last_gun() {
            Some((info, last_known)) => {
                let allowed = self.mod_settings.gun_allowed(&info.name);
                (Some(info.clone()), last_known, allowed)
            }
            None => (None, false, self.gun_allowed),
        }
    }

    /// Fit a loadout item map for the current (or last-known) held gun. When
    /// no gun is known, keep the old config-family filter so runtime behavior
    /// stays safe.
    fn held_fit_items(
        &self,
        loaded: &LoadedLoadout,
        items: &BTreeMap<String, String>,
    ) -> BTreeMap<String, String> {
        if let Some((info, _)) = self.current_or_last_gun() {
            if !self.mod_settings.gun_allowed(&info.name) {
                return BTreeMap::new();
            }
            filter_for_gun(items, &info.family, info.supported_slots.as_deref()).0
        } else {
            filter_for_family(items, &loaded.config.family).0
        }
    }

    /// Read the held gun without changing runtime state, for the editor when
    /// the mod is off or no tick has resolved the gun yet.
    fn inspect_held_gun_info(&self, host: &mut dyn Host, loaded: &LoadedLoadout) -> Option<HeldGunInfo> {
        if !host.has_weapon_hook() {
            return None;
        }
        let state = match host.weapon_read() {
            Ok(Some(state)) if state.flags & WEAPON_EQUIPPED != 0 && state.weapon_id != 0 => state,
            _ => return None,
        };
        let weapon_id = state.weapon_id;
        if let Some(override_id) = loaded.config.gun.clone() {
            let display = gun_name_for_id(&override_id)
                .map(str::to_string)
                .unwrap_or_else(|| override_id.clone());
            let host_family = host.weapon_family();
            return Some(self.held_gun_info_for(
                loaded,
                &display,
                Some(override_id.as_str()),
                host_family,
            ));
        }
        let mut game_name = host.gun_name(weapon_id);
        if game_name.is_none() {
            if let Some(names) = host.gun_names() {
                if names.len() == 1 && !names[0].trim().is_empty() {
                    game_name = Some(names[0].clone());
                }
            }
        }
        let model_key = host.gun_model_key(weapon_id);
        let host_family = host.weapon_family();
        if let Some(gun_id) = match_gun_identity(
            game_name.as_deref(),
            model_key,
            Some(weapon_id),
            &loaded.config.gun_ids,
        ) {
            let display = game_name
                .clone()
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| {
                    gun_name_for_id(&gun_id)
                        .unwrap_or(gun_id.as_str())
                        .to_string()
                });
            return Some(self.held_gun_info_for(
                loaded,
                &display,
                Some(gun_id.as_str()),
                host_family,
            ));
        }
        let display = game_name
            .filter(|name| !name.trim().is_empty())
            .or_else(|| model_key.map(|key| format!("0x{key:016X}")))
            .unwrap_or_else(|| format!("weapon {weapon_id}"));
        host_family
            .filter(|family| !family.trim().is_empty())
            .map(|family| self.held_gun_info_for(loaded, &display, None, Some(family)))
    }

    fn build_editor_gun(
        &self,
        host: &mut dyn Host,
        loaded: &LoadedLoadout,
        root: &Path,
    ) -> EditorGun {
        let state = host.weapon_read().ok().flatten();
        let weapon_id = state
            .filter(|state| state.flags & WEAPON_EQUIPPED != 0 && state.weapon_id != 0)
            .map(|state| state.weapon_id)
            .unwrap_or(0);
        let (info, last_known) = match self.current_or_last_gun() {
            Some((info, last_known)) => (Some(info.clone()), last_known),
            None => match self.inspect_held_gun_info(host, loaded) {
                Some(info) => (Some(info), false),
                None => (None, false),
            },
        };
        let (name, family, class, supported_slots, detected) = match info {
            Some(info) => (
                info.name.clone(),
                info.family.clone(),
                info.class.clone(),
                info.supported_slots.clone(),
                true,
            ),
            None => (
                "No gun detected".to_string(),
                loaded.config.family.clone(),
                None,
                None,
                false,
            ),
        };
        let model_key = if weapon_id != 0 {
            host.gun_model_key(weapon_id)
        } else {
            None
        };
        let mut model: Option<GunModel> = None;
        let mut source = PreviewSource::Missing;
        let mut override_path = None;
        if detected {
            if let Some(path) = glb::override_model_path(root, &family) {
                match glb::model_info(&path) {
                    Ok(info) => {
                        model = Some(info);
                        source = PreviewSource::OverrideGlb;
                        override_path = Some(path);
                    }
                    Err(why) => host.log(
                        LogLevel::Warn,
                        &format!(
                            "editor: {}: {why}; using the game gun box instead",
                            path.display()
                        ),
                    ),
                }
            }
        }
        if model.is_none() && weapon_id != 0 {
            if let Some(game_model) = host.gun_model(weapon_id) {
                if game_model.bounds.is_sane() {
                    model = Some(game_model);
                    source = PreviewSource::GameBounds;
                } else {
                    host.log(
                        LogLevel::Warn,
                        "editor: gun model box has zero, negative or invalid size; preview stays empty",
                    );
                }
            }
        }
        EditorGun::new(family, name, model_key, model, source, override_path)
            .with_gun_class(class, supported_slots)
            .with_detection(detected, last_known)
    }

    /// Push a held-gun change to an open editor or fallback session. Only
    /// builds a new gun preview when the resolved gun or allow state changed.
    fn sync_editor_gun(&mut self, host: &mut dyn Host) {
        // No editor window or fallback session: do no per-tick work or allocations.
        if self.editor_fallback.is_none() && !editor_win::is_open() {
            return;
        }
        let key = self.editor_gun_key();
        if self.editor_gun_synced.as_ref() == Some(&key) {
            return;
        }
        if self.editor_fallback.is_none() && !editor_win::is_open() {
            self.editor_gun_synced = Some(key);
            return;
        }
        let Some(root) = self.root.clone() else {
            self.editor_gun_synced = Some(key);
            return;
        };
        let Some(loaded) = self.loadout.clone() else {
            self.editor_gun_synced = Some(key);
            return;
        };
        let (_, _, allowed) = key;
        let gun = self.build_editor_gun(host, &loaded, &root);
        if let Some(session) = self.editor_fallback.as_mut() {
            session.apply_gun(gun.clone(), allowed);
        }
        let _ = catch_unwind(AssertUnwindSafe(|| {
            editor_win::sync_gun(gun, allowed)
        }));
        self.editor_gun_synced = Some(self.editor_gun_key());
    }

    /// Build the live editor reload snapshot from the current runtime state.
    fn editor_reload_state(&self) -> Option<EditorReload> {
        let loaded = self.loadout.as_ref()?;
        Some(EditorReload {
            config: loaded.config.clone(),
            keys: self.keys.editor.clone(),
            part_effects: self.mod_settings.part_effects.clone(),
            extras: self.mod_settings.extras,
            mod_enabled: self.mod_enabled,
            gun_allowed: self.gun_allowed,
            only_listed: self.mod_settings.only_listed,
            table: self.attachment_table.clone(),
        })
    }

    /// Push a reload into the fallback session and any open editor window. The
    /// editor stays open and keeps its navigation, compare and photo state.
    fn sync_editor_reload(&mut self) {
        if self.editor_fallback.is_none() && !editor_win::is_open() {
            return;
        }
        let Some(reload) = self.editor_reload_state() else {
            return;
        };
        if let Some(session) = self.editor_fallback.as_mut() {
            session.apply_reload(reload.clone());
        }
        let _ = catch_unwind(AssertUnwindSafe(|| editor_win::sync_reload(reload)));
    }

    /// Call host.sound_stop only when a mod clip was actually started and not
    /// stopped yet. Silent transitions never touch the host audio channel.
    fn stop_mod_sound(&mut self, host: &mut dyn Host) {
        if self.sound_playing {
            host.sound_stop();
            self.sound_playing = false;
        }
    }

    /// Clear prepared clips and event latches when the gun goes away so no
    /// stale shot or reload can play while unarmed.
    fn mark_gun_missing(&mut self, host: &mut dyn Host) {
        let was_lost = self.gun_lost && self.held_gun.is_none() && self.sound_weapon_id.is_none();
        if !was_lost {
            let had_gun = self.held_gun.is_some() || self.sound_weapon_id.is_some();
            let had_queue = self.prepared_sounds.is_some()
                || self.shot_event_active
                || self.reload_event_active;
            if had_gun || had_queue {
                self.stop_mod_sound(host);
                self.prepared_sounds = None;
                self.sound_dirty = true;
            }
            self.shot_event_active = false;
            self.reload_event_active = false;
        }
        self.held_gun = None;
        self.sound_weapon_id = None;
        self.gun_lost = true;
        self.gun_identity_seen = None;
    }

    /// Free parts and restore every changed weapon, model and sound state.
    fn restore_stock(&mut self, host: &mut dyn Host, _reason: &str) -> usize {
        host.optic_zoom(1.0);
        self.free_all_parts(host);
        self.swapped = None;
        self.parts_dirty = false;
        let ids: Vec<u32> = self.applied.iter().copied().collect();
        let mut restored = 0usize;
        for weapon_id in &ids {
            if self.restore_weapon(host, *weapon_id) {
                restored += 1;
            }
        }
        self.swapped = None;
        self.prepared_sounds = None;
        self.shot_event_active = false;
        self.reload_event_active = false;
        self.stop_mod_sound(host);
        self.sound_dirty = true;
        self.needs_apply = false;
        restored
    }

    /// Retry any weapon restore that failed earlier. A failed restore keeps
    /// the weapon in `applied` and its baseline, so the next tick can put the
    /// stock values back without losing the original baseline.
    fn retry_pending_restores(&mut self, host: &mut dyn Host) {
        if self.restore_failed.is_empty() {
            return;
        }
        let ids: Vec<u32> = self.restore_failed.iter().copied().collect();
        for weapon_id in ids {
            if self.applied.contains(&weapon_id) {
                self.restore_weapon(host, weapon_id);
            } else {
                self.restore_failed.remove(&weapon_id);
                self.restore_warned.remove(&weapon_id);
            }
        }
    }

    /// Re-read config.toml without touching live game state. Used while the
    /// mod is off and when F8 turns it back on, so a config saved by the
    /// editor just before F8 off is not lost.
    fn refresh_loadout_from_disk(&mut self, host: &mut dyn Host) -> bool {
        let mut loaded = match sets::load_set(self.set_index, self.root.as_deref()) {
            Ok(loaded) => loaded,
            Err(why) => {
                host.log(
                    LogLevel::Error,
                    &format!(
                        "loadout set `{}`: {why}; keeping previous loadout",
                        sets::SET_NAMES[self.set_index]
                    ),
                );
                return false;
            }
        };
        if let Ok(plan) = plan_with_effects(&loaded.config, &self.mod_settings.part_effects) {
            loaded.plan = plan;
        }
        self.resolved_gun_id = loaded.config.gun.clone();
        self.gun_identity_seen = None;
        if let Some(session) = self.editor_fallback.as_mut() {
            session.config = loaded.config.clone();
            session.apply_extras(self.mod_settings.extras);
            session.part_effects = self.mod_settings.part_effects.clone();
            session.settings_path = self
                .root
                .as_ref()
                .map(|root| root.join(user_settings::SETTINGS_FILE));
        }
        self.loadout = Some(loaded);
        self.swapped = None;
        self.sync_editor_reload();
        true
    }

    fn update_gun_allowed(&mut self, host: &mut dyn Host, gun_name: &str) {
        let new_allowed = self.mod_settings.gun_allowed(gun_name);
        let was_effective = self.mod_enabled && self.gun_allowed;
        let changed = new_allowed != self.gun_allowed;
        self.gun_allowed = new_allowed;
        user_settings::set_gun_allowed(new_allowed);
        let now_effective = self.mod_enabled && new_allowed;
        if was_effective && !now_effective {
            let restored = self.restore_stock(host, "settings.ini gun off");
            host.log(
                LogLevel::Info,
                &format!(
                    "settings.ini: gun \"{gun_name}\" is not allowed; stock restored ({restored} weapon(s))"
                ),
            );
        } else if !was_effective && now_effective {
            self.sound_dirty = true;
            self.needs_apply = true;
            host.log(
                LogLevel::Info,
                &format!("settings.ini: gun \"{gun_name}\" is allowed; attachments on"),
            );
        } else if changed && !new_allowed {
            host.log(
                LogLevel::Info,
                &format!("settings.ini: gun \"{gun_name}\" is not allowed; stays stock"),
            );
        } else if changed && new_allowed && self.mod_enabled {
            host.log(
                LogLevel::Info,
                &format!("settings.ini: gun \"{gun_name}\" is allowed"),
            );
        }
    }

    /// F9 quick-test cycle: fit the next catalogue part on the held gun,
    /// save `config.toml` the same way the editor does, and apply stats, model
    /// and sound at once. It does nothing when the mod is off, no gun is held,
    /// the gun is not allowed, or the part list has no fit for this family.
    fn quick_cycle(&mut self, host: &mut dyn Host) {
        if !self.mod_enabled {
            return;
        }
        self.resolve_gun(host);
        if !self.effects_active() {
            return;
        }
        let Some(root) = self.root.clone() else {
            host.log(
                LogLevel::Warn,
                "quick cycle: asset root not found; no change",
            );
            return;
        };
        let weapon_id = match host.weapon_read() {
            Ok(Some(state)) if state.flags & WEAPON_EQUIPPED != 0 && state.weapon_id != 0 => {
                state.weapon_id
            }
            _ => return,
        };
        if self.quick_cycle_weapon != Some(weapon_id) {
            self.quick_cycle_weapon = Some(weapon_id);
            self.quick_cycle_slot = 0;
        }
        let loaded = match sets::load_set(0, Some(&root)) {
            Ok(loaded) => loaded,
            Err(why) => {
                host.log(
                    LogLevel::Error,
                    &format!("quick cycle: config.toml: {why}; no change"),
                );
                return;
            }
        };
        let held = self.current_or_last_gun().map(|(info, _)| info.clone());
        let host_family = held
            .as_ref()
            .map(|info| info.family.clone())
            .or_else(|| host.weapon_family())
            .filter(|family| crate::config::known_family(family))
            .unwrap_or_else(|| loaded.config.family.clone());
        let config_family = loaded.config.family.as_str();
        let families: Vec<&str> = if host_family == config_family {
            vec![host_family.as_str()]
        } else {
            vec![host_family.as_str(), config_family]
        };
        let supported_slots = held.as_ref().and_then(|info| info.supported_slots.as_deref());
        let Some(step) = quick_cycle_step_for_gun(
            &families,
            supported_slots,
            &loaded.config.items,
            self.quick_cycle_slot,
        ) else {
            host.log(LogLevel::Info, "quick cycle: no parts fit this gun");
            return;
        };
        let mut candidate = loaded.config.items.clone();
        candidate.insert(step.slot.to_string(), step.item.to_string());
        let path = root.join("config.toml");
        if let Err(why) = save_items_to_config(&path, &candidate) {
            host.log(LogLevel::Warn, &format!("quick cycle: {why}; no change"));
            return;
        }
        if self.set_index != 0 {
            settings::set_set_index(0);
            self.set_index = 0;
        }
        let line = format!(
            "{}: {}",
            pretty_slot(step.slot),
            pretty_item_name(step.item)
        );
        host.log(
            LogLevel::Info,
            &format!("quick cycle: {line} (saved config.toml)"),
        );
        host.show_toast(&line);
        self.quick_cycle_slot = step.next_slot;
        self.reload_loadout(host, false);
    }

    /// F10 stats readout: write one compact block for the held gun's current
    /// build to the log and show a short on-screen confirmation. It does
    /// nothing when the mod is off, no gun is held, or the gun is not allowed.
    /// A held gun that is not in the weapon database logs that plainly.
    fn stats_readout(&mut self, host: &mut dyn Host) {
        if !self.mod_enabled {
            return;
        }
        self.resolve_gun(host);
        if !self.effects_active() {
            return;
        }
        let state = match host.weapon_read() {
            Ok(Some(state)) if state.flags & WEAPON_EQUIPPED != 0 && state.weapon_id != 0 => state,
            _ => return,
        };
        let weapon_id = state.weapon_id;
        let mut gun_name = host
            .gun_name(weapon_id)
            .filter(|name| !name.trim().is_empty());
        if gun_name.is_none() {
            let id = self
                .resolved_gun_id
                .as_deref()
                .or_else(|| gun_id_for_weapon_hash(weapon_id));
            gun_name = id.and_then(gun_name_for_id).map(str::to_string);
        }
        let gun_name = gun_name.unwrap_or_else(|| format!("weapon {weapon_id}"));
        let Some(loaded) = self.loadout.as_ref() else {
            return;
        };
        let items = self.held_fit_items(loaded, &loaded.config.items);
        let Some(stock) = stats::stock_for_known_game(weapon_id, &gun_name) else {
            host.log(
                LogLevel::Info,
                &format!(
                    "stats readout: \"{gun_name}\" is not in the weapon database; no stats logged"
                ),
            );
            host.show_toast(&format!("Stats: {gun_name} not in database"));
            return;
        };
        let fitted = stats::apply_effect(
            stock,
            stats::effects_for_items_with(&items, &self.mod_settings.part_effects),
        );
        let base = self.baselines.get(&weapon_id).copied().unwrap_or(state);
        let min_stock = if base.raw_damage_min.is_finite() && base.raw_damage_min > 0.0 {
            base.raw_damage_min
        } else {
            0.0
        };
        let min_fitted =
            stats::scale_raw_damage_min(min_stock, stock.raw_damage, fitted.raw_damage);
        let optic_fitted = items.get("optic").is_some_and(|id| !is_stock_item(id));
        let optic_zoom = if optic_fitted {
            plan_for_items_with_effects(
                &items,
                loaded.config.rounds,
                &loaded.config.optic_zoom,
                &self.mod_settings.part_effects,
            )
            .ok()
            .map(|plan| crate::optics::clamp_zoom(plan.stats[10]))
            .or(Some(1.0))
        } else {
            None
        };
        let build = SLOTS
            .iter()
            .map(|slot| {
                let part = match items.get(*slot) {
                    Some(id) if !is_stock_item(id) => pretty_item_name(id),
                    _ => "empty",
                };
                format!("{}={}", pretty_slot(slot), part)
            })
            .collect::<Vec<_>>()
            .join(" | ");
        let block = stats::readout_block(
            &gun_name,
            &build,
            stock,
            fitted,
            min_stock,
            min_fitted,
            optic_zoom,
        );
        host.log(LogLevel::Info, &block);
        host.show_toast(&format!("Stats: {gun_name} -> log"));
    }

    fn toggle_mod_enabled(&mut self, host: &mut dyn Host) {
        if let Some(mut run) = self.selfcheck.take() {
            self.finish_selfcheck(host, &mut run, Some("F8 mod toggle".to_string()));
        }
        let enabled = !self.mod_enabled;
        self.mod_enabled = enabled;
        self.shot_event_active = false;
        self.reload_event_active = false;
        self.mod_settings.mod_enabled = enabled;
        user_settings::set_mod_enabled(enabled);
        host.reset_input_state();
        self.key_prev = [true; ACTION_COUNT];
        let saved = match self.root.clone() {
            Some(root) => {
                let path = root.join(user_settings::SETTINGS_FILE);
                match user_settings::write_mod_enabled(&path, enabled) {
                    Ok(()) => format!("saved {}", path.display()),
                    Err(why) => {
                        host.log(
                            LogLevel::Warn,
                            &format!("settings.ini: write failed: {why}"),
                        );
                        "settings.ini write failed".to_string()
                    }
                }
            }
            None => {
                host.log(
                    LogLevel::Warn,
                    "settings.ini: data folder not found; change kept in memory only",
                );
                "settings.ini not written".to_string()
            }
        };
        if enabled {
            host.log(LogLevel::Info, &format!("mod enabled by F8; {saved}"));
            self.gun_identity_seen = None;
            self.quick_cycle_slot = 0;
            self.quick_cycle_weapon = None;
            self.sound_dirty = true;
            self.needs_apply = true;
            self.refresh_loadout_from_disk(host);
            self.retry_pending_restores(host);
            self.retry_orphans(host);
            self.ensure_hooks(host);
            if host.has_weapon_hook() {
                self.resolve_gun(host);
            }
            if self.effects_active() && host.has_weapon_hook() {
                self.apply_weapon(host);
            }
        } else {
            let restored = self.restore_stock(host, "F8");
            let _ = catch_unwind(AssertUnwindSafe(editor_win::close));
            let _ = catch_unwind(AssertUnwindSafe(toast_win::close));
            host.log(
                LogLevel::Info,
                &format!("mod disabled by F8; {saved}; restored stock ({restored} weapon(s))"),
            );
        }
        if let Some(session) = self.editor_fallback.as_mut() {
            session.mod_enabled = enabled;
            session.gun_allowed = self.gun_allowed;
            session.only_listed = self.mod_settings.only_listed;
            session.apply_extras(self.mod_settings.extras);
            session.part_effects = self.mod_settings.part_effects.clone();
            session.settings_path = self
                .root
                .as_ref()
                .map(|root| root.join(user_settings::SETTINGS_FILE));
        }
        self.sync_editor_gun(host);
        self.sync_badge();
    }

    fn toggle(&mut self, host: &mut dyn Host) {
        if self.active {
            self.active = false;
            settings::set_attachments(false);
            host.optic_zoom(1.0);
            self.free_all_parts(host);
            let ids: Vec<u32> = self.applied.iter().copied().collect();
            let mut restored = 0usize;
            for weapon_id in &ids {
                if self.restore_weapon(host, *weapon_id) {
                    restored += 1;
                }
            }
            self.swapped = None;
            self.parts_dirty = false;
            self.needs_apply = false;
            self.prepared_sounds = None;
            self.shot_event_active = false;
            self.reload_event_active = false;
            self.stop_mod_sound(host);
            host.log(
                LogLevel::Info,
                &format!("toggle: off; restored {restored} weapon(s)"),
            );
        } else {
            self.active = true;
            self.sound_dirty = true;
            settings::set_attachments(true);
            self.needs_apply = true;
            host.log(LogLevel::Info, "toggle: on");
            if host.has_weapon_hook() {
                self.apply_weapon(host);
            }
        }
        self.sync_badge();
    }

    fn reload(&mut self, host: &mut dyn Host) {
        let _ = catch_unwind(AssertUnwindSafe(toast_win::close));
        let loaded_settings = user_settings::load_settings(self.root.as_deref());
        for warning in &loaded_settings.warnings {
            host.log(LogLevel::Warn, warning);
        }
        if !loaded_settings.part_effects.is_empty() {
            host.log(
                LogLevel::Info,
                &format!(
                    "settings.ini: part effects tuned for {} field(s)",
                    loaded_settings.part_effects.field_count()
                ),
            );
        }
        self.mod_settings = loaded_settings;
        self.mod_enabled = self.mod_settings.mod_enabled;
        user_settings::set_mod_enabled(self.mod_enabled);
        log_enabled_extras(host, self.mod_settings.extras);
        if self.mod_enabled {
            let total_guns = self
                .loadout
                .as_ref()
                .map(|loaded| loaded.config.guns.len())
                .unwrap_or(0);
            host.log(
                LogLevel::Info,
                &format!(
                    "settings.ini: reload; mod enabled; only_listed={}; {} of {} guns allowed",
                    if self.mod_settings.only_listed { 1 } else { 0 },
                    self.mod_settings.allowed_gun_count(total_guns),
                    total_guns
                ),
            );
            self.sound_dirty = true;
        } else {
            host.log(LogLevel::Info, "mod disabled by settings.ini");
            self.restore_stock(host, "settings.ini reload");
            self.needs_apply = false;
            self.prepared_sounds = None;
            self.sounds = None;
            self.sounds_loaded = false;
        }
        self.gun_identity_seen = None;
        let settings_path = self
            .root
            .as_ref()
            .map(|root| root.join(user_settings::SETTINGS_FILE));
        self.keys = load_keybinds_from_settings(settings_path.as_deref(), self.keys_path.as_deref());
        for warning in &self.keys.warnings {
            host.log(LogLevel::Warn, warning);
        }
        host.log(
            LogLevel::Info,
            &format!(
                "reload: keys open_editor=0x{:02X} toggle=0x{:02X} reload=0x{:02X} selfcheck=0x{:02X} dump_boxes=0x{:02X} quick_cycle=0x{:02X} stats_readout=0x{:02X}",
                self.keys.keys[0],
                self.keys.keys[1],
                self.keys.keys[2],
                self.keys.keys[ACTION_SELFCHECK],
                self.keys.keys[ACTION_DUMP_BOXES],
                self.keys.keys[ACTION_QUICK_CYCLE],
                self.keys.keys[ACTION_STATS_READOUT]
            ),
        );
        self.quick_cycle_slot = 0;
        self.quick_cycle_weapon = None;
        if !self.mod_enabled {
            // Turning the mod off on F3 closes the editor (the off path does
            // not pump its window); keep the parsed loadout fresh while off
            // so a later F8 enable uses edits made to config.toml.
            let _ = catch_unwind(AssertUnwindSafe(editor_win::close));
            self.refresh_loadout_from_disk(host);
            self.sync_badge();
            return;
        }
        self.ensure_hooks(host);
        if let Some(root) = self.root.clone() {
            let (table, warnings) = model_key::load_attachment_model_table(Some(&root));
            for warning in &warnings {
                host.log(LogLevel::Warn, warning);
            }
            self.attachment_table = table;
            self.attachment_fallback_logged.clear();
            self.model_size_warned.clear();
            host.log(
                LogLevel::Info,
                &format!(
                    "reload: attachment models {} line(s) from {}",
                    self.attachment_table.len(),
                    root.join(model_key::ATTACHMENT_MODELS_FILE).display()
                ),
            );
            self.part_no_model_logged = BoundedKeys::from_keys(log_attachment_coverage(
                host,
                &self.game_models,
                &self.attachment_table,
            ));
            if settings::sounds() {
                let bank = SoundBank::load(&root, None);
                for warning in &bank.warnings {
                    host.log(LogLevel::Warn, &format!("sound: {warning}"));
                }
                host.log(
                    LogLevel::Info,
                    &format!(
                        "reload: sounds 1 base + {} generated, {} magazine reloads; clips {} shot, {} reload, {} attachment variants",
                        bank.shot_file_count(),
                        bank.reload_file_count(),
                        bank.clip_shot_count(),
                        bank.clip_reload_count(),
                        bank.clip_variant_count()
                    ),
                );
                for line in bank.clip_log_lines() {
                    host.log(LogLevel::Info, &line);
                }
                self.sounds = Some(bank);
                self.sounds_loaded = true;
                self.sound_dirty = true;
            } else {
                self.sounds = None;
                self.sounds_loaded = false;
                self.prepared_sounds = None;
                self.shot_event_active = false;
                self.reload_event_active = false;
                self.stop_mod_sound(host);
            }
        }
        self.reload_loadout(host, false);
        self.sync_editor_reload();
        self.sync_badge();
    }

    fn reload_loadout(&mut self, host: &mut dyn Host, from_set: bool) {
        // Parse the new config first: a broken file must leave the live
        // loadout and its written weapon state untouched.
        let mut loaded = match sets::load_set(self.set_index, self.root.as_deref()) {
            Ok(loaded) => loaded,
            Err(why) => {
                host.log(
                    LogLevel::Error,
                    &format!(
                        "loadout set `{}`: {why}; keeping previous loadout",
                        sets::SET_NAMES[self.set_index]
                    ),
                );
                return;
            }
        };
        if let Ok(plan) = plan_with_effects(&loaded.config, &self.mod_settings.part_effects) {
            loaded.plan = plan;
        }
        // F3 / set reload: put every applied gun back to stock first, then
        // apply the reloaded loadout from a clean baseline. Unchanged part
        // objects stay alive; sync_parts frees only the parts that changed.
        self.swapped = None;
        let applied_ids: Vec<u32> = self.applied.iter().copied().collect();
        for weapon_id in applied_ids {
            self.restore_weapon(host, weapon_id);
        }
        host.optic_zoom(1.0);
        if from_set {
            host.log(
                LogLevel::Info,
                &format!(
                    "attachment set: {} ({})",
                    sets::SET_NAMES[self.set_index],
                    loaded.config.items_text()
                ),
            );
        } else {
            host.log(LogLevel::Info, &reload_line(&loaded));
        }
        host.log(LogLevel::Info, &loadout_line(&loaded));
        self.resolved_gun_id = loaded.config.gun.clone();
        self.gun_identity_seen = None;
        if let Some(session) = self.editor_fallback.as_mut() {
            session.config = loaded.config.clone();
            session.apply_extras(self.mod_settings.extras);
            session.part_effects = self.mod_settings.part_effects.clone();
            session.settings_path = self
                .root
                .as_ref()
                .map(|root| root.join(user_settings::SETTINGS_FILE));
        }
        self.loadout = Some(loaded);
        self.swapped = None;
        self.sound_dirty = true;
        self.resolve_gun(host);
        self.sync_editor_reload();
        if self.effects_active() {
            self.needs_apply = true;
            if host.has_weapon_hook() {
                self.apply_weapon(host);
            }
        } else {
            self.swapped = None;
            self.free_all_parts(host);
            self.parts_dirty = false;
            self.needs_apply = false;
            self.prepared_sounds = None;
            self.shot_event_active = false;
            self.reload_event_active = false;
            self.stop_mod_sound(host);
        }
    }

    fn restore_applied(&mut self, host: &mut dyn Host) {
        let ids: Vec<u32> = self.applied.iter().copied().collect();
        for weapon_id in ids {
            self.restore_weapon(host, weapon_id);
        }
    }

    fn apply_weapon(&mut self, host: &mut dyn Host) {
        if !self.effects_active() {
            host.optic_zoom(1.0);
            self.restore_applied(host);
            self.needs_apply = false;
            return;
        }
        if !host.has_weapon_hook() {
            host.optic_zoom(1.0);
            self.restore_applied(host);
            self.needs_apply = false;
            return;
        }
        let Some(loaded) = self.loadout.clone() else {
            host.optic_zoom(1.0);
            self.restore_applied(host);
            self.needs_apply = false;
            return;
        };
        let state = match host.weapon_read() {
            Ok(Some(state)) => state,
            Ok(None) => {
                host.optic_zoom(1.0);
                self.swapped = None;
                self.free_all_parts(host);
                self.parts_dirty = false;
                self.restore_applied(host);
                return;
            }
            Err(UNSUPPORTED) => {
                host.optic_zoom(1.0);
                self.swapped = None;
                self.free_all_parts(host);
                self.parts_dirty = false;
                self.restore_applied(host);
                host.log(
                    LogLevel::Warn,
                    "weapon hook not placed; attachments stay planned only, game keeps running",
                );
                self.needs_apply = false;
                return;
            }
            Err(NO_WEAPON) => {
                host.optic_zoom(1.0);
                self.swapped = None;
                self.free_all_parts(host);
                self.parts_dirty = false;
                self.restore_applied(host);
                return;
            }
            Err(code) => {
                host.optic_zoom(1.0);
                self.swapped = None;
                self.free_all_parts(host);
                self.parts_dirty = false;
                self.restore_applied(host);
                if !self.read_warned {
                    host.log(
                        LogLevel::Warn,
                        &format!("weapon read failed (code {code}); skipping this change"),
                    );
                    self.read_warned = true;
                }
                self.needs_apply = false;
                return;
            }
        };
        if state.flags & WEAPON_EQUIPPED == 0 || state.weapon_id == 0 {
            host.optic_zoom(1.0);
            self.swapped = None;
            self.free_all_parts(host);
            self.parts_dirty = false;
            self.restore_applied(host);
            return;
        }
        let stats_ready = state.flags & WEAPON_STATS_VALID != 0;
        if !stats_ready && !self.stats_warned {
            host.log(
                LogLevel::Warn,
                "weapon read has no valid slots or stats; weapon write skipped",
            );
            self.stats_warned = true;
        }
        let weapon_id = state.weapon_id;
        if self
            .swapped
            .as_ref()
            .map(|(id, _)| *id != weapon_id)
            .unwrap_or(false)
        {
            self.free_all_parts(host);
            self.swapped = None;
        }
        let other_ids: Vec<u32> = self
            .applied
            .iter()
            .copied()
            .filter(|id| *id != weapon_id)
            .collect();
        for old in other_ids {
            self.restore_weapon(host, old);
        }
        let held = self.current_or_last_gun().map(|(info, _)| info.clone());
        let family = held
            .as_ref()
            .map(|info| info.family.clone())
            .unwrap_or_else(|| {
                host.weapon_family()
                    .unwrap_or_else(|| loaded.config.family.clone())
            });
        let (items, skipped) = match &held {
            Some(info) if self.mod_settings.gun_allowed(&info.name) => filter_for_gun(
                &loaded.config.items,
                &info.family,
                info.supported_slots.as_deref(),
            ),
            Some(_) => (BTreeMap::new(), vec!["gun turned off in settings.ini".to_string()]),
            None => filter_for_family(&loaded.config.items, &family),
        };
        if !skipped.is_empty() && self.family_warned.insert(family.clone()) {
            host.log(
                LogLevel::Info,
                &format!("fit: {family} skips {}", skipped.join(", ")),
            );
        }
        // The model hook is independent of the stat write: the real gun box
        // can be fitted even when the CWeaponInfo slot/stat offsets are still
        // unverified.
        self.swap_model(host, weapon_id, &family, &items);
        let plan = match plan_for_items_with_effects(
            &items,
            loaded.config.rounds,
            &loaded.config.optic_zoom,
            &self.mod_settings.part_effects,
        ) {
                Ok(plan) => plan,
                Err(why) => {
                    host.optic_zoom(1.0);
                    self.swapped = None;
                    self.free_all_parts(host);
                    self.parts_dirty = false;
                    self.restore_applied(host);
                    host.log(
                        LogLevel::Error,
                        &format!("loadout plan failed: {why}; weapon write skipped"),
                    );
                    self.needs_apply = false;
                    return;
                }
            };
        let zoom = crate::optics::clamp_zoom(plan.stats[10]);
        host.optic_zoom(zoom);
        if zoom > 1.0 && !host.has_camera_hook() && !self.optic_warned {
            self.optic_warned = true;
            host.log(
                LogLevel::Warn,
                "optic zoom: camera FOV hook not placed; zoom stays off, game keeps running",
            );
        }
        if !stats_ready {
            self.needs_apply = false;
            return;
        }
        let base = *self.baselines.entry(weapon_id).or_insert_with(|| state);
        let write = build_write_state(&base, &plan, &items);
        match host.weapon_write(&write) {
            Ok(()) => {
                self.applied.insert(weapon_id);
                self.restore_failed.remove(&weapon_id);
                self.restore_warned.remove(&weapon_id);
                self.needs_apply = false;
                self.write_warned = false;
                host.log(
                    LogLevel::Info,
                    &format!(
                        "applied to weapon {weapon_id}: {} (rounds {})",
                        items_text(&items),
                        write.rounds
                    ),
                );
            }
            Err(code) => {
                // Keep the weapon tracked so F8 off or a reload still asks
                // the host to put the stock baseline back after a partial
                // write or a failed write.
                self.applied.insert(weapon_id);
                if !self.write_warned {
                    host.log(
                        LogLevel::Warn,
                        &format!("weapon write failed (code {code}); game keeps running"),
                    );
                    self.write_warned = true;
                }
                self.needs_apply = false;
            }
        }
    }

    fn restore_weapon(&mut self, host: &mut dyn Host, weapon_id: u32) -> bool {
        if !host.has_weapon_hook() {
            self.applied.remove(&weapon_id);
            self.baselines.remove(&weapon_id);
            self.restore_failed.remove(&weapon_id);
            self.restore_warned.remove(&weapon_id);
            return true;
        }
        match host.weapon_restore(weapon_id) {
            Ok(()) => {
                self.applied.remove(&weapon_id);
                self.baselines.remove(&weapon_id);
                self.restore_failed.remove(&weapon_id);
                self.restore_warned.remove(&weapon_id);
                if self
                    .swapped
                    .as_ref()
                    .map(|(id, _)| *id == weapon_id)
                    .unwrap_or(false)
                {
                    self.swapped = None;
                }
                host.log(
                    LogLevel::Info,
                    &format!("restored weapon {weapon_id} to its baseline"),
                );
                true
            }
            Err(code) => {
                self.restore_failed.insert(weapon_id);
                if self.restore_warned.insert(weapon_id) {
                    host.log(
                        LogLevel::Warn,
                        &format!(
                            "restore failed for weapon {weapon_id} (code {code}); game keeps running"
                        ),
                    );
                }
                false
            }
        }
    }

    fn swap_model(
        &mut self,
        host: &mut dyn Host,
        weapon_id: u32,
        family: &str,
        items: &BTreeMap<String, String>,
    ) {
        if !host.has_model_hook() || self.model_unsupported {
            return;
        }
        let Some(root) = self.root.as_ref() else {
            return;
        };

        // A user may drop the old GLBs in as an override. They are not shipped.
        let mut model: Option<GunModel> = None;
        let mut override_glb: Option<PathBuf> = None;
        if let Some(path) = glb::override_model_path(root, family) {
            match glb::model_info(&path) {
                Ok(info) => {
                    model = Some(info);
                    override_glb = Some(std::path::absolute(&path).unwrap_or(path));
                }
                Err(why) => {
                    if !self.model_warned {
                        self.model_warned = true;
                        host.log(
                            LogLevel::Warn,
                            &format!("{}: {why}; using the game gun box instead", path.display()),
                        );
                    }
                }
            }
        }
        if model.is_none() {
            model = host.gun_model(weapon_id);
        }
        let Some(model) = model else {
            if !self.model_warned {
                self.model_warned = true;
                host.log(
                    LogLevel::Warn,
                    "model: gun bounding box not available from the game; part shapes skipped",
                );
            }
            return;
        };
        if !model.bounds.is_sane() {
            if !self.model_warned {
                self.model_warned = true;
                host.log(
                    LogLevel::Warn,
                    "model: gun bounding box has zero, negative or invalid size; part shapes skipped",
                );
            }
            return;
        }

        let (mut placements, missing_nodes) =
            shape::place_parts(&model.bounds, &model.nodes, items);
        for placement in &mut placements {
            let resolved = model_key::resolve_attachment_recipe_choice(
                &placement.slot,
                &placement.item,
                &self.game_models,
                &self.attachment_table,
            );
            match resolved {
                Some(choice) => {
                    let first = &choice.models[0];
                    let mut pieces = Vec::with_capacity(choice.models.len());
                    let mut missing_name: Option<String> = None;
                    for model_part in &choice.models {
                        match host.part_model_bounds(model_part.key) {
                            Some(bounds) if bounds.is_sane() => {
                                pieces.push(shape::RecipeModelBounds {
                                    name: model_part.name.clone(),
                                    key: model_part.key,
                                    offset: model_part.offset,
                                    rotation: model_part.rotation,
                                    scale: model_part.scale,
                                    tint: model_part.tint,
                                    bounds,
                                })
                            }
                            _ => {
                                missing_name = Some(model_part.name.clone());
                                break;
                            }
                        }
                    }
                    if missing_name.is_none() && pieces.len() == choice.models.len() {
                        match shape::fit_part_recipe_checked(placement, &model.bounds, &pieces) {
                            Ok(()) => {}
                            Err(why) => {
                                let key = format!("{}:{}", placement.slot, placement.item);
                                if self.model_size_warned.insert(key) {
                                    host.log(
                                        LogLevel::Warn,
                                        &format!(
                                            "part {}: {why}; using code shape fallback",
                                            placement.item
                                        ),
                                    );
                                }
                                placement.model_name = None;
                                placement.model_key = None;
                                placement.recipe.clear();
                            }
                        }
                    } else {
                        let missing = missing_name.unwrap_or_else(|| first.name.clone());
                        let key = format!("{}:{}", placement.slot, missing);
                        if self.model_size_warned.insert(key) {
                            host.log(
                                LogLevel::Warn,
                                &format!(
                                    "part {}: no model size for {}; using single model {} fallback",
                                    placement.item, missing, first.name
                                ),
                            );
                        }
                        // Keep the old safe path: if the first model has a box,
                        // fit it as a single part; otherwise keep scale 1.0.
                        let first_bounds = pieces.first().map(|piece| piece.bounds).or_else(|| {
                            host.part_model_bounds(first.key)
                                .filter(|bounds| bounds.is_sane())
                        });
                        match first_bounds {
                            Some(bounds) => {
                                if let Err(why) = shape::fit_part_model_checked(
                                    placement,
                                    &model.bounds,
                                    &bounds,
                                    first.name.clone(),
                                    first.key,
                                ) {
                                    let key = format!("{}:{}", placement.slot, placement.item);
                                    if self.model_size_warned.insert(key) {
                                        host.log(
                                            LogLevel::Warn,
                                            &format!(
                                                "part {}: {why}; using code shape fallback",
                                                placement.item
                                            ),
                                        );
                                    }
                                    placement.model_name = None;
                                    placement.model_key = None;
                                    placement.recipe.clear();
                                }
                            }
                            None => {
                                placement.model_name = Some(first.name.clone());
                                placement.model_key = Some(first.key);
                                placement.recipe.clear();
                                placement.fell_back = false;
                            }
                        }
                    }
                }
                None => {
                    let item = placement.item.clone();
                    if self.part_no_model_logged.insert(item.clone()) {
                        host.log(LogLevel::Warn, &format!("part {item}: no game model"));
                    }
                    let fallback_key = format!("{}:{}", placement.slot, item);
                    if self.attachment_fallback_logged.insert(fallback_key) {
                        host.log(
                            LogLevel::Info,
                            &format!(
                                "attach: fallback {} uses code shape {} for {item}",
                                placement.slot,
                                placement.kind.name()
                            ),
                        );
                    }
                }
            }
        }
        for entry in missing_nodes {
            let key = format!("{family}:{entry}");
            if self.missing_nodes.insert(key) {
                host.log(
                    LogLevel::Warn,
                    &format!(
                        "model: no attach node for {entry}; placed from the {family} bounding box edge"
                    ),
                );
            }
        }
        let modeled = placements
            .iter()
            .filter(|placement| placement.model_key.is_some())
            .count();
        let shapes = placements.len() - modeled;
        let plan = ModelSwap {
            override_glb,
            bounds: model.bounds,
            placements,
        };
        if self
            .swapped
            .as_ref()
            .map(|(id, old)| *id == weapon_id && *old == plan)
            .unwrap_or(false)
        {
            return;
        }
        match host.model_swap(weapon_id, &plan) {
            Ok(()) => {
                host.log(
                    LogLevel::Info,
                    &format!(
                        "model swap: weapon {weapon_id} fitted {} game model(s) and {} code shape fallback(s) to a {:.3} x {:.3} x {:.3} gun box{}",
                        modeled,
                        shapes,
                        plan.bounds.length(),
                        plan.bounds.height(),
                        plan.bounds.width(),
                        plan.override_glb
                            .as_ref()
                            .map(|path| format!(" (override {})", path.display()))
                            .unwrap_or_default()
                    ),
                );
                self.sync_parts(host, weapon_id, &plan.placements);
                self.swapped = Some((weapon_id, plan));
                self.parts_dirty = true;
            }
            Err(UNSUPPORTED) => {
                self.model_unsupported = true;
                host.log(
                    LogLevel::Warn,
                    "gun model swap hook not verified; model swap off, game keeps running",
                );
            }
            Err(code) => {
                if !self.model_warned {
                    self.model_warned = true;
                    host.log(
                        LogLevel::Warn,
                        &format!("model swap failed (code {code}); game keeps running"),
                    );
                }
            }
        }
    }

    fn note_attach_missing(&mut self, host: &mut dyn Host, call: &'static str) {
        if self.attach_missing.insert(call) {
            host.log(
                LogLevel::Warn,
                &format!(
                    "attach: missing {call}; attachment objects off, game keeps running"
                ),
            );
        }
    }

    fn note_attach_error(&mut self, host: &mut dyn Host, slot: &str, error: AttachError) {
        match error {
            AttachError::Missing(call) => {
                self.note_attach_missing(host, call);
                self.attach_disabled = true;
            }
            AttachError::HandleOff => {
                if !self.handle_off_logged {
                    self.handle_off_logged = true;
                    host.log(
                        LogLevel::Warn,
                        "handle: path off; attachment objects off, game keeps running",
                    );
                }
                self.attach_disabled = true;
            }
            AttachError::Code(code) => {
                let detail = code.to_string();
                if self.attach_warned.allow(slot, &detail) {
                    host.log(
                        LogLevel::Warn,
                        &format!("attach: {slot} failed (code {code}); game keeps running"),
                    );
                }
            }
        }
    }

    fn drain_handle_message(&mut self, host: &mut dyn Host) {
        if let Some(line) = host.take_handle_message() {
            if !self.handle_pool_logged {
                self.handle_pool_logged = true;
                host.log(LogLevel::Info, &line);
            }
        }
    }

    fn note_matrix(&mut self, host: &mut dyn Host, pose: &GunPose) -> bool {
        let ok = attach::pose_is_sane(pose);
        if !self.matrix_logged {
            self.matrix_logged = true;
            host.log(
                if ok {
                    LogLevel::Info
                } else {
                    LogLevel::Warn
                },
                &format!(
                    "attach: matrix {} right [{:.3}, {:.3}, {:.3}] forward [{:.3}, {:.3}, {:.3}] up [{:.3}, {:.3}, {:.3}] position [{:.3}, {:.3}, {:.3}]",
                    if ok { "ok" } else { "odd" },
                    pose.right[0],
                    pose.right[1],
                    pose.right[2],
                    pose.forward[0],
                    pose.forward[1],
                    pose.forward[2],
                    pose.up[0],
                    pose.up[1],
                    pose.up[2],
                    pose.position[0],
                    pose.position[1],
                    pose.position[2]
                ),
            );
        }
        ok
    }

    fn sync_parts(
        &mut self,
        host: &mut dyn Host,
        weapon_id: u32,
        placements: &[shape::PartPlacement],
    ) -> bool {
        if !settings::spawn_parts() || self.attach_disabled {
            return false;
        }
        self.retry_orphans(host);
        if !self.orphan_objects.is_empty() {
            return false;
        }
        let mut complete = true;
        let desired: BTreeMap<String, &shape::PartPlacement> = placements
            .iter()
            .map(|part| (part.slot.clone(), part))
            .collect();
        let unwanted: Vec<String> = self
            .parts
            .iter()
            .filter(|(slot, part)| match desired.get(*slot) {
                Some(next) => {
                    next.item != part.item
                        || next.model_key != part.placement.model_key
                        || next.model_name != part.placement.model_name
                        || next.recipe != part.placement.recipe
                }
                None => true,
            })
            .map(|(slot, _)| slot.clone())
            .collect();
        for slot in unwanted {
            self.free_part(host, &slot);
        }
        let fallback_key = if placements
            .iter()
            .any(|placement| placement.model_key.is_none())
        {
            self.keys
                .stand_in_model
                .or_else(|| host.gun_model_key(weapon_id))
        } else {
            None
        };
        for placement in placements {
            if self.attach_disabled {
                complete = false;
                break;
            }
            if self.parts.contains_key(&placement.slot) {
                continue;
            }
            let pieces: Vec<AttachedPiece> =
                if !placement.recipe.is_empty() {
                    if placement.recipe.len() > model_key::MAX_RECIPE_MODELS {
                        if self.attach_warned.allow(&placement.slot, "recipe-cap") {
                            host.log(
                                LogLevel::Warn,
                                &format!(
                                    "attach: {} recipe has {} models; limit is {}; skipped",
                                    placement.slot,
                                    placement.recipe.len(),
                                    model_key::MAX_RECIPE_MODELS
                                ),
                            );
                        }
                        complete = false;
                        continue;
                    }
                    placement
                        .recipe
                        .iter()
                        .map(|piece| {
                            (
                                piece.key,
                                Some(piece.name.clone()),
                                piece.local_origin,
                                piece.rotation,
                                piece.scale,
                                piece.tint,
                            )
                        })
                        .collect()
                } else {
                    let model_key = match placement.model_key.or(fallback_key) {
                        Some(key) => key,
                        None => {
                            if self.attach_warned.allow("attach", "model-key") {
                                host.log(
                                    LogLevel::Warn,
                                    "attach: no stand-in model key available; part objects skipped",
                                );
                            }
                            complete = false;
                            continue;
                        }
                    };
                    vec![(
                        model_key,
                        placement.model_name.clone(),
                        placement.local_origin,
                        placement.rotation,
                        placement.scale,
                        model_key::default_tint(),
                    )]
                };
            let pose = match host.gun_pose(&placement.slot) {
                Ok(pose) => pose,
                Err(error) => {
                    self.drain_handle_message(host);
                    self.note_attach_error(host, &placement.slot, error);
                    complete = false;
                    continue;
                }
            };
            self.drain_handle_message(host);
            if !self.note_matrix(host, &pose) {
                complete = false;
                continue;
            }
            let mut spawned = Vec::new();
            let mut spawn_error: Option<AttachError> = None;
            for (piece_key, _piece_name, local_origin, rotation, scale, tint) in &pieces {
                let part_pose =
                    attach::place_local_on_bone(&pose, *local_origin, *rotation, *scale);
                match host.attach_spawn(&placement.slot, *piece_key, &part_pose) {
                    Ok(object) if object < 0x1_0000 => {
                        // A null or tiny handle is not a game object. The host
                        // reported success, but never track or free this value.
                        spawn_error = Some(AttachError::Code(5));
                        break;
                    }
                    Ok(object) => {
                        self.live_objects += 1;
                        self.objects_spawned += 1;
                        if *tint != model_key::default_tint() {
                            host.attach_tint(object, *tint);
                        }
                        spawned.push(SpawnedModel {
                            object,
                            local_origin: *local_origin,
                            rotation: *rotation,
                            scale: *scale,
                        });
                    }
                    Err(error) => {
                        spawn_error = Some(error);
                        break;
                    }
                }
            }
            if let Some(error) = spawn_error {
                // A failed recipe spawn must leave no earlier model behind.
                for model in spawned {
                    match host.attach_free(model.object) {
                        Ok(()) => {
                            self.live_objects = self.live_objects.saturating_sub(1);
                            self.objects_freed += 1;
                        }
                        Err(free_error) => {
                            self.remember_orphan(model.object);
                            self.note_attach_error(host, &placement.slot, free_error);
                        }
                    }
                }
                self.note_attach_error(host, &placement.slot, error);
                complete = false;
                continue;
            }
            let first_key = pieces[0].0;
            let first_name = pieces[0].1.clone();
            self.parts.insert(
                placement.slot.clone(),
                SpawnedPart {
                    item: placement.item.clone(),
                    objects: spawned,
                    placement: placement.clone(),
                    last_pose: None,
                },
            );
            let log_detail = format!("{first_key}:{}", placement.recipe.len());
            if self.attach_logged.allow(&placement.slot, &log_detail) {
                let base = match &first_name {
                    Some(name) => format!(
                        "attach: spawned {} model 0x{first_key:016X} ({name}) final scale {}",
                        placement.slot,
                        selfcheck::fmt3(placement.scale)
                    ),
                    None => format!(
                        "attach: spawned {} model 0x{first_key:016X} final scale {}",
                        placement.slot,
                        selfcheck::fmt3(placement.scale)
                    ),
                };
                let line = if placement.recipe.len() > 1 {
                    format!(
                        "{base} recipe {} models: {}",
                        placement.recipe.len(),
                        placement
                            .recipe
                            .iter()
                            .map(|piece| format!("{} 0x{:016X}", piece.name, piece.key))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                } else {
                    base
                };
                host.log(LogLevel::Info, &line);
            }
        }
        if self.attach_disabled {
            // A missing call or path-off error turns the attach path off for
            // the rest of the session. Free every part and beam already
            // spawned so no live object stays frozen in the world.
            self.free_all_parts(host);
            complete = false;
        }
        complete
    }

    /// Move spawned parts only when their slot bone pose changed. The steady
    /// state allocates nothing: no slot list, no part clone and no string.
    fn follow_parts(&mut self, host: &mut dyn Host) {
        if self.attach_disabled || self.parts.is_empty() {
            return;
        }
        let mut first_pose: Option<GunPose> = None;
        let mut errors: Vec<(String, AttachError)> = Vec::new();
        for (slot, part) in self.parts.iter_mut() {
            if self.attach_disabled {
                break;
            }
            match host.gun_pose(slot) {
                Ok(pose) => {
                    if first_pose.is_none() {
                        first_pose = Some(pose);
                    }
                    if !attach::pose_is_sane(&pose) || part.last_pose == Some(pose) {
                        continue;
                    }
                    let mut all_ok = true;
                    for model in &part.objects {
                        let part_pose = attach::place_local_on_bone(
                            &pose,
                            model.local_origin,
                            model.rotation,
                            model.scale,
                        );
                        if let Err(error) = host.attach_update(model.object, &part_pose) {
                            all_ok = false;
                            errors.push((slot.clone(), error));
                        }
                    }
                    if all_ok {
                        part.last_pose = Some(pose);
                    }
                }
                Err(error) => errors.push((slot.clone(), error)),
            }
        }
        self.drain_handle_message(host);
        if let Some(pose) = first_pose {
            self.note_matrix(host, &pose);
        }
        for (slot, error) in errors {
            self.note_attach_error(host, &slot, error);
        }
        if self.attach_disabled && !self.parts.is_empty() {
            self.free_all_parts(host);
        }
    }

    fn free_part(&mut self, host: &mut dyn Host, slot: &str) {
        let Some(part) = self.parts.remove(slot) else {
            return;
        };
        let count = part.objects.len();
        let mut all_ok = true;
        for model in part.objects {
            match host.attach_free(model.object) {
                Ok(()) => {
                    self.live_objects = self.live_objects.saturating_sub(1);
                    self.objects_freed += 1;
                }
                Err(error) => {
                    all_ok = false;
                    self.remember_orphan(model.object);
                    self.note_attach_error(host, slot, error);
                }
            }
        }
        if all_ok {
            host.log(
                LogLevel::Debug,
                &format!("attach: freed {slot} ({count} model(s))"),
            );
        }
    }

    fn remember_orphan(&mut self, object: usize) {
        if self.orphan_objects.len() < MAX_ORPHAN_OBJECTS {
            self.orphan_objects.push(object);
        }
    }

    /// Retry any object whose free failed earlier. A later successful free
    /// decrements the live count, so unequip returns tracked counts to zero
    /// once the host recovers, without waiting for shutdown.
    fn retry_orphans(&mut self, host: &mut dyn Host) {
        let orphans = std::mem::take(&mut self.orphan_objects);
        for object in orphans {
            match catch_unwind(AssertUnwindSafe(|| host.attach_free(object))) {
                Ok(Ok(())) => {
                    self.live_objects = self.live_objects.saturating_sub(1);
                    self.objects_freed += 1;
                }
                _ => self.remember_orphan(object),
            }
        }
    }

    fn free_beam(&mut self, host: &mut dyn Host, spec_index: usize) {
        let Some(position) = self.beams.iter().position(|beam| beam.spec_index == spec_index) else {
            return;
        };
        let beam = self.beams.remove(position);
        let spec = &BEAMS[spec_index];
        for (label, object) in [(spec.beam_label, beam.beam), (spec.dot_label, beam.dot)] {
            match host.attach_free(object) {
                Ok(()) => {
                    self.live_objects = self.live_objects.saturating_sub(1);
                    self.objects_freed += 1;
                }
                Err(error) => {
                    self.remember_orphan(object);
                    self.note_attach_error(host, label, error);
                }
            }
        }
        host.log(
            LogLevel::Debug,
            &format!("{}: freed beam and dot", spec.name),
        );
    }

    fn free_beams(&mut self, host: &mut dyn Host) {
        if self.beams.is_empty() {
            return;
        }
        let beams = std::mem::take(&mut self.beams);
        for beam in beams {
            let spec = &BEAMS[beam.spec_index];
            for (label, object) in [(spec.beam_label, beam.beam), (spec.dot_label, beam.dot)] {
                match host.attach_free(object) {
                    Ok(()) => {
                        self.live_objects = self.live_objects.saturating_sub(1);
                        self.objects_freed += 1;
                    }
                    Err(error) => {
                        self.remember_orphan(object);
                        self.note_attach_error(host, label, error);
                    }
                }
            }
            host.log(
                LogLevel::Debug,
                &format!("{}: freed beam and dot", spec.name),
            );
        }
    }

    fn sync_beams(&mut self, host: &mut dyn Host) {
        if !settings::spawn_parts() || self.attach_disabled || !self.effects_active() {
            self.free_beams(host);
            return;
        }
        for (spec_index, spec) in BEAMS.iter().enumerate() {
            let fitted = self.swapped.as_ref().and_then(|(_, plan)| {
                plan.placements.iter().find(|part| {
                    part.slot == spec.slot && !is_stock_item(&part.item)
                })
            });
            let Some(placement) = fitted else {
                if self.beams.iter().any(|beam| beam.spec_index == spec_index) {
                    self.free_beam(host, spec_index);
                    host.log(LogLevel::Info, spec.off_log);
                }
                continue;
            };
            if self.beams.iter().any(|beam| beam.spec_index == spec_index) {
                continue;
            }
            let anchor = placement.anchor;
            let item = placement.item.clone();
            self.retry_orphans(host);
            if !self.orphan_objects.is_empty() {
                return;
            }
            if host.now_ms() < self.next_beam_ms {
                return;
            }
            let gun = match host.gun_aim_pose() {
                Ok(pose) if attach::pose_is_sane(&pose) => pose,
                Ok(_) => return,
                Err(error) => {
                    self.note_attach_error(host, spec.slot, error);
                    self.next_beam_ms = host.now_ms().saturating_add(LASER_RETRY_MS);
                    return;
                }
            };
            let beam_key = model_key::model_key64(spec.beam_model);
            let dot_key = model_key::model_key64(spec.dot_model);
            let (beam_dims, beam_center) =
                laser_model_extents(host, beam_key, spec.beam_fallback);
            let (dot_dims, dot_center) = laser_model_extents(host, dot_key, spec.dot_fallback);
            let start = laser_start(&gun, anchor, spec.anchor_forward);
            let dir = laser_direction(&gun);
            let beam_scale = laser_fit_scale(
                beam_dims,
                [spec.fixed_range, spec.beam_thickness, spec.beam_thickness],
            );
            let beam_pose = laser_pose(
                &gun,
                laser_add(start, dir, spec.fixed_range * 0.5),
                beam_scale,
                beam_center,
            );
            let dot_scale = laser_fit_scale(
                dot_dims,
                [spec.dot_diameter, spec.dot_diameter, spec.dot_diameter],
            );
            let dot_pose = laser_pose(
                &gun,
                laser_add(start, dir, spec.fixed_range),
                dot_scale,
                dot_center,
            );
            let beam = match host.attach_spawn(spec.beam_label, beam_key, &beam_pose) {
                Ok(object) if object < 0x1_0000 => {
                    self.note_attach_error(host, spec.beam_label, AttachError::Code(5));
                    self.next_beam_ms = host.now_ms().saturating_add(LASER_RETRY_MS);
                    return;
                }
                Ok(object) => {
                    self.live_objects += 1;
                    self.objects_spawned += 1;
                    object
                }
                Err(error) => {
                    self.note_attach_error(host, spec.beam_label, error);
                    self.next_beam_ms = host.now_ms().saturating_add(LASER_RETRY_MS);
                    return;
                }
            };
            let dot = match host.attach_spawn(spec.dot_label, dot_key, &dot_pose) {
                Ok(object) if object >= 0x1_0000 => object,
                Ok(_) => {
                    match host.attach_free(beam) {
                        Ok(()) => {
                            self.live_objects = self.live_objects.saturating_sub(1);
                            self.objects_freed += 1;
                        }
                        Err(_) => self.remember_orphan(beam),
                    }
                    self.note_attach_error(host, spec.dot_label, AttachError::Code(5));
                    self.next_beam_ms = host.now_ms().saturating_add(LASER_RETRY_MS);
                    return;
                }
                Err(error) => {
                    match host.attach_free(beam) {
                        Ok(()) => {
                            self.live_objects = self.live_objects.saturating_sub(1);
                            self.objects_freed += 1;
                        }
                        Err(_) => self.remember_orphan(beam),
                    }
                    self.note_attach_error(host, spec.dot_label, error);
                    self.next_beam_ms = host.now_ms().saturating_add(LASER_RETRY_MS);
                    return;
                }
            };
            self.live_objects += 1;
            self.objects_spawned += 1;
            self.beams.push(LaserFx {
                spec_index,
                beam,
                dot,
                beam_dims,
                beam_center,
                dot_dims,
                dot_center,
                last_beam_pose: Some(beam_pose),
                last_dot_pose: Some(dot_pose),
                last_ray_ms: None,
                last_ray_start: [0.0; 3],
                last_ray_dir: [0.0; 3],
                hit: None,
                probe_off: false,
                probe_warned: false,
            });
            host.log(
                LogLevel::Info,
                &format!(
                    "{}: beam 0x{beam_key:016X} and dot 0x{dot_key:016X} spawned for {item} (fixed {:.0} m until ray hits)",
                    spec.name, spec.fixed_range
                ),
            );
        }
    }

    fn follow_beams(&mut self, host: &mut dyn Host) {
        if self.attach_disabled || self.beams.is_empty() {
            return;
        }
        let mut beams = std::mem::take(&mut self.beams);
        let mut errors: Vec<(&'static str, AttachError)> = Vec::new();
        for laser in beams.iter_mut() {
            let spec = &BEAMS[laser.spec_index];
            let anchor = self.swapped.as_ref().and_then(|(_, plan)| {
                plan.placements
                    .iter()
                    .find(|part| part.slot == spec.slot && !is_stock_item(&part.item))
                    .map(|part| part.anchor)
            });
            let Some(anchor) = anchor else {
                continue;
            };
            let gun = match host.gun_aim_pose() {
                Ok(pose) if attach::pose_is_sane(&pose) => pose,
                Ok(_) => continue,
                Err(error) => {
                    self.note_attach_error(host, spec.slot, error);
                    continue;
                }
            };
            let start = laser_start(&gun, anchor, spec.anchor_forward);
            let dir = laser_direction(&gun);
            let now = host.now_ms();
            let moved = laser.last_ray_ms.is_none()
                || laser_dist2(start, laser.last_ray_start) > 0.000_004
                || laser_dist2(dir, laser.last_ray_dir) > 0.000_001;
            let due = laser
                .last_ray_ms
                .map(|at| now.saturating_sub(at) >= LASER_RAY_INTERVAL_MS)
                .unwrap_or(true);
            if !laser.probe_off && (moved || due) {
                laser.last_ray_ms = Some(now);
                laser.last_ray_start = start;
                laser.last_ray_dir = dir;
                let end = laser_add(start, dir, spec.max_range);
                match host.laser_raycast(start, end) {
                    Ok(hit) => {
                        laser.hit = hit.filter(|point| point.iter().all(|v| v.is_finite()));
                    }
                    Err(error) => {
                        laser.hit = None;
                        if matches!(
                            error,
                            AttachError::Missing(_) | AttachError::HandleOff
                        ) {
                            laser.probe_off = true;
                        }
                        if !laser.probe_warned {
                            laser.probe_warned = true;
                            host.log(
                                LogLevel::Warn,
                                &format!(
                                    "{}: raycast unavailable ({:?}); beam and dot use fixed {:.0} m",
                                    spec.name, error, spec.fixed_range
                                ),
                            );
                        }
                    }
                }
            }
            let length = match laser.hit {
                Some(point) => {
                    let rel = [
                        point[0] - start[0],
                        point[1] - start[1],
                        point[2] - start[2],
                    ];
                    let along = rel[0] * dir[0] + rel[1] * dir[1] + rel[2] * dir[2];
                    if along.is_finite() && along > 0.05 {
                        along.clamp(spec.min_length, spec.max_range)
                    } else {
                        spec.fixed_range
                    }
                }
                None => spec.fixed_range,
            };
            let beam_scale = laser_fit_scale(
                laser.beam_dims,
                [length, spec.beam_thickness, spec.beam_thickness],
            );
            let beam_pose = laser_pose(
                &gun,
                laser_add(start, dir, length * 0.5),
                beam_scale,
                laser.beam_center,
            );
            let dot_scale = laser_fit_scale(
                laser.dot_dims,
                [spec.dot_diameter, spec.dot_diameter, spec.dot_diameter],
            );
            let dot_pose = laser_pose(
                &gun,
                laser_add(start, dir, length),
                dot_scale,
                laser.dot_center,
            );
            if laser.last_beam_pose != Some(beam_pose) {
                match host.attach_update(laser.beam, &beam_pose) {
                    Ok(()) => laser.last_beam_pose = Some(beam_pose),
                    Err(error) => errors.push((spec.beam_label, error)),
                }
            }
            if laser.last_dot_pose != Some(dot_pose) {
                match host.attach_update(laser.dot, &dot_pose) {
                    Ok(()) => laser.last_dot_pose = Some(dot_pose),
                    Err(error) => errors.push((spec.dot_label, error)),
                }
            }
        }
        self.beams = beams;
        self.drain_handle_message(host);
        for (slot, error) in errors {
            self.note_attach_error(host, slot, error);
        }
    }

    fn free_all_parts(&mut self, host: &mut dyn Host) {
        self.free_beams(host);
        let slots: Vec<String> = self.parts.keys().cloned().collect();
        for slot in slots {
            self.free_part(host, &slot);
        }
        self.retry_orphans(host);
        self.parts_dirty = true;
    }

    /// Resolve the held gun once per gun change. A config `gun = "<id>"` line
    /// wins as an override; otherwise the game name, exact hash or a unique
    /// model key chooses the gun id. No match leaves the recipe fallback on.
    fn resolve_gun(&mut self, host: &mut dyn Host) {
        if !host.has_weapon_hook() {
            let Some(loaded) = self.loadout.clone() else {
                return;
            };
            let Some(override_id) = loaded.config.gun.clone() else {
                return;
            };
            if self.gun_identity_seen.is_some()
                && self.resolved_gun_id.as_deref() == Some(override_id.as_str())
            {
                return;
            }
            let display = gun_name_for_id(&override_id)
                .map(str::to_string)
                .unwrap_or_else(|| override_id.clone());
            let host_family = host.weapon_family();
            let info = self.held_gun_info_for(
                &loaded,
                &display,
                Some(override_id.as_str()),
                host_family,
            );
            let previous = self.held_gun.clone();
            let changed = previous.as_ref() != Some(&info);
            if changed && previous.is_some() {
                self.stop_mod_sound(host);
            }
            self.last_known_gun = Some(info.clone());
            self.held_gun = Some(info);
            self.sound_weapon_id = None;
            self.gun_lost = false;
            if changed || self.resolved_gun_id.as_deref() != Some(override_id.as_str()) {
                self.sound_dirty = true;
            }
            self.resolved_gun_id = Some(override_id);
            self.gun_identity_seen = Some((0, None, None));
            self.update_gun_allowed(host, &display);
            return;
        }
        let Some(loaded) = self.loadout.clone() else {
            return;
        };
        let state = match host.weapon_read() {
            Ok(Some(state)) if state.flags & WEAPON_EQUIPPED != 0 && state.weapon_id != 0 => state,
            _ => {
                self.mark_gun_missing(host);
                self.resolved_gun_id = loaded.config.gun.clone();
                return;
            }
        };
        let weapon_id = state.weapon_id;
        let previous_info = self.held_gun.clone();
        let previous_weapon = self.sound_weapon_id;
        let was_lost = self.gun_lost;
        let had_previous = previous_info.is_some() || previous_weapon.is_some();
        if let Some(override_id) = loaded.config.gun.clone() {
            let display = gun_name_for_id(&override_id)
                .map(str::to_string)
                .unwrap_or_else(|| override_id.clone());
            let host_family = host.weapon_family();
            let info = self.held_gun_info_for(
                &loaded,
                &display,
                Some(override_id.as_str()),
                host_family,
            );
            let changed = previous_info.as_ref() != Some(&info)
                || previous_weapon.is_some_and(|id| id != weapon_id);
            if changed && had_previous {
                self.stop_mod_sound(host);
            }
            self.last_known_gun = Some(info.clone());
            self.held_gun = Some(info);
            self.sound_weapon_id = Some(weapon_id);
            self.gun_lost = false;
            if changed || was_lost || self.resolved_gun_id.as_deref() != Some(override_id.as_str())
            {
                self.sound_dirty = true;
            }
            self.resolved_gun_id = Some(override_id);
            self.gun_identity_seen = Some((weapon_id, None, None));
            self.update_gun_allowed(host, &display);
            return;
        }
        let mut game_name = host.gun_name(weapon_id);
        if game_name.is_none() {
            // A host that exposes only one current name through the legacy
            // gun_names list still gets name matching; full game lists are
            // the catalogue and are not treated as the held gun.
            if let Some(names) = host.gun_names() {
                if names.len() == 1 && !names[0].trim().is_empty() {
                    game_name = Some(names[0].clone());
                }
            }
        }
        let model_key = host.gun_model_key(weapon_id);
        let identity = (weapon_id, game_name.clone(), model_key);
        if self.gun_identity_seen.as_ref() == Some(&identity) {
            return;
        }
        self.gun_identity_seen = Some(identity);
        match match_gun_identity(
            game_name.as_deref(),
            model_key,
            Some(weapon_id),
            &loaded.config.gun_ids,
        ) {
            Some(gun_id) => {
                let display = game_name
                    .clone()
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| {
                        gun_name_for_id(&gun_id)
                            .unwrap_or(gun_id.as_str())
                            .to_string()
                    });
                let host_family = host.weapon_family();
                let info = self.held_gun_info_for(
                    &loaded,
                    &display,
                    Some(gun_id.as_str()),
                    host_family,
                );
                let changed = previous_info.as_ref() != Some(&info)
                    || previous_weapon.is_some_and(|id| id != weapon_id);
                if changed && had_previous {
                    self.stop_mod_sound(host);
                }
                self.last_known_gun = Some(info.clone());
                self.held_gun = Some(info);
                self.sound_weapon_id = Some(weapon_id);
                self.gun_lost = false;
                if changed || was_lost {
                    self.sound_dirty = true;
                }
                host.log(
                    LogLevel::Info,
                    &format!("sound clip: matched {display} -> {gun_id}"),
                );
                self.update_gun_allowed(host, &display);
                if self.resolved_gun_id.as_deref() != Some(gun_id.as_str()) {
                    self.resolved_gun_id = Some(gun_id);
                    self.sound_dirty = true;
                }
            }
            None => {
                let display = game_name
                    .filter(|name| !name.trim().is_empty())
                    .or_else(|| model_key.map(|key| format!("0x{key:016X}")))
                    .unwrap_or_else(|| format!("weapon {weapon_id}"));
                host.log(
                    LogLevel::Info,
                    &format!("sound clip: no gun match for \"{display}\", using recipes"),
                );
                let host_family = host.weapon_family();
                let new_held = host_family
                    .filter(|family| !family.trim().is_empty())
                    .map(|family| {
                        let info = self.held_gun_info_for(&loaded, &display, None, Some(family));
                        self.last_known_gun = Some(info.clone());
                        info
                    });
                let changed = previous_info.as_ref() != new_held.as_ref()
                    || previous_weapon.is_some_and(|id| id != weapon_id);
                if changed && had_previous {
                    self.stop_mod_sound(host);
                }
                self.held_gun = new_held;
                self.sound_weapon_id = Some(weapon_id);
                self.gun_lost = false;
                if changed || was_lost {
                    self.sound_dirty = true;
                }
                self.update_gun_allowed(host, &display);
                if self.resolved_gun_id.is_some() {
                    self.resolved_gun_id = None;
                    self.sound_dirty = true;
                }
            }
        }
    }

    /// Resolve the fitted part's shot and reload clips once, when the gun,
    /// loadout or sound switch changes. Preload the clips before the first
    /// shot tick so a newly fitted part never reads a WAV inside the firing
    /// tick. This is the only place that builds the selection and path list;
    /// steady shot and reload ticks just index it.
    fn prepare_sounds(&mut self, host: &mut dyn Host) {
        self.sound_dirty = false;
        if !self.effects_active()
            || self.sound_unsupported
            || self.gun_lost
            || !settings::sounds()
            || !host.has_sound_hook()
        {
            self.prepared_sounds = None;
            return;
        }
        let Some(loaded) = self.loadout.clone() else {
            self.prepared_sounds = None;
            return;
        };
        let items = if self.held_gun.is_none() && self.sound_weapon_id.is_some() {
            // A held gun with no match or family uses the config-family
            // fallback, never the previous gun's last-known fit.
            filter_for_family(&loaded.config.items, &loaded.config.family).0
        } else {
            self.held_fit_items(&loaded, &loaded.config.items)
        };
        if items.is_empty() {
            self.prepared_sounds = None;
            return;
        }
        self.ensure_sounds(host);
        let Some(sounds) = self.sounds.clone() else {
            self.prepared_sounds = None;
            return;
        };
        let gun_id = self.resolved_gun_id.as_deref();
        let shot = shot_spec_for_items(&items).and_then(|spec| {
            let (path, source) = match gun_id.and_then(|id| {
                spec.clip_variant
                    .and_then(|name| sounds.clip_variant(id, name))
            }) {
                Some(path) => (path, "clip"),
                None => (sounds.shot_paths(spec.case_id).into_iter().next()?, "recipe"),
            };
            Some(PreparedClip {
                path: std::path::absolute(&path).unwrap_or(path),
                case_id: spec.case_id,
                source,
            })
        });
        let reload = reload_spec_for_items(&items).and_then(|spec| {
            let (path, source) = match gun_id.and_then(|id| {
                spec.clip_variant
                    .and_then(|name| sounds.clip_variant(id, name))
            }) {
                Some(path) => (path, "clip"),
                None => (
                    sounds.reload_paths_for(Some(spec.case_id)).into_iter().next()?,
                    "recipe",
                ),
            };
            Some(PreparedClip {
                path: std::path::absolute(&path).unwrap_or(path),
                case_id: spec.case_id,
                source,
            })
        });
        let mut prepared = PreparedSounds { shot, reload };
        let mut preload_count = 0usize;
        let mut summary: Vec<String> = Vec::new();
        for (label, is_shot) in [("shot", true), ("reload", false)] {
            let mut clear = false;
            {
                let clip_opt = if is_shot {
                    prepared.shot.as_mut()
                } else {
                    prepared.reload.as_mut()
                };
                let Some(clip) = clip_opt else {
                    continue;
                };
                let mut kept = preload_clip_paths(
                    host,
                    label,
                    vec![clip.path.clone()],
                    &mut self.sound_preload_warned,
                    &mut preload_count,
                );
                if kept.is_empty() && clip.source == "clip" {
                    let fallback = if is_shot {
                        sounds.shot_paths(clip.case_id).into_iter().next()
                    } else {
                        sounds.reload_paths_for(Some(clip.case_id)).into_iter().next()
                    }
                    .map(|path| std::path::absolute(&path).unwrap_or(path));
                    if let Some(fallback) = fallback {
                        kept = preload_clip_paths(
                            host,
                            label,
                            vec![fallback],
                            &mut self.sound_preload_warned,
                            &mut preload_count,
                        );
                        if !kept.is_empty() {
                            clip.source = "recipe";
                        }
                    }
                }
                if let Some(path) = kept.into_iter().next() {
                    clip.path = path;
                    let name = clip
                        .path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("clip")
                        .to_string();
                    summary.push(format!(
                        "{label} {} ({}) {name}",
                        clip.case_id, clip.source
                    ));
                } else {
                    clear = true;
                }
            }
            if clear {
                if is_shot {
                    prepared.shot = None;
                } else {
                    prepared.reload = None;
                }
            }
        }
        log_sound_cache_events(host);
        if !summary.is_empty() {
            host.log(
                LogLevel::Info,
                &format!(
                    "sound preload: preloaded {preload_count} clip(s) for fitted parts: {}",
                    summary.join("; ")
                ),
            );
        }
        self.prepared_sounds = Some(prepared);
    }

    fn play_shot(&mut self, host: &mut dyn Host) {
        if !host.has_sound_hook()
            || self.sound_unsupported
            || self.gun_lost
            || !settings::sounds()
            || !self.effects_active()
        {
            return;
        }
        if !host.weapon_present() {
            self.mark_gun_missing(host);
            return;
        }
        let Some(clip) = self.prepared_sounds.as_ref().and_then(|p| p.shot.as_ref()) else {
            return;
        };
        let result = host.sound_play(&clip.path, SoundChannel::Shot, 1.0);
        match result {
            Ok(()) => {
                self.sound_playing = true;
            }
            Err(UNSUPPORTED) => {
                self.sound_playing = false;
                self.sound_unsupported = true;
                host.log(
                    LogLevel::Warn,
                    "sound playback unsupported; sounds off, game keeps running",
                );
            }
            Err(code) => {
                self.sound_playing = false;
                if code == -1 {
                    self.sound_dirty = true;
                    self.prepared_sounds = None;
                }
                if !self.sound_warned {
                    self.sound_warned = true;
                    host.log(
                        LogLevel::Warn,
                        &format!("shot sound failed (code {code}); game keeps running"),
                    );
                }
            }
        }
        log_sound_cache_events(host);
    }

    fn play_reload(&mut self, host: &mut dyn Host) {
        if !host.has_sound_hook()
            || self.sound_unsupported
            || self.gun_lost
            || !settings::sounds()
            || !self.effects_active()
        {
            return;
        }
        if !host.weapon_present() {
            self.mark_gun_missing(host);
            return;
        }
        // A reload replaces any mod shot sound still playing, and with no mod
        // reload clip it must still stop the shot so the stock reload is clear.
        self.stop_mod_sound(host);
        let Some(clip) = self
            .prepared_sounds
            .as_ref()
            .and_then(|p| p.reload.as_ref())
        else {
            return;
        };
        let result = host.sound_play(&clip.path, SoundChannel::Reload, 1.0);
        match result {
            Ok(()) => {
                self.sound_playing = true;
            }
            Err(UNSUPPORTED) => {
                self.sound_playing = false;
                self.sound_unsupported = true;
                host.log(
                    LogLevel::Warn,
                    "sound playback unsupported; sounds off, game keeps running",
                );
            }
            Err(code) => {
                self.sound_playing = false;
                if code == -1 {
                    self.sound_dirty = true;
                    self.prepared_sounds = None;
                }
                if !self.sound_warned {
                    self.sound_warned = true;
                    host.log(
                        LogLevel::Warn,
                        &format!("reload sound failed (code {code}); game keeps running"),
                    );
                }
            }
        }
        log_sound_cache_events(host);
    }

    fn selfcheck_sound_path(
        &self,
        items: &BTreeMap<String, String>,
    ) -> Option<(PathBuf, &'static str, String)> {
        let spec = shot_spec_for_items(items)?;
        let sounds = self.sounds.as_ref()?;
        let clip = self.resolved_gun_id.as_deref().and_then(|id| {
            spec.clip_variant
                .and_then(|name| sounds.clip_variant(id, name))
        });
        let (path, source) = match clip {
            Some(path) => (path, "clip"),
            None => (sounds.shot_path(spec.case_id, 1)?, "recipe"),
        };
        Some((path, source, spec.case_id.to_string()))
    }

    fn start_selfcheck(&mut self, host: &mut dyn Host) {
        if self.selfcheck.is_some() {
            return;
        }
        let path = selfcheck::log_path(self.root.as_deref());
        let mut log = match SelfCheckLog::create(path) {
            Ok(log) => log,
            Err(why) => {
                host.log(
                    LogLevel::Warn,
                    &format!("self-check: cannot open log file: {why}"),
                );
                return;
            }
        };
        self.ensure_sounds(host);
        let now = host.now_ms();
        let game_build = host.game_build();
        let mod_version = env!("CARGO_PKG_VERSION").to_string();
        self.resolve_gun(host);
        let held_info = self.current_or_last_gun().map(|(info, _)| info.clone());
        let family = held_info
            .as_ref()
            .map(|info| info.family.clone())
            .or_else(|| host.weapon_family())
            .unwrap_or_else(|| {
                self.loadout
                    .as_ref()
                    .map(|loaded| loaded.config.family.clone())
                    .unwrap_or_else(|| "rifle".to_string())
            });
        let supported_slots = held_info
            .as_ref()
            .and_then(|info| info.supported_slots.clone());
        let all_parts: Vec<PartSpec> = selfcheck::parts()
            .into_iter()
            .filter(|part| {
                crate::config::slot_fits_gun(part.slot, &family, supported_slots.as_deref())
            })
            .collect();
        let planned_total = all_parts.len().min(selfcheck::MAX_PARTS);
        let planned_models: usize = all_parts
            .iter()
            .filter_map(|part| {
                model_key::resolve_attachment_choice_count(
                    part.slot,
                    part.id,
                    &self.game_models,
                    &self.attachment_table,
                )
            })
            .sum();

        let state = match host.weapon_read() {
            Ok(Some(state)) if state.flags & WEAPON_EQUIPPED != 0 && state.weapon_id != 0 => state,
            _ => {
                log.line("Bolt-On self-check");
                log.line(&format!("game build: {game_build}"));
                log.line(&format!("mod version: {mod_version}"));
                log.line("held gun: none (no equipped weapon or weapon read failed)");
                log.block(
                    1,
                    "summary",
                    &[
                        "self-check did not start: no held gun".to_string(),
                        format!("summary: 0 of {planned_total} parts spawned, 0 of {planned_models} recipe models spawned, 1 errors"),
                        "failures:".to_string(),
                        "- held gun unavailable".to_string(),
                    ],
                );
                return;
            }
        };
        let weapon_id = state.weapon_id;
        let gun_name = host
            .gun_name(weapon_id)
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| format!("weapon {weapon_id}"));
        let gun_key = host.gun_model_key(weapon_id);
        let model_opt = host
            .gun_model(weapon_id)
            .filter(|model| model.bounds.is_sane());
        let held_model_name = gun_key.and_then(|key| {
            self.game_models
                .iter()
                .find(|model| model.key == key)
                .map(|model| model.name.clone())
        });
        let Some(gun_model) = model_opt else {
            log.line("Bolt-On self-check");
            log.line(&format!("game build: {game_build}"));
            log.line(&format!("mod version: {mod_version}"));
            log.line(&format!(
                "held gun: {gun_name} (weapon id {weapon_id}) model key {}",
                key_text(gun_key)
            ));
            log.block(
                1,
                "summary",
                &[
                    "self-check did not start: held gun model box is unavailable".to_string(),
                    format!("summary: 0 of {planned_total} parts spawned, 0 of {planned_models} recipe models spawned, 1 errors"),
                    "failures:".to_string(),
                    "- LookupModelByKey gave no usable held gun box".to_string(),
                ],
            );
            return;
        };
        // Only close the editor and toast once the self-check really starts,
        // so a failed start (no gun or no box) leaves the open editor alone.
        let _ = catch_unwind(AssertUnwindSafe(editor_win::close));
        let _ = catch_unwind(AssertUnwindSafe(toast_win::close));
        let held = SelfCheckHeld {
            weapon_id,
            name: gun_name.clone(),
            family: family.clone(),
            model: gun_model.clone(),
        };
        let saved = SelfCheckSaved {
            loadout: self.loadout.clone(),
            active: self.active,
            spawn_parts_on: self.spawn_parts_on,
            set_index: self.set_index,
            resolved_gun_id: self.resolved_gun_id.clone(),
            gun_identity_seen: self.gun_identity_seen.clone(),
            applied_weapons: self.applied.iter().copied().collect(),
            attach_disabled: self.attach_disabled,
        };
        let saved_items = saved
            .loadout
            .as_ref()
            .map(|loaded| items_text(&self.held_fit_items(loaded, &loaded.config.items)))
            .unwrap_or_else(|| "none".to_string());
        let freed_normal: usize = self.parts.values().map(|part| part.objects.len()).sum();
        self.free_all_parts(host);
        let mut restored_weapons = 0usize;
        for weapon in saved.applied_weapons.clone() {
            if self.restore_weapon(host, weapon) {
                restored_weapons += 1;
            }
        }
        self.swapped = None;
        self.needs_apply = false;
        self.attach_disabled = false;
        self.gun_identity_seen = None;

        let mut parts = all_parts;
        let capped = parts.len().saturating_sub(selfcheck::MAX_PARTS);
        parts.truncate(selfcheck::MAX_PARTS);
        let total_parts = parts.len();
        let total_models: usize = parts
            .iter()
            .filter_map(|part| {
                model_key::resolve_attachment_choice_count(
                    part.slot,
                    part.id,
                    &self.game_models,
                    &self.attachment_table,
                )
            })
            .sum();
        let mut errors = 0usize;
        let mut failures = Vec::new();
        if capped > 0 {
            errors += 1;
            failures.push(format!(
                "part cap {} reached; {capped} part(s) not checked",
                selfcheck::MAX_PARTS
            ));
        }

        log.line("Bolt-On self-check");
        log.line(&format!("game build: {game_build}"));
        log.line(&format!("mod version: {mod_version}"));
        log.line(&format!(
            "held gun: {gun_name} (weapon id {weapon_id}) family {family} model key {} model name {} box {}",
            key_text(gun_key),
            held_model_name.as_deref().unwrap_or("unknown"),
            selfcheck::fmt_box(&gun_model.bounds)
        ));
        log.line(&format!(
            "limits: at most {} parts, at most {} ms, {} ms between steps",
            selfcheck::MAX_PARTS,
            selfcheck::MAX_TIME_MS,
            selfcheck::STEP_DELAY_MS
        ));
        let setup_lines = vec![
            format!(
                "saved loadout: active={} spawn_parts={} items={saved_items}",
                yes_no(saved.active),
                yes_no(saved.spawn_parts_on)
            ),
            format!("freed normal attachment objects: {freed_normal}"),
            format!(
                "restored weapon(s) to baseline: {} [{}]",
                restored_weapons,
                saved
                    .applied_weapons
                    .iter()
                    .map(|id| id.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            format!(
                "gun model key before: {} (read only; held gun model is not swapped by self-check)",
                key_text(gun_key)
            ),
            format!("gun box before: {}", selfcheck::fmt_box(&gun_model.bounds)),
            format!("part walk: {total_parts} non-stock parts, one at a time"),
        ];
        log.block(1, "setup", &setup_lines);

        let stage = if parts.is_empty() {
            SelfCheckStage::Restore
        } else {
            SelfCheckStage::NoAttachments
        };
        self.selfcheck = Some(SelfCheckRun {
            log,
            saved,
            held,
            parts,
            stage,
            started_ms: now,
            next_step_ms: now.saturating_add(selfcheck::STEP_DELAY_MS),
            step: 1,
            total_parts,
            parts_spawned: 0,
            total_models,
            models_spawned: 0,
            errors,
            failures,
            tracked_objects: Vec::new(),
            probe: None,
            stop_requested: false,
            stop_reason: None,
            gun_key_at_start: gun_key,
        });
    }

    fn tick_selfcheck(&mut self, host: &mut dyn Host) {
        let now = host.now_ms();
        let (due, stop, elapsed, stop_reason) = match self.selfcheck.as_ref() {
            Some(run) => (
                now >= run.next_step_ms,
                run.stop_requested,
                now.saturating_sub(run.started_ms),
                run.stop_reason.clone(),
            ),
            None => return,
        };
        if !due && !stop {
            return;
        }
        let mut run = match self.selfcheck.take() {
            Some(run) => run,
            None => return,
        };
        if stop || elapsed > selfcheck::MAX_TIME_MS {
            let reason = if elapsed > selfcheck::MAX_TIME_MS && !stop {
                let reason = format!("time cap {} ms reached", selfcheck::MAX_TIME_MS);
                SelfCheckRun::record_failure(&mut run, reason.clone());
                reason
            } else {
                stop_reason.unwrap_or_else(|| "stop requested".to_string())
            };
            self.finish_selfcheck(host, &mut run, Some(reason));
            return;
        }
        let stage = run.stage;
        let result = catch_unwind(AssertUnwindSafe(|| {
            self.execute_selfcheck_stage(host, &mut run, stage)
        }));
        match result {
            Ok(done) => {
                if !done {
                    run.next_step_ms = now.saturating_add(selfcheck::STEP_DELAY_MS);
                    self.selfcheck = Some(run);
                }
            }
            Err(_) => {
                SelfCheckRun::record_failure(
                    &mut run,
                    "internal error: self-check step panicked".to_string(),
                );
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    self.finish_selfcheck(host, &mut run, Some("internal error".to_string()));
                }));
            }
        }
    }

    fn execute_selfcheck_stage(
        &mut self,
        host: &mut dyn Host,
        run: &mut SelfCheckRun,
        stage: SelfCheckStage,
    ) -> bool {
        match stage {
            SelfCheckStage::NoAttachments => {
                run.step += 1;
                let before = key_text(run.gun_key_at_start);
                let current_key =
                    catch_unwind(AssertUnwindSafe(|| host.gun_model_key(run.held.weapon_id)))
                        .unwrap_or(None);
                let gun_ok = current_key == run.gun_key_at_start;
                let no_parts = self.parts.is_empty();
                let mut reasons = Vec::new();
                if !gun_ok {
                    reasons.push(format!(
                        "held gun model key changed from {before} to {}",
                        key_text(current_key)
                    ));
                }
                if !no_parts {
                    reasons.push(format!(
                        "{} attachment object(s) still present with no loadout",
                        self.parts
                            .values()
                            .map(|part| part.objects.len())
                            .sum::<usize>()
                    ));
                }
                let mut lines = vec![
                    format!(
                        "held gun: {} (weapon id {}) family {}",
                        run.held.name, run.held.weapon_id, run.held.family
                    ),
                    format!(
                        "held gun model key: before {before} now {} (untouched: {})",
                        key_text(current_key),
                        yes_no(gun_ok)
                    ),
                    format!(
                        "gun with no attachments: {} extra attachment object(s) present, 0 spawn calls made in this step",
                        self.parts
                            .values()
                            .map(|part| part.objects.len())
                            .sum::<usize>()
                    ),
                    "stock sound path: no mod sound call with no attachment".to_string(),
                ];
                if reasons.is_empty() {
                    lines.push("result: PASS".to_string());
                } else {
                    let reason = reasons.join("; ");
                    SelfCheckRun::record_failure(
                        run,
                        format!("basics no-attachment gun: {reason}"),
                    );
                    lines.push(format!("result: FAIL: {reason}"));
                }
                run.log.block(
                    run.step,
                    "basics: gun with no attachments and held gun model untouched",
                    &lines,
                );
                run.stage = SelfCheckStage::ProbeSpawn;
                false
            }
            SelfCheckStage::ProbeSpawn => {
                run.step += 1;
                let probe_part = run
                    .parts
                    .iter()
                    .copied()
                    .find(|part| crate::sound::part_changes_sound(part.id))
                    .unwrap_or(run.parts[0]);
                let mut lines = Vec::new();
                let mut reason: Option<String> = None;
                let mut probe = None;
                match self.prepare_selfcheck_part(host, &run.held, probe_part) {
                    Ok(prepared) => {
                        lines.extend(prepared.details.iter().cloned());
                        match self.spawn_selfcheck_object(
                            host,
                            probe_part.slot,
                            prepared.model_key,
                            &prepared.part_pose,
                        ) {
                            Ok(object) => {
                                run.tracked_objects.push(object);
                                let exists = object >= 0x1_0000;
                                let readback = self.read_selfcheck_pose(host, object);
                                let in_world = readback.is_some();
                                let final_position = readback
                                    .map(|pose| pose.position)
                                    .unwrap_or(prepared.part_pose.position);
                                lines.push(format!(
                                    "spawn: object 0x{object:X} exists={} in_world={} (spawn returned after CObjCreateSync and GameWorldAdd)",
                                    yes_no(exists),
                                    yes_no(in_world)
                                ));
                                lines.push(format!(
                                    "world position: {} (readback {})",
                                    selfcheck::fmt3(final_position),
                                    yes_no(in_world)
                                ));
                                if !exists || !in_world {
                                    let why = if !exists {
                                        "object handle is not a valid pointer".to_string()
                                    } else {
                                        "spawned object world matrix is not readable".to_string()
                                    };
                                    if let Err(error) =
                                        self.free_selfcheck_object(host, run, object)
                                    {
                                        lines.push(format!("free: failed: {error}"));
                                        reason = Some(format!("{why}; free failed: {error}"));
                                    } else {
                                        lines.push("free: ok".to_string());
                                        reason = Some(why);
                                    }
                                } else {
                                    probe = Some(SelfCheckProbe {
                                        object,
                                        part: probe_part,
                                        placement: prepared.placement.clone(),
                                        computed_pose: prepared.part_pose,
                                        initial_pose: readback.unwrap(),
                                        gun_pose: prepared.gun_pose,
                                    });
                                }
                            }
                            Err(error) => {
                                lines.push(format!(
                                    "spawn: failed: {error} (exists=no in_world=no)"
                                ));
                                lines.push("world position: none".to_string());
                                reason = Some(error);
                            }
                        }
                    }
                    Err(failure) => {
                        lines.extend(failure.lines);
                        lines.push("spawn: not attempted (exists=no in_world=no)".to_string());
                        lines.push("world position: none".to_string());
                        reason = Some(failure.reason);
                    }
                }
                if let Some(reason) = reason {
                    run.probe = None;
                    SelfCheckRun::record_failure(
                        run,
                        format!("basics fitted part probe: {reason}"),
                    );
                    lines.push(format!("result: FAIL: {reason}"));
                } else {
                    run.probe = probe;
                    lines.push("result: PASS".to_string());
                }
                run.log
                    .block(run.step, "basics: fitted part probe spawn", &lines);
                run.stage = SelfCheckStage::ProbeMove;
                false
            }
            SelfCheckStage::ProbeMove => {
                run.step += 1;
                let mut lines = Vec::new();
                if let Some(probe) = run.probe.clone() {
                    let start_pose = self
                        .read_selfcheck_pose(host, probe.object)
                        .unwrap_or(probe.initial_pose);
                    let mut moved_gun = probe.gun_pose;
                    let move_by = [0.25, -0.15, 0.10];
                    for (slot, delta) in moved_gun.position.iter_mut().zip(move_by.iter().copied()) {
                        *slot += delta;
                    }
                    let expected = attach::place_on_bone(&moved_gun, &probe.placement);
                    let initial_relative = subtract3(start_pose.position, probe.gun_pose.position);
                    let expected_relative = subtract3(expected.position, moved_gun.position);
                    let relative_error =
                        selfcheck::vec3_distance(initial_relative, expected_relative);
                    let mut reasons = Vec::new();
                    lines.push(format!("gun move: delta {}", selfcheck::fmt3(move_by)));
                    lines.push(format!(
                        "relative offset: before {} after {} (error {:.4} m)",
                        selfcheck::fmt3(initial_relative),
                        selfcheck::fmt3(expected_relative),
                        relative_error
                    ));
                    if relative_error > 0.001 {
                        reasons.push(format!(
                            "part relative coordinates moved by {:.4} m",
                            relative_error
                        ));
                    }
                    match self.update_selfcheck_object(host, probe.object, &expected) {
                        Ok(()) => match self.read_selfcheck_pose(host, probe.object) {
                            Some(readback) => {
                                let error =
                                    selfcheck::vec3_distance(readback.position, expected.position);
                                lines.push(format!(
                                    "moved part world: expected {} readback {} (error {:.4} m)",
                                    selfcheck::fmt3(expected.position),
                                    selfcheck::fmt3(readback.position),
                                    error
                                ));
                                if error > 0.001 {
                                    reasons.push(format!(
                                        "moved readback is {:.4} m from expected",
                                        error
                                    ));
                                }
                            }
                            None => reasons.push("moved object pose not readable".to_string()),
                        },
                        Err(error) => reasons.push(format!("move failed: {error}")),
                    }
                    match self.update_selfcheck_object(host, probe.object, &probe.computed_pose) {
                        Ok(()) => match self.read_selfcheck_pose(host, probe.object) {
                            Some(readback) => {
                                let error = selfcheck::vec3_distance(
                                    readback.position,
                                    probe.computed_pose.position,
                                );
                                lines.push(format!(
                                    "restored part world: {} (error {:.4} m)",
                                    selfcheck::fmt3(readback.position),
                                    error
                                ));
                                if error > 0.001 {
                                    reasons.push(format!(
                                        "restored readback is {:.4} m from fitted position",
                                        error
                                    ));
                                }
                            }
                            None => reasons.push("restored object pose not readable".to_string()),
                        },
                        Err(error) => reasons.push(format!("restore pose failed: {error}")),
                    }
                    if reasons.is_empty() {
                        lines.push("result: PASS".to_string());
                    } else {
                        let reason = reasons.join("; ");
                        SelfCheckRun::record_failure(
                            run,
                            format!("basics coordinates after gun move: {reason}"),
                        );
                        lines.push(format!("result: FAIL: {reason}"));
                    }
                } else {
                    lines.push("result: SKIP: probe part was not spawned".to_string());
                }
                run.log
                    .block(run.step, "basics: fitted part follows gun move", &lines);
                run.stage = SelfCheckStage::ProbeShotSound;
                false
            }
            SelfCheckStage::ProbeShotSound => {
                run.step += 1;
                let mut lines = Vec::new();
                if let Some(probe) = run.probe.clone() {
                    let before = self
                        .read_selfcheck_pose(host, probe.object)
                        .map(|pose| pose.position);
                    let mut reasons = Vec::new();
                    let mut items = BTreeMap::new();
                    items.insert(probe.part.slot.to_string(), probe.part.id.to_string());
                    if !host.has_sound_hook() {
                        let reason = "sound hook unavailable".to_string();
                        lines.push(format!("sound: not called: {reason}"));
                        reasons.push(reason);
                    } else {
                        match self.selfcheck_sound_path(&items) {
                            Some((path, source, case_id)) => {
                                let absolute = std::path::absolute(&path).unwrap_or(path);
                                let call = catch_unwind(AssertUnwindSafe(|| {
                                    host.sound_play(&absolute, SoundChannel::Shot, 1.0)
                                }));
                                match call {
                                    Ok(Ok(())) => {
                                        self.sound_playing = true;
                                        lines.push(format!(
                                            "sound: attached-gun shot call made case={case_id} source={source} file={}; stock sound path unchanged (separate private WinMM voice, InitWpnRef original untouched)",
                                            absolute.display()
                                        ));
                                    }
                                    Ok(Err(code)) => {
                                        let reason = format!("sound call failed (code {code})");
                                        lines.push(format!("sound: {reason}"));
                                        reasons.push(reason);
                                    }
                                    Err(_) => {
                                        let reason = "sound call panicked".to_string();
                                        lines.push(format!("sound: {reason}"));
                                        reasons.push(reason);
                                    }
                                }
                            }
                            None => {
                                let reason = "no attached-gun sound file selected (sound bank missing or no shot recipe)".to_string();
                                lines.push(format!("sound: {reason}"));
                                reasons.push(reason);
                            }
                        }
                    }
                    let after = self
                        .read_selfcheck_pose(host, probe.object)
                        .map(|pose| pose.position);
                    match (before, after) {
                        (Some(before), Some(after)) => {
                            let drift = selfcheck::vec3_distance(before, after);
                            lines.push(format!(
                                "shot coordinate check: before {} after {} drift {:.4} m",
                                selfcheck::fmt3(before),
                                selfcheck::fmt3(after),
                                drift
                            ));
                            if drift > 0.001 {
                                reasons.push(format!(
                                    "part world position moved {:.4} m after one shot sound call",
                                    drift
                                ));
                            }
                        }
                        _ => {
                            reasons.push("part world position not readable around shot".to_string())
                        }
                    }
                    match self.free_selfcheck_object(host, run, probe.object) {
                        Ok(()) => lines.push("free: ok".to_string()),
                        Err(error) => {
                            let reason = format!("probe free failed: {error}");
                            lines.push(format!("free: {reason}"));
                            reasons.push(reason);
                        }
                    }
                    run.probe = None;
                    if reasons.is_empty() {
                        lines.push("result: PASS".to_string());
                    } else {
                        let reason = reasons.join("; ");
                        SelfCheckRun::record_failure(
                            run,
                            format!("basics shot sound and coordinates: {reason}"),
                        );
                        lines.push(format!("result: FAIL: {reason}"));
                    }
                } else {
                    lines.push("result: SKIP: probe part was not spawned".to_string());
                    if let Some(probe) = run.probe.take() {
                        let _ = self.free_selfcheck_object(host, run, probe.object);
                    }
                }
                run.log.block(
                    run.step,
                    "basics: attached-gun sound call and one shot",
                    &lines,
                );
                run.stage = SelfCheckStage::Part(0);
                false
            }
            SelfCheckStage::Part(index) => {
                run.step += 1;
                let total = run.total_parts;
                let part = run.parts[index];
                let lines = self.run_selfcheck_part(host, run, index);
                run.log.block(
                    run.step,
                    &format!("part {}/{}: {} {}", index + 1, total, part.slot, part.id),
                    &lines,
                );
                run.stage = if index + 1 < total {
                    SelfCheckStage::Part(index + 1)
                } else {
                    SelfCheckStage::Restore
                };
                false
            }
            SelfCheckStage::Restore => {
                self.finish_selfcheck(host, run, None);
                true
            }
        }
    }

    fn prepare_selfcheck_part(
        &self,
        host: &mut dyn Host,
        held: &SelfCheckHeld,
        part: PartSpec,
    ) -> Result<SelfCheckPrepared, SelfCheckFailure> {
        let mut details = vec![
            format!("slot: {}", part.slot),
            format!("part id: {}", part.id),
        ];
        let Some(choice) = model_key::resolve_attachment_recipe_choice(
            part.slot,
            part.id,
            &self.game_models,
            &self.attachment_table,
        ) else {
            details.push("model: none (no game model resolved)".to_string());
            details.push("box from LookupModelByKey: none (no model resolved)".to_string());
            return Err(SelfCheckFailure {
                reason: "no game model resolved for part".to_string(),
                lines: details,
                model: None,
                scale: None,
                models: Vec::new(),
            });
        };
        let recipe_info: Vec<SelfCheckModelInfo> = choice
            .models
            .iter()
            .map(|model| SelfCheckModelInfo {
                name: model.name.clone(),
                key: model.key,
                local_offset: model.offset,
            })
            .collect();
        let first = &choice.models[0];
        let first_name = first.name.clone();
        let first_key = first.key;
        let source = selfcheck::source_tag(choice.source);
        details.push(format!(
            "model: {first_name} key=0x{first_key:016X} ({source})"
        ));
        if choice.models.len() > 1 {
            details.push(format!("recipe: {} models", choice.models.len()));
            for (index, model) in choice.models.iter().enumerate() {
                details.push(format!(
                    "recipe row {}/{}: {} key=0x{:016X} local offset {}",
                    index + 1,
                    choice.models.len(),
                    model.name,
                    model.key,
                    selfcheck::fmt3(model.offset)
                ));
            }
        }
        for model in &choice.models {
            details.push(crate::stream::selfcheck_line(&model.name, model.key));
        }
        let fail = |reason: String,
                    lines: Vec<String>,
                    model: Option<String>,
                    scale: Option<[f32; 3]>|
         -> SelfCheckFailure {
            SelfCheckFailure {
                reason,
                lines,
                model,
                scale,
                models: recipe_info.clone(),
            }
        };
        let mut pieces = Vec::with_capacity(choice.models.len());
        for model in &choice.models {
            let bounds_result =
                catch_unwind(AssertUnwindSafe(|| host.part_model_bounds(model.key)));
            let bounds = match bounds_result {
                Ok(Some(bounds)) if bounds.is_sane() => {
                    details.push(format!(
                        "box from LookupModelByKey: {} for {} 0x{:016X}",
                        selfcheck::fmt_box(&bounds),
                        model.name,
                        model.key
                    ));
                    bounds
                }
                Ok(Some(_)) => {
                    details.push(format!(
                        "box from LookupModelByKey: not usable for {} 0x{:016X}",
                        model.name, model.key
                    ));
                    return Err(fail(
                        format!("LookupModelByKey 0x{:016X} gave an unusable box", model.key),
                        details,
                        Some(model.name.clone()),
                        None,
                    ));
                }
                Ok(None) => {
                    details.push(format!(
                        "box from LookupModelByKey: none for {} 0x{:016X}",
                        model.name, model.key
                    ));
                    return Err(fail(
                        format!(
                            "LookupModelByKey 0x{:016X} returned no box or model not loaded",
                            model.key
                        ),
                        details,
                        Some(model.name.clone()),
                        None,
                    ));
                }
                Err(_) => {
                    details.push(format!(
                        "box from LookupModelByKey: call panicked for {} 0x{:016X}",
                        model.name, model.key
                    ));
                    return Err(fail(
                        "LookupModelByKey part bounds call panicked".to_string(),
                        details,
                        Some(model.name.clone()),
                        None,
                    ));
                }
            };
            pieces.push(shape::RecipeModelBounds {
                name: model.name.clone(),
                key: model.key,
                offset: model.offset,
                rotation: model.rotation,
                scale: model.scale,
                tint: model.tint,
                bounds,
            });
        }
        let mut items = BTreeMap::new();
        items.insert(part.slot.to_string(), part.id.to_string());
        let (mut placements, _) = shape::place_parts(&held.model.bounds, &held.model.nodes, &items);
        let Some(mut placement) = placements.pop() else {
            details.push("fit: none (shape placement produced no part)".to_string());
            return Err(fail(
                "shape placement produced no part".to_string(),
                details,
                Some(first_name),
                None,
            ));
        };
        if let Err(why) =
            shape::fit_part_recipe_checked(&mut placement, &held.model.bounds, &pieces)
        {
            details.push("fit: failed".to_string());
            return Err(fail(why, details, Some(first_name), None));
        }
        let fit_base = format!(
            "fit: scale {} rotation {} local_origin {} gun_local_center {} recipe models {}",
            selfcheck::fmt3(placement.scale),
            selfcheck::fmt4(placement.rotation),
            selfcheck::fmt3(placement.local_origin),
            selfcheck::fmt3(placement.translation),
            placement.recipe.len()
        );
        let gun_pose = match catch_unwind(AssertUnwindSafe(|| host.gun_pose(part.slot))) {
            Ok(Ok(pose)) => pose,
            Ok(Err(error)) => {
                details.push(format!("{fit_base} world unavailable"));
                return Err(fail(
                    format!(
                        "slot bone pose failed: {}",
                        selfcheck::attach_error_text(error)
                    ),
                    details,
                    Some(first_name),
                    Some(placement.scale),
                ));
            }
            Err(_) => {
                details.push(format!("{fit_base} world unavailable"));
                return Err(fail(
                    "slot bone pose call panicked".to_string(),
                    details,
                    Some(first_name),
                    Some(placement.scale),
                ));
            }
        };
        let mut prepared_models = Vec::with_capacity(placement.recipe.len());
        for piece in &placement.recipe {
            let pose = attach::place_local_on_bone(
                &gun_pose,
                piece.local_origin,
                piece.rotation,
                piece.scale,
            );
            if !attach::pose_is_sane(&pose) {
                return Err(fail(
                    "fitted model world pose is not sane".to_string(),
                    details,
                    Some(first_name),
                    Some(placement.scale),
                ));
            }
            prepared_models.push(SelfCheckModelPrepared {
                info: SelfCheckModelInfo {
                    name: piece.name.clone(),
                    key: piece.key,
                    local_offset: piece.offset,
                },
                pose,
            });
        }
        let part_pose = prepared_models[0].pose;
        details.push(format!(
            "{fit_base} position {}",
            selfcheck::fmt3(part_pose.position)
        ));
        details.push(format!(
            "final world position: {}",
            selfcheck::fmt3(part_pose.position)
        ));
        Ok(SelfCheckPrepared {
            placement,
            model_key: first_key,
            gun_pose,
            part_pose,
            models: prepared_models,
            details,
        })
    }

    fn spawn_selfcheck_object(
        &mut self,
        host: &mut dyn Host,
        slot: &str,
        model_key: u64,
        pose: &GunPose,
    ) -> Result<usize, String> {
        let result = catch_unwind(AssertUnwindSafe(|| {
            host.attach_spawn(slot, model_key, pose)
        }));
        match result {
            Ok(Ok(object)) => {
                self.live_objects += 1;
                self.objects_spawned += 1;
                Ok(object)
            }
            Ok(Err(error)) => Err(format!(
                "spawn failed: {}",
                selfcheck::attach_error_text(error)
            )),
            Err(_) => Err("spawn panicked".to_string()),
        }
    }

    fn read_selfcheck_pose(&self, host: &mut dyn Host, object: usize) -> Option<GunPose> {
        catch_unwind(AssertUnwindSafe(|| host.attach_pose(object)))
            .ok()
            .flatten()
    }

    fn update_selfcheck_object(
        &self,
        host: &mut dyn Host,
        object: usize,
        pose: &GunPose,
    ) -> Result<(), String> {
        let result = catch_unwind(AssertUnwindSafe(|| host.attach_update(object, pose)));
        match result {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(selfcheck::attach_error_text(error)),
            Err(_) => Err("move call panicked".to_string()),
        }
    }

    fn free_selfcheck_object(
        &mut self,
        host: &mut dyn Host,
        run: &mut SelfCheckRun,
        object: usize,
    ) -> Result<(), String> {
        let result = catch_unwind(AssertUnwindSafe(|| host.attach_free(object)));
        match result {
            Ok(Ok(())) => {
                self.live_objects = self.live_objects.saturating_sub(1);
                self.objects_freed += 1;
                run.tracked_objects.retain(|tracked| *tracked != object);
                Ok(())
            }
            Ok(Err(error)) => {
                self.orphan_objects.push(object);
                Err(selfcheck::attach_error_text(error))
            }
            Err(_) => {
                self.orphan_objects.push(object);
                Err("free call panicked".to_string())
            }
        }
    }

    fn run_selfcheck_part(
        &mut self,
        host: &mut dyn Host,
        run: &mut SelfCheckRun,
        index: usize,
    ) -> Vec<String> {
        let part = run.parts[index];
        let total = run.total_parts;
        let mut lines = Vec::new();
        let mut reasons = Vec::new();
        let mut spawned_ok = false;
        let final_model: Option<String>;
        let final_scale: Option<[f32; 3]>;
        match self.prepare_selfcheck_part(host, &run.held, part) {
            Ok(prepared) => {
                final_model = prepared
                    .placement
                    .model_name
                    .clone()
                    .or_else(|| Some(format!("0x{:016X}", prepared.model_key)));
                final_scale = Some(prepared.placement.scale);
                lines.extend(prepared.details.iter().cloned());
                let total_models = prepared.models.len();
                let mut spawned_records: Vec<(usize, SelfCheckModelPrepared)> = Vec::new();
                let mut spawn_failure: Option<(usize, String)> = None;
                for (model_index, model) in prepared.models.iter().enumerate() {
                    let result = catch_unwind(AssertUnwindSafe(|| {
                        host.attach_spawn(part.slot, model.info.key, &model.pose)
                    }));
                    match result {
                        Ok(Ok(object)) => {
                            self.live_objects += 1;
                            self.objects_spawned += 1;
                            run.tracked_objects.push(object);
                            spawned_records.push((object, model.clone()));
                        }
                        Ok(Err(error)) => {
                            spawn_failure = Some((
                                model_index,
                                format!("spawn failed: {}", selfcheck::attach_error_text(error)),
                            ));
                            break;
                        }
                        Err(_) => {
                            spawn_failure = Some((model_index, "spawn panicked".to_string()));
                            break;
                        }
                    }
                }
                let mut model_failed = false;
                for (model_index, prepared_model) in prepared.models.iter().enumerate() {
                    let info = &prepared_model.info;
                    if let Some((object, model)) = spawned_records.get(model_index).cloned() {
                        let exists = object >= 0x1_0000;
                        let readback = self.read_selfcheck_pose(host, object);
                        let in_world = readback.is_some();
                        let final_position = readback
                            .map(|pose| pose.position)
                            .unwrap_or(model.pose.position);
                        let mut model_reasons = Vec::new();
                        if !exists {
                            model_reasons.push("object handle is not a valid pointer".to_string());
                        }
                        if !in_world {
                            model_reasons
                                .push("spawned object world matrix is not readable".to_string());
                        }
                        if exists && in_world {
                            run.models_spawned += 1;
                        }
                        match self.free_selfcheck_object(host, run, object) {
                            Ok(()) => {}
                            Err(error) => {
                                model_reasons.push(format!("free failed: {error}"));
                            }
                        }
                        if model_reasons.is_empty() {
                            lines.push(format!(
                                "recipe model {}/{}: PASS name {} key 0x{:016X} local offset {} final world position {} object 0x{:X}",
                                model_index + 1,
                                total_models,
                                info.name,
                                info.key,
                                selfcheck::fmt3(info.local_offset),
                                selfcheck::fmt3(final_position),
                                object
                            ));
                        } else {
                            let reason = model_reasons.join("; ");
                            model_failed = true;
                            reasons.push(format!("{} {}: {reason}", info.name, info.key));
                            lines.push(format!(
                                "recipe model {}/{}: FAIL: {reason} name {} key 0x{:016X} local offset {} final world position {} object 0x{:X}",
                                model_index + 1,
                                total_models,
                                info.name,
                                info.key,
                                selfcheck::fmt3(info.local_offset),
                                selfcheck::fmt3(final_position),
                                object
                            ));
                        }
                    } else {
                        let reason = match &spawn_failure {
                            Some((fail_index, failure)) if model_index == *fail_index => {
                                failure.clone()
                            }
                            Some((_, failure)) => {
                                format!("not spawned: earlier recipe model failed: {failure}")
                            }
                            None => "not spawned".to_string(),
                        };
                        model_failed = true;
                        reasons.push(reason.clone());
                        lines.push(format!(
                            "recipe model {}/{}: FAIL: {reason} name {} key 0x{:016X} local offset {} final world position none",
                            model_index + 1,
                            total_models,
                            info.name,
                            info.key,
                            selfcheck::fmt3(info.local_offset)
                        ));
                    }
                }
                if spawn_failure.is_some() {
                    model_failed = true;
                }
                spawned_ok = total_models > 0 && !model_failed;
            }
            Err(failure) => {
                final_model = failure.model.clone();
                final_scale = failure.scale;
                lines.extend(failure.lines.iter().cloned());
                if !failure.models.is_empty() {
                    for (model_index, info) in failure.models.iter().enumerate() {
                        lines.push(format!(
                            "recipe model {}/{}: FAIL: {} name {} key 0x{:016X} local offset {} final world position none",
                            model_index + 1,
                            failure.models.len(),
                            failure.reason,
                            info.name,
                            info.key,
                            selfcheck::fmt3(info.local_offset)
                        ));
                    }
                }
                lines.push("spawn: not attempted (exists=no in_world=no)".to_string());
                lines.push("final world position: none".to_string());
                reasons.push(failure.reason);
            }
        }
        let current_key = catch_unwind(AssertUnwindSafe(|| host.gun_model_key(run.held.weapon_id)))
            .unwrap_or(None);
        let gun_ok = current_key == run.gun_key_at_start;
        lines.push(format!(
            "held gun model key: {} (untouched: {})",
            key_text(current_key),
            yes_no(gun_ok)
        ));
        if !gun_ok {
            reasons.push(format!(
                "held gun model key changed from {} to {}",
                key_text(run.gun_key_at_start),
                key_text(current_key)
            ));
        }
        if spawned_ok {
            run.parts_spawned += 1;
        }
        let model_text = final_model.as_deref().unwrap_or("none");
        let scale_text = final_scale
            .map(selfcheck::fmt3)
            .unwrap_or_else(|| "none".to_string());
        if reasons.is_empty() {
            lines.push(format!(
                "part {}/{} {} {}: PASS model {} final scale {}",
                index + 1,
                total,
                part.slot,
                part.id,
                model_text,
                scale_text
            ));
        } else {
            let reason = reasons.join("; ");
            SelfCheckRun::record_failure(run, format!("{} {}: {reason}", part.slot, part.id));
            lines.push(format!(
                "part {}/{} {} {}: FAIL: {reason} model {} final scale {}",
                index + 1,
                total,
                part.slot,
                part.id,
                model_text,
                scale_text
            ));
        }
        lines
    }

    fn finish_selfcheck(
        &mut self,
        host: &mut dyn Host,
        run: &mut SelfCheckRun,
        stop_reason: Option<String>,
    ) {
        let tracked = run.tracked_objects.clone();
        let mut cleanup_errors = Vec::new();
        for object in tracked {
            if let Err(error) = self.free_selfcheck_object(host, run, object) {
                cleanup_errors.push(format!("object 0x{object:X}: {error}"));
            }
        }
        run.probe = None;
        let current_key = catch_unwind(AssertUnwindSafe(|| host.gun_model_key(run.held.weapon_id)))
            .unwrap_or(None);
        let gun_ok = current_key == run.gun_key_at_start;
        run.step += 1;
        let mut restore_lines = Vec::new();
        if let Some(reason) = &stop_reason {
            restore_lines.push(format!("self-check ended early: {reason}"));
        }
        if cleanup_errors.is_empty() {
            restore_lines.push(format!(
                "test objects freed: {} left behind",
                run.tracked_objects.len()
            ));
        } else {
            let reason = format!("test object cleanup failed: {}", cleanup_errors.join("; "));
            restore_lines.push(format!("cleanup: FAIL: {reason}"));
            SelfCheckRun::record_failure(run, reason);
        }
        restore_lines.push(format!(
            "held gun model key: {} (untouched: {})",
            key_text(current_key),
            yes_no(gun_ok)
        ));
        if !gun_ok {
            let reason = format!(
                "held gun model key changed from {} to {}",
                key_text(run.gun_key_at_start),
                key_text(current_key)
            );
            restore_lines.push(format!("held gun model: FAIL: {reason}"));
            SelfCheckRun::record_failure(run, format!("held gun model: {reason}"));
        } else {
            restore_lines.push("held gun model: untouched".to_string());
        }
        let restored = self.restore_saved_after_selfcheck(host, &run.saved);
        match &restored {
            Ok(text) => restore_lines.push(format!("loadout restore: {text}")),
            Err(reason) => {
                restore_lines.push(format!("loadout restore: FAIL: {reason}"));
                SelfCheckRun::record_failure(run, format!("loadout restore: {reason}"));
            }
        }
        run.log.block(
            run.step,
            if stop_reason.is_some() {
                "stop and restore loadout"
            } else {
                "restore loadout"
            },
            &restore_lines,
        );
        run.step += 1;
        let mut summary = Vec::new();
        if let Some(reason) = &stop_reason {
            summary.push(format!(
                "summary: stopped ({reason}): {} of {} parts spawned, {} of {} recipe models spawned, {} errors",
                run.parts_spawned,
                run.total_parts,
                run.models_spawned,
                run.total_models,
                run.errors
            ));
        } else {
            summary.push(format!(
                "summary: {} of {} parts spawned, {} of {} recipe models spawned, {} errors",
                run.parts_spawned,
                run.total_parts,
                run.models_spawned,
                run.total_models,
                run.errors
            ));
        }
        if run.failures.is_empty() {
            summary.push("failures: none".to_string());
        } else {
            summary.push("failures:".to_string());
            for failure in &run.failures {
                summary.push(format!("- {failure}"));
            }
        }
        summary.push(format!(
            "test objects left: {}; loadout restored: {}",
            run.tracked_objects.len(),
            yes_no(restored.is_ok() && gun_ok && run.tracked_objects.is_empty())
        ));
        run.log.block(run.step, "summary", &summary);
    }

    fn restore_saved_after_selfcheck(
        &mut self,
        host: &mut dyn Host,
        saved: &SelfCheckSaved,
    ) -> Result<String, String> {
        self.free_all_parts(host);
        self.loadout = saved.loadout.clone();
        self.active = saved.active;
        self.spawn_parts_on = saved.spawn_parts_on;
        self.set_index = saved.set_index;
        self.resolved_gun_id = saved.resolved_gun_id.clone();
        self.gun_identity_seen = saved.gun_identity_seen.clone();
        self.attach_disabled = saved.attach_disabled;
        self.swapped = None;
        self.needs_apply = false;
        if !saved.active {
            host.optic_zoom(1.0);
            return Ok("attachments were off; left off".to_string());
        }
        let Some(loaded) = self.loadout.clone() else {
            host.optic_zoom(1.0);
            return Ok("no loadout was active; left unchanged".to_string());
        };
        if !host.has_weapon_hook() {
            host.optic_zoom(1.0);
            return Ok(format!(
                "weapon hook unavailable; saved loadout data kept ({})",
                items_text(&loaded.config.items)
            ));
        }
        self.needs_apply = true;
        self.apply_weapon(host);
        let applied = host
            .weapon_read()
            .ok()
            .flatten()
            .map(|state| self.applied.contains(&state.weapon_id))
            .unwrap_or(false);
        let fit_items = self.held_fit_items(&loaded, &loaded.config.items);
        let loaded_items = items_text(&fit_items);
        let expect_parts = host.has_model_hook()
            && saved.spawn_parts_on
            && !saved.attach_disabled
            && settings::spawn_parts()
            && !fit_items.is_empty();
        loadout_restore_line(
            &loaded_items,
            self.parts.values().map(|part| part.objects.len()).sum(),
            applied,
            expect_parts,
        )
    }
}

fn timing_line(ticks: u64, total_us: u64, worst_us: u64, window_ms: u128) -> String {
    let average = total_us / ticks.max(1);
    let seconds = window_ms as f64 / 1000.0;
    format!(
        "tick timing: {ticks} ticks in {seconds:.1} s, average {average} us, worst {worst_us} us"
    )
}

fn key_text(key: Option<u64>) -> String {
    key.map(|key| format!("0x{key:016X}"))
        .unwrap_or_else(|| "none".to_string())
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

fn subtract3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn loadout_restore_line(
    items: &str,
    part_objects: usize,
    applied: bool,
    expect_parts: bool,
) -> Result<String, String> {
    if expect_parts && part_objects == 0 {
        return Err(format!(
            "attachments on but no normal part object was restored for {items}"
        ));
    }
    Ok(format!(
        "attachments on; items={items}; {part_objects} normal part object(s); weapon loadout {}",
        if applied { "restored" } else { "not written" }
    ))
}

impl SelfCheckRun {
    fn record_failure(&mut self, reason: String) {
        self.errors += 1;
        self.failures.push(reason);
    }
}

pub fn loadout_line(loaded: &LoadedLoadout) -> String {
    let mut parts = vec![format!("loadout: family {}", loaded.config.family)];
    for (index, name) in STAT_NAMES.iter().enumerate() {
        let value = loaded.plan.stats[index];
        if *name == "zoom" || *name == "pen" {
            parts.push(format!("{name} {value:.2}"));
        } else {
            parts.push(format!("{name} {:.0}", value.round()));
        }
    }
    if let Some(rounds) = loaded.plan.rounds {
        parts.push(format!("rounds {rounds}"));
    }
    parts.push(format!("price {}", loaded.plan.price));
    parts.push(format!("items {}", loaded.config.items_text()));
    parts.join("  ")
}

pub fn reload_line(loaded: &LoadedLoadout) -> String {
    format!(
        "reload: loadout family {} ({} item(s), price {})",
        loaded.config.family,
        loaded.config.items.len(),
        loaded.plan.price
    )
}

/// Shortcut for path display in warnings.
#[allow(dead_code)]
pub fn display_path(path: &Path) -> String {
    path.display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_keys_and_log_limiter_stay_bounded_and_fair() {
        let mut keys = BoundedKeys::default();
        for index in 0..10_000 {
            keys.insert(format!("key-{index}"));
        }
        assert_eq!(keys.keys.len(), MAX_CACHED_KEYS);

        let mut limiter = LogLimiter::default();
        for index in 0..10_000 {
            limiter.allow("muzzle", &format!("code-{index}"));
        }
        assert!(limiter.seen.len() <= MAX_LOG_KEYS);
        assert_eq!(
            limiter.buckets.get("muzzle").copied(),
            Some(MAX_LOG_KEYS_PER_BUCKET)
        );
        // One noisy slot cannot starve another slot's first error.
        assert!(limiter.allow("barrel", "code-77"));
        assert!(!limiter.allow("barrel", "code-77"));
    }

    #[test]
    fn timing_line_reports_ticks_average_and_worst_microseconds() {
        assert_eq!(
            timing_line(3750, 45_000, 240, 60_000),
            "tick timing: 3750 ticks in 60.0 s, average 12 us, worst 240 us"
        );
        assert_eq!(
            timing_line(0, 0, 0, 60_000),
            "tick timing: 0 ticks in 60.0 s, average 0 us, worst 0 us"
        );
    }
}
