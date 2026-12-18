// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests without the game: plugin entry, Mod Settings register, pattern checks
//! against a fake image, keybind parsing, sound loading, attachment logic and
//! the runtime against a fake host.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

thread_local! {
    static COUNT_ALLOCS: Cell<bool> = const { Cell::new(false) };
    static ALLOC_COUNT: Cell<usize> = const { Cell::new(0) };
}

struct CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNT_ALLOCS.with(|on| on.get()) {
            ALLOC_COUNT.with(|count| count.set(count.get() + 1));
        }
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

fn start_alloc_count() {
    ALLOC_COUNT.with(|count| count.set(0));
    COUNT_ALLOCS.with(|on| on.set(true));
}

fn stop_alloc_count() -> usize {
    COUNT_ALLOCS.with(|on| on.set(false));
    ALLOC_COUNT.with(|count| count.get())
}

use bolt_on_mod::attach;
use bolt_on_mod::audio::{WavCache, WAV_CACHE_BUDGET_BYTES};
use bolt_on_mod::catalogue::{ITEMS, SLOTS};
use bolt_on_mod::config::{
    build_write_state, family_allows, filter_for_family, filter_for_gun, is_stock_item, item_by_id,
    load_keybinds, parse_and_plan, parse_config, parse_keybinds, parse_model_key, parse_vk,
    plan_for_items, quick_cycle_step, quick_cycle_step_for_families, render_config_items,
    DEFAULT_KEYS,
};
use bolt_on_mod::detour::DetourPlan;
use bolt_on_mod::editor::{CompareSource, PreviewSource};
use bolt_on_mod::glb::{
    attachment_nodes, model_for_family, model_path, placements_for_items, validate_glb,
    AttachmentNode, GunModel,
};
use bolt_on_mod::hooks::{
    verify_and_install, HookSpec, VerifyReport, FEATURE_ATTACHMENTS, FEATURE_MODEL,
    FEATURE_SOUND_EVENTS,
};
use bolt_on_mod::host::{
    AttachError, GunPose, Host, LogLevel, ModelBoxLookup, ModelSwap, SoundChannel, EVENT_RELOAD,
    EVENT_SHOT, EVENT_WEAPON_CHANGED, NO_WEAPON, UNSUPPORTED,
};
use bolt_on_mod::model_key::{self, NamedModel};
use bolt_on_mod::pattern::{Pattern, SliceImage};
use bolt_on_mod::sdk::PluginApi;
use bolt_on_mod::sets::{load_set, SET_NAMES};
use bolt_on_mod::settings;
use bolt_on_mod::shape::{self, GunBounds};
use bolt_on_mod::sound::{
    gun_clip_file_stem, gun_id_for_game_name, loudness_lu, part_changes_sound, reload_case,
    reload_spec_for_items, shot_case, shot_spec_for_items, spec_for_part, validate_wav, SoundBank,
    SoundSpec, SourceKind, SOUND_TABLE,
};
use bolt_on_mod::weapon::{AccuracyBlock, GameStats, WeaponState, WEAPON_EQUIPPED};
use bolt_on_mod::{larp_root_from_dir, make_runtime, resolve_asset_root_from, resolve_keys_path};

static COUNTER: AtomicUsize = AtomicUsize::new(0);
static SETTINGS_LOCK: Mutex<()> = Mutex::new(());

fn lock_settings() -> std::sync::MutexGuard<'static, ()> {
    let guard = SETTINGS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    settings::reset();
    guard
}

struct TempRoot {
    path: PathBuf,
}

impl TempRoot {
    fn new(name: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "bolt-on-plugin-test-{}-{}-{}",
            std::process::id(),
            name,
            id
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn write_valid_wav(path: &Path) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let mut data = Vec::new();
    data.extend_from_slice(b"RIFF");
    let data_bytes: u32 = 4;
    let riff_size: u32 = 36 + data_bytes;
    data.extend_from_slice(&riff_size.to_le_bytes());
    data.extend_from_slice(b"WAVE");
    data.extend_from_slice(b"fmt ");
    data.extend_from_slice(&16u32.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&44100u32.to_le_bytes());
    data.extend_from_slice(&88200u32.to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&16u16.to_le_bytes());
    data.extend_from_slice(b"data");
    data.extend_from_slice(&data_bytes.to_le_bytes());
    data.extend_from_slice(&[0u8; 4]);
    fs::write(path, data).unwrap();
}

fn test_wav_samples(path: &Path) -> Vec<f32> {
    let data = fs::read(path).unwrap();
    assert_eq!(&data[0..4], b"RIFF");
    let mut at = 12usize;
    while at + 8 <= data.len() {
        let id = &data[at..at + 4];
        let size =
            u32::from_le_bytes([data[at + 4], data[at + 5], data[at + 6], data[at + 7]]) as usize;
        if id == b"data" {
            return data[at + 8..at + 8 + size]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| i16::from_le_bytes(*pair) as f32 / 32768.0)
                .collect();
        }
        at += 8 + size + (size & 1);
    }
    panic!("no data chunk in {}", path.display());
}

fn zero_crossings(samples: &[f32]) -> f32 {
    let crossings = samples
        .windows(2)
        .filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0))
        .count();
    crossings as f32 / samples.len().max(1) as f32
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

fn make_package(root: &Path) {
    fs::create_dir_all(root.join("assets/sounds/base")).unwrap();
    for name in ["shot.wav", "reload.wav"] {
        fs::copy(
            repo_root().join("assets/sounds/base").join(name),
            root.join("assets/sounds/base").join(name),
        )
        .unwrap();
    }
    fs::copy(repo_root().join("config.toml"), root.join("config.toml")).unwrap();
}

fn test_gun_model() -> GunModel {
    let mut nodes = BTreeMap::new();
    for (slot, translation) in [
        ("muzzle", [0.608, 0.006, 0.0]),
        ("barrel", [0.42, 0.006, 0.0]),
        ("optic", [0.01, 0.0305, 0.0]),
        ("underbarrel", [0.22, -0.062, 0.0]),
        ("laser", [0.34, -0.062, 0.0]),
        ("magazine", [0.0, -0.062, 0.0]),
        ("stock", [-0.15, 0.0, 0.0]),
        ("ammo", [-0.05, -0.062, 0.023]),
        ("charm", [-0.2, -0.062, 0.023]),
        ("paint", [0.0, 0.045, 0.0]),
        ("bipod", [0.17, -0.062, 0.0]),
        ("bayonet", [0.38, -0.062, 0.0]),
        ("flashlight", [0.25, -0.062, 0.0]),
        ("grenade_launcher", [0.28, -0.062, 0.0]),
    ] {
        nodes.insert(
            slot.to_string(),
            AttachmentNode {
                translation,
                ..AttachmentNode::default()
            },
        );
    }
    GunModel {
        bounds: GunBounds {
            min: [-0.15, -0.062, -0.023],
            max: [0.462, 0.045, 0.023],
        },
        nodes,
    }
}

#[derive(Default)]
struct FakeHost {
    equipped: Option<WeaponState>,
    family: Option<String>,
    logs: Vec<(LogLevel, String)>,
    toasts: Vec<String>,
    writes: Vec<WeaponState>,
    restores: Vec<u32>,
    emulate_memory: bool,
    saved_weapon: BTreeMap<u32, WeaponState>,
    sounds: Vec<(PathBuf, SoundChannel, f32)>,
    sound_cache: Option<WavCache>,
    silent_sounds: bool,
    sound_play_count: usize,
    sound_preload_count: usize,
    sound_stops: usize,
    models: Vec<(u32, ModelSwap)>,
    gun_model: Option<GunModel>,
    events: VecDeque<u32>,
    keys: BTreeMap<u32, bool>,
    has_weapon: bool,
    has_sound: bool,
    has_model: bool,
    has_events: bool,
    read_error: Option<i32>,
    write_error: Option<i32>,
    restore_error: Option<i32>,
    sound_error: Option<i32>,
    model_error: Option<i32>,
    gun_key: Option<u64>,
    gun_name: Option<String>,
    gun_names: Option<Vec<String>>,
    named_models: Option<Vec<NamedModel>>,
    part_bounds: BTreeMap<u64, GunBounds>,
    attach_pose: Option<GunPose>,
    attach_missing: Option<&'static str>,
    attach_fail_at_part_count: Option<usize>,
    laser_hit: Option<[f32; 3]>,
    laser_err: Option<AttachError>,
    fail_spawn_key: Option<u64>,
    fail_free: bool,
    poses: BTreeMap<usize, GunPose>,
    spawned_parts: Vec<(String, u64, usize, GunPose)>,
    updated_parts: Vec<(usize, GunPose)>,
    freed_parts: Vec<usize>,
    next_part: usize,
    weapon_reads: usize,
    poll_events_calls: usize,
    gun_name_calls: usize,
    gun_model_key_calls: usize,
    key_queries: [u32; 16],
    key_query_count: usize,
    optic_zooms: Vec<f32>,
    ensure_hooks_calls: Vec<u32>,
    time_ms: u64,
}

fn test_gun_pose(position: [f32; 3]) -> GunPose {
    GunPose {
        right: [1.0, 0.0, 0.0],
        forward: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, 1.0],
        position,
        scale: [1.0, 1.0, 1.0],
    }
}

impl FakeHost {
    fn normal(weapon: WeaponState) -> Self {
        Self {
            equipped: Some(weapon),
            has_weapon: true,
            has_sound: true,
            has_model: true,
            has_events: true,
            gun_model: Some(test_gun_model()),
            gun_key: Some(0x1234_5678_9ABC_DEF0),
            attach_pose: Some(test_gun_pose([0.5, 0.0, 0.0])),
            next_part: 0x50_0000,
            ..Self::default()
        }
    }

    fn pose_for_slot(&mut self, _slot: &str) -> Result<GunPose, AttachError> {
        if let Some(call) = self.attach_missing {
            return Err(AttachError::Missing(call));
        }
        Ok(self
            .attach_pose
            .unwrap_or_else(|| test_gun_pose([0.0, 0.0, 0.0])))
    }

    fn log_text(&self) -> String {
        self.logs
            .iter()
            .map(|(_, message)| message.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn set_key(&mut self, vk: u32, down: bool) {
        self.keys.insert(vk, down);
    }
}

impl Host for FakeHost {
    fn log(&mut self, level: LogLevel, message: &str) {
        self.logs.push((level, message.to_string()));
    }

    fn show_toast(&mut self, text: &str) {
        self.toasts.push(text.to_string());
    }

    fn has_weapon_hook(&self) -> bool {
        self.has_weapon
    }

    fn has_sound_hook(&self) -> bool {
        self.has_sound
    }

    fn has_model_hook(&self) -> bool {
        self.has_model
    }

    fn has_event_hook(&self) -> bool {
        self.has_events
    }

    fn has_camera_hook(&self) -> bool {
        true
    }

    fn optic_zoom(&mut self, factor: f32) {
        self.optic_zooms.push(factor);
    }

    fn ensure_hooks(&mut self, features: u32) {
        self.ensure_hooks_calls.push(features);
    }

    fn gun_names(&mut self) -> Option<Vec<String>> {
        self.gun_names.clone()
    }

    fn weapon_read(&mut self) -> Result<Option<WeaponState>, i32> {
        self.weapon_reads += 1;
        if let Some(code) = self.read_error {
            return Err(code);
        }
        Ok(self.equipped)
    }

    fn weapon_present(&mut self) -> bool {
        if !self.has_weapon {
            return true;
        }
        if self.read_error.is_some() {
            return false;
        }
        self.equipped.as_ref().is_some_and(|state| {
            state.flags & bolt_on_mod::weapon::WEAPON_EQUIPPED != 0 && state.weapon_id != 0
        })
    }

    fn weapon_write(&mut self, state: &WeaponState) -> Result<(), i32> {
        if let Some(code) = self.write_error {
            return Err(code);
        }
        self.writes.push(*state);
        if self.emulate_memory {
            if let Some(equipped) = self.equipped {
                self.saved_weapon.entry(state.weapon_id).or_insert(equipped);
            }
            if let Some(equipped) = self.equipped.as_mut() {
                if equipped.weapon_id == state.weapon_id {
                    *equipped = *state;
                }
            }
        }
        Ok(())
    }

    fn weapon_restore(&mut self, weapon_id: u32) -> Result<(), i32> {
        if let Some(code) = self.restore_error {
            return Err(code);
        }
        self.restores.push(weapon_id);
        if self.emulate_memory {
            if let Some(saved) = self.saved_weapon.remove(&weapon_id) {
                if let Some(equipped) = self.equipped.as_mut() {
                    if equipped.weapon_id == weapon_id {
                        *equipped = saved;
                    }
                }
            }
        }
        Ok(())
    }

    fn sound_play(&mut self, path: &Path, channel: SoundChannel, volume: f32) -> Result<(), i32> {
        if let Some(code) = self.sound_error {
            return Err(code);
        }
        if let Some(cache) = self.sound_cache.as_mut() {
            cache.get(path)?;
        }
        self.sound_play_count += 1;
        if !self.silent_sounds {
            self.sounds.push((path.to_path_buf(), channel, volume));
        }
        Ok(())
    }

    fn sound_stop(&mut self) {
        self.sound_stops += 1;
    }

    fn sound_preload(&mut self, path: &Path) -> Result<(), i32> {
        if let Some(cache) = self.sound_cache.as_mut() {
            cache.get(path)?;
        }
        self.sound_preload_count += 1;
        Ok(())
    }

    fn sound_cache_log(&mut self) -> Vec<String> {
        self.sound_cache
            .as_mut()
            .map(WavCache::take_log)
            .unwrap_or_default()
    }

    fn gun_model(&mut self, _weapon_id: u32) -> Option<GunModel> {
        self.gun_model.clone()
    }

    fn model_swap(&mut self, weapon_id: u32, model: &ModelSwap) -> Result<(), i32> {
        if let Some(code) = self.model_error {
            return Err(code);
        }
        self.models.push((weapon_id, model.clone()));
        Ok(())
    }

    fn poll_events(&mut self) -> u32 {
        self.poll_events_calls += 1;
        self.events.pop_front().unwrap_or(0)
    }

    fn key_down(&mut self, vk: u32) -> bool {
        if self.key_query_count < self.key_queries.len() {
            self.key_queries[self.key_query_count] = vk;
            self.key_query_count += 1;
        }
        *self.keys.get(&vk).unwrap_or(&false)
    }

    fn reset_input_state(&mut self) {
        self.events.clear();
    }

    fn weapon_family(&mut self) -> Option<String> {
        self.family.clone()
    }

    fn gun_pose(&mut self, slot: &str) -> Result<GunPose, AttachError> {
        self.pose_for_slot(slot)
    }

    fn now_ms(&mut self) -> u64 {
        self.time_ms
    }

    fn laser_raycast(
        &mut self,
        _start: [f32; 3],
        _end: [f32; 3],
    ) -> Result<Option<[f32; 3]>, AttachError> {
        if let Some(error) = self.laser_err {
            return Err(error);
        }
        Ok(self.laser_hit)
    }

    fn gun_name(&mut self, _weapon_id: u32) -> Option<String> {
        self.gun_name_calls += 1;
        self.gun_name.clone()
    }

    fn gun_model_key(&mut self, _weapon_id: u32) -> Option<u64> {
        self.gun_model_key_calls += 1;
        self.gun_key
    }

    fn named_models(&mut self) -> Vec<NamedModel> {
        self.named_models
            .clone()
            .unwrap_or_else(model_key::game_model_catalog)
    }

    fn part_model_bounds(&mut self, model_key: u64) -> Option<GunBounds> {
        self.part_bounds.get(&model_key).copied()
    }

    fn lookup_model_box(&mut self, model_key: u64) -> Option<ModelBoxLookup> {
        let bounds = self.part_bounds.get(&model_key).copied().or(Some(GunBounds {
            min: [-0.05, -0.02, -0.02],
            max: [0.05, 0.02, 0.02],
        }));
        Some(ModelBoxLookup {
            model_index: 1 + (model_key & 0xFFFF) as u32,
            handle: 0x7FF6_0000_0000 | (model_key & 0x0FFF),
            bounds,
        })
    }

    fn attach_spawn(
        &mut self,
        slot: &str,
        model_key: u64,
        pose: &GunPose,
    ) -> Result<usize, AttachError> {
        if let Some(call) = self.attach_missing {
            return Err(AttachError::Missing(call));
        }
        if self.attach_fail_at_part_count == Some(self.spawned_parts.len()) {
            return Err(AttachError::Missing("EntityRef16ToEntity"));
        }
        if self.fail_spawn_key == Some(model_key) {
            return Err(AttachError::Code(42));
        }
        let object = self.next_part;
        self.next_part += 1;
        self.poses.insert(object, *pose);
        self.spawned_parts
            .push((slot.to_string(), model_key, object, *pose));
        Ok(object)
    }

    fn attach_update(&mut self, object: usize, pose: &GunPose) -> Result<(), AttachError> {
        if let Some(call) = self.attach_missing {
            return Err(AttachError::Missing(call));
        }
        self.poses.insert(object, *pose);
        self.updated_parts.push((object, *pose));
        Ok(())
    }

    fn attach_free(&mut self, object: usize) -> Result<(), AttachError> {
        if self.fail_free {
            return Err(AttachError::Code(7));
        }
        self.poses.remove(&object);
        self.freed_parts.push(object);
        Ok(())
    }

    fn attach_pose(&mut self, object: usize) -> Option<GunPose> {
        self.poses.get(&object).copied()
    }
}

fn runtime_for(root: &Path, host: &mut FakeHost) -> bolt_on_mod::runtime::Runtime {
    make_runtime(Some(root.to_path_buf()), None, host)
}

fn press_key(host: &mut FakeHost, runtime: &mut bolt_on_mod::runtime::Runtime, vk: u32) {
    host.set_key(vk, true);
    runtime.tick(host);
    host.set_key(vk, false);
    runtime.tick(host);
}

#[test]
fn editor_session_matches_runtime_placements_and_held_gun_box() {
    let _guard = lock_settings();
    let temp = TempRoot::new("editor-session");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.family = Some("rifle".to_string());
    let model = test_gun_model();
    host.gun_model = Some(model.clone());
    let key = model_key::model_key64("w_at_pi_suppressor_01");
    host.part_bounds.insert(
        key,
        GunBounds {
            min: [-0.12, -0.03, -0.03],
            max: [0.13, 0.03, 0.03],
        },
    );
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(!host.models.is_empty());
    let runtime_placements = host.models.last().unwrap().1.placements.clone();
    let session = runtime.build_editor_session(&mut host).unwrap();
    assert_eq!(session.gun.source, PreviewSource::GameBounds);
    assert_eq!(session.gun.bounds, Some(model.bounds));
    assert_eq!(session.gun.family, "rifle");
    assert_eq!(session.placements(), runtime_placements);
    assert_eq!(
        session.preview_parts()[0].model_name.as_deref(),
        Some("w_at_pi_suppressor_01")
    );
    assert_eq!(
        session.preview_parts()[0].model_bounds,
        Some(host.part_bounds[&key])
    );
    assert!(session.preview_parts()[0].uses_game_model());
}

#[test]
fn editor_opens_from_bolt_on_mod_settings_and_logs_preview_source() {
    let _guard = lock_settings();
    let temp = TempRoot::new("editor-open");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut api = FakeApi::default();
    settings::register(&mut api);
    let open = api
        .switches
        .iter()
        .find(|entry| entry.key == settings::KEY_OPEN_EDITOR)
        .unwrap();
    assert!(!(open.get)());
    (open.set)(true);
    assert!(!(open.get)());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(log.contains("editor: gun"), "{log}");
    assert!(
        log.contains("game renderer is not reachable from Mod Settings"),
        "{log}"
    );
    assert!(log.contains("LookupModelByKey"), "{log}");
    bolt_on_mod::editor_win::close();
    runtime.tick(&mut host);
}

#[test]
fn editor_window_failure_keeps_mod_settings_and_fallback_choices_working() {
    let _guard = lock_settings();
    let temp = TempRoot::new("editor-fallback");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.family = Some("rifle".to_string());
    host.gun_model = Some(test_gun_model());
    let key = model_key::model_key64("w_at_pi_suppressor_01");
    host.part_bounds.insert(
        key,
        GunBounds {
            min: [-0.12, -0.03, -0.03],
            max: [0.13, 0.03, 0.03],
        },
    );
    let mut api = FakeApi::default();
    settings::register(&mut api);
    let open = api
        .switches
        .iter()
        .find(|entry| entry.key == settings::KEY_OPEN_EDITOR)
        .unwrap();
    let next_slot = api
        .switches
        .iter()
        .find(|entry| entry.key == settings::KEY_EDITOR_NEXT_SLOT)
        .unwrap();
    let next_part = api
        .switches
        .iter()
        .find(|entry| entry.key == settings::KEY_EDITOR_NEXT_PART)
        .unwrap();
    let stage = api
        .switches
        .iter()
        .find(|entry| entry.key == settings::KEY_EDITOR_STAGE_PART)
        .unwrap();
    let remove = api
        .switches
        .iter()
        .find(|entry| entry.key == settings::KEY_EDITOR_REMOVE_PART)
        .unwrap();
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    (open.set)(true);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(
        log.contains("editor: gun") && log.contains("LookupModelByKey"),
        "{log}"
    );
    if cfg!(not(windows)) {
        assert!(log.contains("window could not be created"), "{log}");
        assert!(log.contains("mod keeps running"), "{log}");
        assert!(
            log.contains("Mod Settings fallback controls are ready"),
            "{log}"
        );
        assert!(runtime.editor_fallback.is_some());
    } else {
        bolt_on_mod::editor_win::close();
        runtime.tick(&mut host);
    }
    if runtime.editor_fallback.is_none() {
        let session = runtime.build_editor_session(&mut host).unwrap();
        runtime.editor_fallback = Some(session);
    }

    // Mod Settings fallback covers the same slots and parts.
    (next_slot.set)(true);
    runtime.tick(&mut host);
    assert_eq!(
        runtime.editor_fallback.as_ref().unwrap().selected_slot(),
        "barrel"
    );
    assert!(host.log_text().contains("editor fallback: slot 2/14 Barrel"));
    (next_part.set)(true);
    runtime.tick(&mut host);
    assert_eq!(
        runtime.editor_fallback.as_ref().unwrap().focused_item_id(),
        Some("barrel.long")
    );
    assert!(host
        .log_text()
        .contains("slot Barrel · part 2/6 Long barrel"));
    (stage.set)(true);
    runtime.tick(&mut host);
    assert!(host
        .log_text()
        .contains("editor fallback: Saved barrel = barrel.long"));
    let saved = fs::read_to_string(temp.path().join("config.toml")).unwrap();
    assert!(saved.contains("barrel = \"barrel.long\""));
    (remove.set)(true);
    runtime.tick(&mut host);
    assert!(host
        .log_text()
        .contains("editor fallback: Removed barrel from config.toml"));
    let saved = fs::read_to_string(temp.path().join("config.toml")).unwrap();
    assert!(!saved.contains("barrel.long"));
    runtime.tick(&mut host);
}

#[test]
fn missing_assets_log_one_editor_error_and_keep_running() {
    let _guard = lock_settings();
    let temp = TempRoot::new("editor-no-assets");
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut api = FakeApi::default();
    settings::register(&mut api);
    let open = api
        .switches
        .iter()
        .find(|entry| entry.key == settings::KEY_OPEN_EDITOR)
        .unwrap();
    let mut runtime = make_runtime(None, None, &mut host);
    runtime.tick(&mut host);
    (open.set)(true);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(
        log.contains("editor: assets or config missing")
            || log.contains("config.toml cannot be edited"),
        "{log}"
    );
    assert!(log.contains("mod keeps running"), "{log}");
    // The menu remains registered and the runtime keeps ticking.
    assert_eq!(api.switches.len(), 17);
    runtime.tick(&mut host);
    let _ = temp;
}

struct SwitchRec {
    group: String,
    key: String,
    label: String,
    help: String,
    get: extern "C" fn() -> bool,
    set: extern "C" fn(bool),
}

#[derive(Default)]
struct FakeApi {
    logs: Vec<String>,
    switches: Vec<SwitchRec>,
    detours: Vec<(usize, usize)>,
    fail_detour: bool,
}

impl PluginApi for FakeApi {
    fn log(&mut self, level: LogLevel, message: &str) {
        self.logs.push(format!("{level:?}: {message}"));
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
        self.switches.push(SwitchRec {
            group: group.to_string(),
            key: key.to_string(),
            label: label.to_string(),
            help: help.to_string(),
            get,
            set,
        });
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
}

#[test]
fn plugin_entry_is_safe_without_bbc_mods() {
    // On Windows the PowerShell test calls the real export with no bbc_mods.dll.
    // Here the entry must simply not panic and must be callable twice.
    bolt_on_mod::bbc_mod_init(0, 0);
    bolt_on_mod::bbc_mod_init(0, 0);
}

#[test]
fn mod_settings_registers_bolt_on_tab() {
    let _guard = lock_settings();
    let mut api = FakeApi::default();
    settings::register(&mut api);
    assert_eq!(api.switches.len(), 17);
    let keys: Vec<&str> = api.switches.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            settings::KEY_ATTACHMENTS,
            settings::KEY_SPAWN_PARTS,
            settings::KEY_SOUNDS,
            settings::KEY_KEYBINDS,
            settings::KEY_SET_CONFIG,
            settings::KEY_SET_STOCK,
            settings::KEY_SET_QUIET,
            settings::KEY_SET_LONG_RANGE,
            settings::KEY_OPEN_EDITOR,
            settings::KEY_RUN_SELFCHECK,
            settings::KEY_STOP_SELFCHECK,
            settings::KEY_DUMP_BOXES,
            settings::KEY_STOP_DUMP_BOXES,
            settings::KEY_EDITOR_NEXT_SLOT,
            settings::KEY_EDITOR_NEXT_PART,
            settings::KEY_EDITOR_STAGE_PART,
            settings::KEY_EDITOR_REMOVE_PART
        ]
    );
    for entry in &api.switches {
        assert_eq!(entry.group, "Bolt-On");
        assert!(!entry.label.is_empty());
        assert!(!entry.help.is_empty());
    }
    let selfcheck_help = &api
        .switches
        .iter()
        .find(|entry| entry.key == settings::KEY_RUN_SELFCHECK)
        .unwrap()
        .help;
    assert!(selfcheck_help.contains("58 non-stock parts"), "{selfcheck_help}");
    let next_slot_help = &api
        .switches
        .iter()
        .find(|entry| entry.key == settings::KEY_EDITOR_NEXT_SLOT)
        .unwrap()
        .help;
    assert!(next_slot_help.contains("all 14 slots"), "{next_slot_help}");
    for label in ["Bipod", "Bayonet", "Flashlight", "Launcher"] {
        assert!(next_slot_help.contains(label), "{label} missing: {next_slot_help}");
    }
    assert!(!next_slot_help.contains("10 slots"), "{next_slot_help}");

    // The callbacks drive Bolt-On's live state.
    (api.switches[0].set)(false);
    assert!(!settings::attachments());
    assert!(!(api.switches[0].get)());
    (api.switches[1].set)(false);
    assert!(!settings::spawn_parts());
    assert!(!(api.switches[1].get)());
    (api.switches[2].set)(false);
    assert!(!settings::sounds());
    (api.switches[3].set)(false);
    assert!(!settings::keybinds());

    // One switch per attachment set, mutually exclusive, saved by BBC-mods.
    assert!((api.switches[4].get)());
    (api.switches[6].set)(true);
    assert_eq!(settings::set_index(), 2);
    assert!(!(api.switches[4].get)());
    assert!(!(api.switches[5].get)());
    assert!((api.switches[6].get)());
    assert!(!(api.switches[7].get)());
    (api.switches[7].set)(true);
    assert_eq!(settings::set_index(), 3);
    assert!((api.switches[7].get)());
    assert!(!(api.switches[6].get)());
    // Turning the active set switch off keeps one set active.
    (api.switches[7].set)(false);
    assert_eq!(settings::set_index(), 3);
    assert!((api.switches[7].get)());
    assert_eq!(SET_NAMES.len(), 4);

    // Open editor is a momentary switch: click queues one open, reads off.
    let open = api
        .switches
        .iter()
        .find(|s| s.key == settings::KEY_OPEN_EDITOR)
        .unwrap();
    assert!(!(open.get)());
    assert!(!settings::take_editor_request());
    (open.set)(true);
    assert!(!(open.get)());
    assert!(settings::take_editor_request());
    assert!(!settings::take_editor_request());
    (open.set)(false);
    assert!(!settings::take_editor_request());

    // Run and stop self-check are momentary switches too.
    let run = api
        .switches
        .iter()
        .find(|s| s.key == settings::KEY_RUN_SELFCHECK)
        .unwrap();
    let stop = api
        .switches
        .iter()
        .find(|s| s.key == settings::KEY_STOP_SELFCHECK)
        .unwrap();
    assert!(!(run.get)());
    assert!(!(stop.get)());
    (run.set)(true);
    assert!(!(run.get)());
    assert!(settings::take_selfcheck_request());
    assert!(!settings::take_selfcheck_request());
    (stop.set)(true);
    assert!(!(stop.get)());
    assert!(settings::take_selfcheck_stop());
    assert!(!settings::take_selfcheck_stop());

    // Dump model boxes and stop dump are momentary switches too.
    let dump = api
        .switches
        .iter()
        .find(|s| s.key == settings::KEY_DUMP_BOXES)
        .unwrap();
    let stop_dump = api
        .switches
        .iter()
        .find(|s| s.key == settings::KEY_STOP_DUMP_BOXES)
        .unwrap();
    assert!(!(dump.get)());
    assert!(!(stop_dump.get)());
    (dump.set)(true);
    assert!(!(dump.get)());
    assert!(settings::take_box_dump_request());
    assert!(!settings::take_box_dump_request());
    (stop_dump.set)(true);
    assert!(!(stop_dump.get)());
    assert!(settings::take_box_dump_stop());
    assert!(!settings::take_box_dump_stop());

    // Editor fallback controls are momentary switches too.
    for (key, take) in [
        (
            settings::KEY_EDITOR_NEXT_SLOT,
            settings::take_editor_next_slot as fn() -> bool,
        ),
        (
            settings::KEY_EDITOR_NEXT_PART,
            settings::take_editor_next_part as fn() -> bool,
        ),
        (
            settings::KEY_EDITOR_STAGE_PART,
            settings::take_editor_stage_part as fn() -> bool,
        ),
        (
            settings::KEY_EDITOR_REMOVE_PART,
            settings::take_editor_remove_part as fn() -> bool,
        ),
    ] {
        let entry = api.switches.iter().find(|s| s.key == key).unwrap();
        assert!(!(entry.get)());
        (entry.set)(true);
        assert!(!(entry.get)());
        assert!(take());
        assert!(!take());
    }
}

#[test]
fn byte_patterns_are_checked_against_a_fake_image_before_patch() {
    let specs = &[
        HookSpec {
            name: "FakeWeapon",
            label: "fake weapon",
            feature: FEATURE_ATTACHMENTS,
            rva: 0x20,
            pattern: "48 8B 05 01 02 03 04 48 85 C0",
            verified: true,
            note: "",
        },
        HookSpec {
            name: "FakeModel",
            label: "fake model",
            feature: FEATURE_MODEL,
            rva: 0x80,
            pattern: "55 48 89 E5 48 83 EC 20",
            verified: true,
            note: "",
        },
        HookSpec {
            name: "FakeLater",
            label: "fake later",
            feature: FEATURE_MODEL,
            rva: 0,
            pattern: "",
            verified: false,
            note: "needs a verified game function",
        },
    ];
    let mut image = vec![0xCCu8; 0x100];
    image[0x20..0x2A].copy_from_slice(&[0x48, 0x8B, 0x05, 1, 2, 3, 4, 0x48, 0x85, 0xC0]);
    image[0x80..0x88].copy_from_slice(&[0x55, 0x48, 0x89, 0xE5, 0x48, 0x83, 0xEC, 0x20]);
    let fake = SliceImage { bytes: &image };
    let mut api = FakeApi::default();
    let report = verify_and_install(
        &mut api,
        &fake,
        0x1_4000_0000,
        specs,
        &[0x1_5000_0000, 0x1_5000_1000, 0],
    );
    assert_eq!(report.verified, vec!["FakeWeapon", "FakeModel"]);
    assert_eq!(report.patched, vec!["FakeWeapon", "FakeModel"]);
    assert_eq!(api.detours, vec![(0x1_4000_0020, 10), (0x1_4000_0080, 8)]);
    assert!(report.unverified.contains(&"FakeLater"));
    assert!(api.logs.join("\n").contains("fake later"));

    // Corrupt one target: it must log plainly and place no patch.
    image[0x81] = 0x90;
    let fake = SliceImage { bytes: &image };
    let mut api = FakeApi::default();
    let report = verify_and_install(
        &mut api,
        &fake,
        0x1_4000_0000,
        specs,
        &[0x1_5000_0000, 0x1_5000_1000, 0],
    );
    assert_eq!(report.verified, vec!["FakeWeapon"]);
    assert!(report.mismatched.contains(&"FakeModel".to_string()));
    assert_eq!(api.detours, vec![(0x1_4000_0020, 10)]);
    let log = api.logs.join("\n");
    assert!(log.contains("fake model scan failed"), "{log}");
    assert!(log.contains("game bytes do not match"), "{log}");
    assert!(log.contains("no patch placed"), "{log}");
}

#[test]
fn fake_image_branch_and_incomplete_instruction_are_handled() {
    let specs = &[
        HookSpec {
            name: "FakeBranch",
            label: "fake branch hook",
            feature: FEATURE_SOUND_EVENTS,
            rva: 0x40,
            pattern: "56 57 55 53 48 85 C9 74 4B 44",
            verified: true,
            note: "",
        },
        HookSpec {
            name: "FakeIncomplete",
            label: "fake incomplete hook",
            feature: FEATURE_ATTACHMENTS,
            rva: 0x100,
            pattern: "41 57 41 56 56 57 55 53 48 83",
            verified: true,
            note: "",
        },
    ];
    let mut image = vec![0x90u8; 0x200];
    // Branch inside the scanned window: four pushes, test, short je, then a
    // 6-byte instruction whose first byte completes the 10-byte pattern.
    image[0x40..0x50].copy_from_slice(&[
        0x56, 0x57, 0x55, 0x53, 0x48, 0x85, 0xC9, 0x74, 0x4B, 0x44, 0x8B, 0x1D, 0, 0, 0, 0,
    ]);
    // Pattern ends mid `sub rsp, ...`; the scanner must take all 12 bytes.
    image[0x100..0x10C].copy_from_slice(&[
        0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28,
    ]);
    let fake = SliceImage { bytes: &image };
    let mut api = FakeApi::default();
    let report = verify_and_install(
        &mut api,
        &fake,
        0x1_4000_0000,
        specs,
        &[0x1_5000_0000, 0x1_5000_1000],
    );
    assert_eq!(report.patched, vec!["FakeBranch", "FakeIncomplete"]);
    assert_eq!(api.detours.len(), 2);
    assert!(
        api.detours[0].1 >= 12,
        "branch window was extended: {:?}",
        api.detours
    );
    assert_eq!(api.detours[1].1, 12);
    assert!(api.logs.join("\n").contains("1 branch(es) relocated"));
}

#[test]
fn config_strips_bom_and_rejects_non_finite_rounds() {
    let bom = parse_config("\u{feff}family = \"rifle\"\nrounds = 30\n[items]\n").unwrap();
    assert_eq!(bom.family, "rifle");
    assert_eq!(bom.rounds, Some(30.0));
    assert!(parse_config("\u{feff}[items]\n").is_err());
    assert!(parse_config("family = \"rifle\"\nrounds = NaN\n[items]\n").is_err());
    assert!(parse_config("family = \"rifle\"\nrounds = inf\n[items]\n").is_err());
    assert!(parse_config("family = \"rifle\"\nrounds = -inf\n[items]\n").is_err());
    assert!(parse_config("\u{feff}[items]\n").is_err());
    let plan = plan_for_items(&BTreeMap::new(), Some(1e300)).unwrap();
    assert_eq!(plan.rounds, Some(u32::MAX));
}

#[test]
fn config_rejects_duplicate_item_slots_and_optic_zoom() {
    let error = parse_config(
        "family = \"rifle\"\n[items]\nmuzzle = \"muzzle.brake\"\nmuzzle = \"muzzle.flashhider\"\n",
    )
    .unwrap_err();
    assert!(error.contains("duplicate item slot `muzzle`"), "{error}");
    let error = parse_config(
        "family = \"rifle\"\n[optic_zoom]\n\"optic.scope4x\" = 2.0\n\"optic.scope4x\" = 3.0\n",
    )
    .unwrap_err();
    assert!(error.contains("duplicate optic `optic.scope4x`"), "{error}");
}

#[test]
fn config_rejects_unknown_gun_id() {
    let error = parse_config(
        "family = \"rifle\"\n[gun_ids]\n\"Mystery Gun\" = \"not-a-gun\"\n",
    )
    .unwrap_err();
    assert!(
        error.contains("unknown gun id `not-a-gun` for `Mystery Gun`"),
        "{error}"
    );
}

#[test]
fn keybind_defaults_and_parsing() {
    assert_eq!(
        DEFAULT_KEYS,
        [0x70, 0x71, 0x72, 0x74, 0x76, 0x78, 0x79]
    ); // F1, F2, F3, F5, F7, F9, F10
    let defaults = parse_keybinds("");
    assert_eq!(defaults.keys, DEFAULT_KEYS);
    assert!(defaults.warnings.is_empty());

    // Game defaults plus BBC-mods mod keys (F4 First Person, F6 Custom Radio).
    let taken = [
        "W",
        "A",
        "S",
        "D",
        "SHIFT",
        "ENTER",
        "SPACE",
        "R",
        "BACKSPACE",
        "F",
        "E",
        "TAB",
        "Q",
        "CTRL",
        "C",
        "V",
        "ESC",
        "P",
        "M",
        "Z",
        "X",
        "UP",
        "DOWN",
        "LEFT",
        "RIGHT",
        "1",
        "2",
        "3",
        "4",
        "F4",
        "F6",
        "HOME",
        "END",
        "PAGEUP",
        "PAGEDOWN",
        "[",
        "]",
    ];
    for name in taken {
        for vk in DEFAULT_KEYS {
            assert_ne!(
                parse_vk(name),
                Some(vk),
                "default key 0x{vk:02X} clashes with {name}"
            );
        }
    }

    let custom = parse_keybinds(
        "# comment\n; another\nopen_editor = F1\ntoggle=G\nreload = 0x7B\nstand_in_model = 0xCBDE_FCAE_0147_919B\nunknown = F2\nopen_editor = NOPE\n",
    );
    assert_eq!(custom.keys[0], 0x70);
    assert_eq!(custom.keys[1], b'G' as u32);
    assert_eq!(custom.keys[2], 0x7B);
    assert_eq!(custom.stand_in_model, Some(0xCBDE_FCAE_0147_919B));
    assert_eq!(parse_model_key("auto"), None);
    assert_eq!(parse_model_key("12345"), Some(12345));
    assert_eq!(
        parse_keybinds("stand_in_model = nope\n").stand_in_model,
        None
    );
    assert!(parse_keybinds("stand_in_model = nope\n")
        .warnings
        .iter()
        .any(|w| w.contains("bad model key")));
    assert!(custom.warnings.iter().any(|w| w.contains("unknown action")));
    assert!(custom.warnings.iter().any(|w| w.contains("unknown key")));

    let f8 = parse_keybinds("toggle = F8\n");
    assert_eq!(f8.keys[1], DEFAULT_KEYS[1]);
    assert!(f8.warnings.iter().any(|w| w.contains("F8")));

    // F9 is the quick-test cycle and F10 the stats readout; neither clashes
    // with F1 to F8.
    assert_eq!(parse_vk("F9"), Some(0x78));
    assert_eq!(parse_vk("F10"), Some(0x79));
    assert!(DEFAULT_KEYS.iter().all(|vk| *vk != 0x77));
    for (i, key) in DEFAULT_KEYS.iter().enumerate() {
        for other in &DEFAULT_KEYS[i + 1..] {
            assert_ne!(key, other, "default keys must not clash");
        }
    }
    let quick = parse_keybinds("quick_cycle = F11\n");
    assert_eq!(quick.keys[5], 0x7A);
    let stats = parse_keybinds("stats_readout = F11\n");
    assert_eq!(stats.keys[6], 0x7A);
    let shipped_keys_path = repo_root().join("bolt-on-keys.ini");
    let shipped_keys_text = fs::read_to_string(&shipped_keys_path).unwrap();
    for optional in [
        "toggle =",
        "selfcheck =",
        "dump_boxes =",
        "editor_photo =",
        "editor_card =",
        "editor_background =",
        "editor_zoom_in =",
        "editor_zoom_out =",
    ] {
        assert!(
            !shipped_keys_text
                .lines()
                .any(|line| line.trim_start().starts_with(optional)),
            "fallback still lists optional key `{optional}`"
        );
    }
    for core in [
        "open_editor = F1",
        "reload = F3",
        "mod_toggle = F8",
        "quick_cycle = F9",
        "stats_readout = F10",
        "editor_stage = Enter",
        "editor_remove = Backspace",
        "editor_compare = C",
        "editor_save = S",
        "editor_escape = Esc",
    ] {
        assert!(
            shipped_keys_text.contains(core),
            "fallback missing core key `{core}`"
        );
    }
    let shipped_keys = load_keybinds(Some(&shipped_keys_path));
    assert_eq!(shipped_keys.keys[5], 0x78);
    assert_eq!(shipped_keys.keys[6], 0x79);
    assert!(
        shipped_keys.warnings.is_empty(),
        "{:?}",
        shipped_keys.warnings
    );
    assert_eq!(shipped_keys.editor, bolt_on_mod::config::EditorKeys::default());
    assert_eq!(shipped_keys.editor.photo, b'P' as u32);
    assert_eq!(shipped_keys.editor.card, b'L' as u32);
    assert_eq!(shipped_keys.editor.background, b'B' as u32);
    assert_eq!(shipped_keys.editor.stage, 0x0D);
    assert_eq!(shipped_keys.editor.save, b'S' as u32);
    assert_eq!(parse_vk("+"), Some(0xBB));
    assert_eq!(parse_vk("-"), Some(0xBD));
    let editor_custom = parse_keybinds(
        "editor_up = Up\neditor_down = Down\neditor_left = Left\neditor_right = Right\n\
         editor_stage = Enter\neditor_remove = Backspace\n\
         editor_compare = C\neditor_photo = Q\neditor_card = L\neditor_background = B\n\
         editor_save = S\neditor_escape = Esc\neditor_zoom_in = +\neditor_zoom_out = -\n",
    );
    assert!(
        editor_custom.warnings.is_empty(),
        "{:?}",
        editor_custom.warnings
    );
    assert_eq!(editor_custom.editor.photo, b'Q' as u32);
    assert_eq!(editor_custom.editor.card, b'L' as u32);
    let editor_bad = parse_keybinds("editor_bad = F2\neditor_photo = NOPE\n");
    assert!(editor_bad
        .warnings
        .iter()
        .any(|w| w.contains("unknown action") && w.contains("editor_bad")));
    assert!(editor_bad
        .warnings
        .iter()
        .any(|w| w.contains("unknown key") && w.contains("editor_photo")));
    let quick_clash = parse_keybinds("quick_cycle = F1\n");
    assert_eq!(quick_clash.keys[5], DEFAULT_KEYS[5]);
    assert!(quick_clash
        .warnings
        .iter()
        .any(|w| w.contains("`quick_cycle` cannot use key 0x70")));
    let stats_clash = parse_keybinds("stats_readout = F9\n");
    assert_eq!(stats_clash.keys[6], DEFAULT_KEYS[6]);
    assert!(stats_clash
        .warnings
        .iter()
        .any(|w| w.contains("`stats_readout` cannot use key 0x78")));

    let clash = parse_keybinds("open_editor = F1\ntoggle = F1\n");
    assert_eq!(clash.keys[1], DEFAULT_KEYS[1]);
    assert!(
        clash.warnings
            .iter()
            .any(|w| w.contains("`toggle` cannot use key 0x70")),
        "{:?}",
        clash.warnings
    );
    let editor_clash = parse_keybinds("editor_photo = F1\n");
    assert_eq!(editor_clash.editor.photo, b'P' as u32);
    assert!(
        editor_clash
            .warnings
            .iter()
            .any(|w| w.contains("`editor_photo` cannot use key 0x70")),
        "{:?}",
        editor_clash.warnings
    );
    assert_eq!(parse_vk("f12"), Some(0x7B));
    assert_eq!(parse_vk("space"), Some(0x20));
    assert_eq!(parse_vk("nope"), None);
}

#[test]
fn quick_cycle_steps_slots_in_order_and_wraps() {
    let _guard = lock_settings();
    let temp = TempRoot::new("quick-cycle-order");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let f9 = DEFAULT_KEYS[5];
    let expected = [
        ("muzzle", "muzzle.suppressor", "Muzzle: Suppressor"),
        ("barrel", "barrel.long", "Barrel: Long barrel"),
        ("optic", "optic.reddot", "Optic: Red dot"),
        (
            "underbarrel",
            "underbarrel.angled",
            "Underbarrel: Angled grip",
        ),
        ("laser", "laser.dbla", "Laser: DBLA laser"),
        (
            "magazine",
            "magazine.extended",
            "Magazine: Extended magazine",
        ),
        ("stock", "stock.heavy", "Stock: Heavy stock"),
        ("ammo", "ammo.ap", "Ammo: Armour piercing"),
        ("charm", "charm.brass-olive", "Charm: Brass olive"),
        ("paint", "paint.olive", "Paint: Olive paint"),
        ("bipod", "bipod.harris", "Bipod: Harris bipod"),
        ("bayonet", "bayonet.blade", "Bayonet: Bayonet blade"),
        ("flashlight", "flashlight.torch", "Flashlight: Rail flashlight"),
        ("grenade_launcher", "grenade_launcher.m203", "Launcher: M203 launcher"),
        ("muzzle", "muzzle.oilcan", "Muzzle: Oil-can suppressor"),
    ];
    for (index, (slot, item, toast)) in expected.iter().enumerate() {
        let writes_before = host.writes.len();
        let models_before = host.models.len();
        press_key(&mut host, &mut runtime, f9);
        assert!(
            host.writes.len() > writes_before,
            "press {index} did not write stats"
        );
        assert!(
            host.models.len() > models_before,
            "press {index} did not swap the model"
        );
        let slot_index = bolt_on_mod::config::slot_index(slot).unwrap();
        assert_eq!(
            host.writes.last().unwrap().slot_text(slot_index),
            *item,
            "press {index} slot {slot}"
        );
        assert_eq!(
            host.toasts.last().map(String::as_str),
            Some(*toast),
            "press {index} on-screen line"
        );
        if *slot == "optic" {
            assert_eq!(host.optic_zooms.last().copied(), Some(1.2));
        }
        let saved = fs::read_to_string(temp.path().join("config.toml")).unwrap();
        assert!(
            saved.contains(&format!("{slot} = \"{item}\"")),
            "press {index} did not save {slot}: {saved}"
        );
    }
}

#[test]
fn quick_cycle_applies_stats_model_sound_and_survives_reload_and_f8() {
    let _guard = lock_settings();
    let temp = TempRoot::new("quick-cycle-apply");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);

    press_key(&mut host, &mut runtime, DEFAULT_KEYS[5]);
    let write = host.writes.last().expect("F9 did not write");
    assert_eq!(write.slot_text(0), "muzzle.suppressor");
    assert!((write.stats[0] - 92.0).abs() < 0.001, "damage stat");
    let model = &host.models.last().expect("F9 did not swap model").1;
    assert!(model
        .placements
        .iter()
        .any(|part| part.slot == "muzzle" && part.item == "muzzle.suppressor"));

    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    let shot = host
        .sounds
        .iter()
        .rev()
        .find(|(_, channel, _)| *channel == SoundChannel::Shot)
        .expect("F9 did not update the shot sound");
    assert!(
        shot.0.ends_with("generated/suppressed.wav"),
        "shot sound: {:?}",
        shot.0
    );

    // F3 reload reads the saved config.toml choice.
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    assert_eq!(
        host.writes.last().unwrap().slot_text(0),
        "muzzle.suppressor"
    );
    assert!(host.log_text().contains("reload:"), "{}", host.log_text());

    // F8 off still restores stock and the stock optic zoom.
    let restores_before = host.restores.len();
    press_key(&mut host, &mut runtime, 0x77);
    assert!(host.restores.len() > restores_before);
    assert_eq!(host.restores.last().copied(), Some(7));
    assert_eq!(host.optic_zooms.last().copied(), Some(1.0));
    assert!(fs::read_to_string(temp.path().join("config.toml"))
        .unwrap()
        .contains("muzzle = \"muzzle.suppressor\""));
    press_key(&mut host, &mut runtime, 0x77);
    assert_eq!(
        host.writes.last().unwrap().slot_text(0),
        "muzzle.suppressor"
    );
}

#[test]
fn quick_cycle_is_noop_when_off_no_gun_or_not_allowed() {
    let _guard = lock_settings();
    let stock = "family = \"rifle\"\nrounds = 30\n[items]\n";

    let temp = TempRoot::new("quick-cycle-off");
    make_package(temp.path());
    fs::write(temp.path().join("config.toml"), stock).unwrap();
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 0\nonly_listed = 0\n\n[guns]\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[5]);
    assert_eq!(
        fs::read_to_string(temp.path().join("config.toml")).unwrap(),
        stock
    );
    assert!(host.toasts.is_empty());
    assert!(host.writes.is_empty());

    let temp = TempRoot::new("quick-cycle-no-gun");
    make_package(temp.path());
    fs::write(temp.path().join("config.toml"), stock).unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.equipped = None;
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[5]);
    assert_eq!(
        fs::read_to_string(temp.path().join("config.toml")).unwrap(),
        stock
    );
    assert!(host.toasts.is_empty());

    let temp = TempRoot::new("quick-cycle-not-allowed");
    make_package(temp.path());
    fs::write(temp.path().join("config.toml"), stock).unwrap();
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 1\nonly_listed = 1\n\n[guns]\nSome Other Gun = 1\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(!runtime.gun_allowed);
    let writes_before = host.writes.len();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[5]);
    assert_eq!(
        fs::read_to_string(temp.path().join("config.toml")).unwrap(),
        stock
    );
    assert!(host.toasts.is_empty());
    assert_eq!(host.writes.len(), writes_before);
}

#[test]
fn quick_cycle_skips_family_misses_and_blocked_conflicts() {
    let mut items = BTreeMap::new();
    let mut cursor = 0;
    let mut seen = Vec::new();
    for _ in 0..7 {
        let step = quick_cycle_step("pistol", &items, cursor).unwrap();
        seen.push(step.slot);
        items.insert(step.slot.to_string(), step.item.to_string());
        cursor = step.next_slot;
    }
    assert_eq!(
        seen,
        vec!["muzzle", "optic", "magazine", "ammo", "charm", "paint", "flashlight"]
    );
    let wrap = quick_cycle_step("pistol", &items, cursor).unwrap();
    assert_eq!(wrap.slot, "muzzle");
    assert_eq!(wrap.item, "muzzle.oilcan");

    let mut rifle = BTreeMap::new();
    rifle.insert("barrel".to_string(), "barrel.short".to_string());
    let step = quick_cycle_step("rifle", &rifle, 3).unwrap();
    assert_eq!(step.slot, "underbarrel");
    assert_eq!(step.item, "underbarrel.angled");
    rifle.insert("underbarrel".to_string(), "underbarrel.angled".to_string());
    let step = quick_cycle_step("rifle", &rifle, 3).unwrap();
    assert_eq!(step.item, "underbarrel.vertical");
}

#[test]
fn stats_readout_logs_full_block_with_stock_fitted_and_diff() {
    let _guard = lock_settings();
    let temp = TempRoot::new("stats-readout-block");
    make_package(temp.path());
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 1\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nbarrel = \"barrel.long\"\noptic = \"optic.scope4x\"\nammo = \"ammo.hollow\"\n",
    )
    .unwrap();
    let weapon = WeaponState {
        raw_damage_min: 15.0,
        ..WeaponState::stock(0x1CDD_313E, 30)
    };
    let mut host = FakeHost::normal(weapon);
    host.gun_name = Some("Hillinger Heathen".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let toasts_before = host.toasts.len();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[6]);
    assert_eq!(host.toasts.len(), toasts_before + 1);
    assert_eq!(
        host.toasts.last().map(String::as_str),
        Some("Stats: Hillinger Heathen -> log")
    );
    let expected = [
        "stats readout: Hillinger Heathen",
        "build: Muzzle=Suppressor | Barrel=Long barrel | Optic=Scope 4x | Underbarrel=empty | Laser=empty | Magazine=empty | Stock=empty | Ammo=Hollow point | Charm=empty | Paint=empty | Bipod=empty | Bayonet=empty | Flashlight=empty | Launcher=empty",
        "menu stats (0-10):",
        "  Damage: stock 5.00, fitted 5.70, diff +0.70",
        "  Accuracy: stock 6.20, fitted 7.00, diff +0.80",
        "  Handling: stock 5.80, fitted 4.30, diff -1.50",
        "  Range: stock 6.20, fitted 6.40, diff +0.20",
        "raw damage per shot:",
        "  Raw damage: stock 30.00, fitted 30.84, diff +0.84",
        "  Min raw damage: stock 15.00, fitted 15.42, diff +0.42",
        "optic zoom: 4.00",
    ]
    .join("\n");
    let block = host
        .logs
        .iter()
        .rev()
        .find(|(_, message)| message.starts_with("stats readout:"))
        .map(|(_, message)| message.as_str())
        .expect("F10 did not write a stats block");
    assert_eq!(block, expected);
}

#[test]
fn part_effects_tune_game_stats_editor_f10_and_f3_reload() {
    let _guard = lock_settings();
    let temp = TempRoot::new("part-effects-runtime");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\noptic = \"optic.scope4x\"\n",
    )
    .unwrap();
    let settings_path = temp.path().join("settings.ini");
    let settings = "mod_enabled = 1\nonly_listed = 0\n\n[guns]\nHillinger Heathen = 1\n\n[part_effects]\n; tune the suppressor\nmuzzle.suppressor = damage=2 accuracy=1 handling=0.5 range=1 plan_damage=20 plan_range=30\noptic.scope4x = zoom=2\n";
    fs::write(&settings_path, settings).unwrap();
    let weapon = WeaponState {
        raw_damage_min: 15.0,
        ..WeaponState::stock(0x1CDD_313E, 30)
    };
    let mut host = FakeHost::normal(weapon);
    host.gun_name = Some("Hillinger Heathen".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);

    let write = host.writes.last().expect("tuned part was not applied");
    assert_eq!(write.slot_text(0), "muzzle.suppressor");
    assert!((write.game.damage - 7.0).abs() < 0.001, "tuned menu damage");
    assert!((write.game.accuracy - 6.0).abs() < 0.001, "tuned accuracy");
    assert!((write.game.handling - 5.5).abs() < 0.001, "tuned handling");
    assert!((write.game.range - 6.0).abs() < 0.001, "tuned range");
    assert!((write.game.raw_damage - 27.0).abs() < 0.001, "tuned raw damage");
    assert!((write.stats[0] - 120.0).abs() < 0.001, "tuned plan damage");
    // Suppressor tuned +30, plus scope4x built-in +25.
    assert!((write.stats[4] - 155.0).abs() < 0.001, "tuned plan range");
    assert!((write.stats[10] - 2.0).abs() < 0.001, "tuned optic zoom");
    assert_eq!(host.optic_zooms.last().copied(), Some(2.0));

    // F10 readout uses the same tuned values.
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[6]);
    let block = host
        .logs
        .iter()
        .rev()
        .find(|(_, message)| message.starts_with("stats readout:"))
        .map(|(_, message)| message.as_str())
        .expect("F10 did not write a stats block");
    for expected in [
        "  Damage: stock 5.00, fitted 7.00, diff +2.00",
        "  Accuracy: stock 6.20, fitted 7.20, diff +1.00",
        "  Handling: stock 5.80, fitted 6.30, diff +0.50",
        "  Range: stock 6.20, fitted 7.20, diff +1.00",
        "  Raw damage: stock 30.00, fitted 32.40, diff +2.40",
        "optic zoom: 2.00",
    ] {
        assert!(block.contains(expected), "missing `{expected}` in:\n{block}");
    }

    // Edit settings.ini, add a bad line, then F3 reload picks up the edit.
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[guns]\nHillinger Heathen = 1\n\n[part_effects]\nmuzzle.suppressor = damage=4 accuracy=1 handling=0.5 range=1 plan_damage=40 plan_range=30\noptic.scope4x = zoom=4\nnot.a.part = damage=1\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    let write = host.writes.last().expect("F3 did not reapply tuned part");
    assert!((write.game.damage - 9.0).abs() < 0.001, "F3 damage");
    assert!((write.game.raw_damage - 29.0).abs() < 0.001, "F3 raw");
    assert!((write.stats[0] - 140.0).abs() < 0.001, "F3 plan damage");
    assert!((write.stats[10] - 4.0).abs() < 0.001, "F3 zoom");
    assert_eq!(host.optic_zooms.last().copied(), Some(4.0));
    assert!(
        host.log_text().contains("unknown part") && host.log_text().contains("not.a.part"),
        "missing warning in:\n{}",
        host.log_text()
    );
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[6]);
    let block = host
        .logs
        .iter()
        .rev()
        .find(|(_, message)| message.starts_with("stats readout:"))
        .map(|(_, message)| message.as_str())
        .expect("F10 after reload did not write a stats block");
    assert!(block.contains("  Damage: stock 5.00, fitted 9.00, diff +4.00"), "{block}");
    assert!(block.contains("optic zoom: 4.00"), "{block}");
}

#[test]
fn part_effects_absent_or_missing_field_keep_builtin_defaults() {
    let _guard = lock_settings();
    let config = "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n";

    // Old settings.ini without [part_effects]: untouched built-in behaviour.
    let old = TempRoot::new("part-effects-old");
    make_package(old.path());
    fs::write(old.path().join("config.toml"), config).unwrap();
    fs::write(
        old.path().join("settings.ini"),
        "mod_enabled = 1\nonly_listed = 0\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(old.path(), &mut host);
    runtime.tick(&mut host);
    let write = host.writes.last().expect("old settings did not apply");
    assert!((write.game.damage - 4.7).abs() < 0.001);
    assert!((write.game.accuracy - 5.3).abs() < 0.001);
    assert!((write.game.handling - 4.6).abs() < 0.001);
    assert!((write.game.range - 4.2).abs() < 0.001);
    assert!((write.game.raw_damage - 24.7).abs() < 0.001);
    assert!((write.stats[0] - 92.0).abs() < 0.001);
    assert!((write.stats[4] - 88.0).abs() < 0.001);

    // One tuned field: other menu and plan fields stay built-in.
    let partial = TempRoot::new("part-effects-partial");
    make_package(partial.path());
    fs::write(partial.path().join("config.toml"), config).unwrap();
    fs::write(
        partial.path().join("settings.ini"),
        "mod_enabled = 1\nonly_listed = 0\n\n[part_effects]\nmuzzle.suppressor = damage=1\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(partial.path(), &mut host);
    runtime.tick(&mut host);
    let write = host.writes.last().expect("partial settings did not apply");
    assert!((write.game.damage - 6.0).abs() < 0.001, "tuned damage");
    assert!((write.game.accuracy - 5.3).abs() < 0.001, "built-in accuracy");
    assert!((write.game.handling - 4.6).abs() < 0.001, "built-in handling");
    assert!((write.game.range - 4.2).abs() < 0.001, "built-in range");
    assert!((write.game.raw_damage - 26.0).abs() < 0.001, "tuned raw");
    assert!((write.stats[0] - 92.0).abs() < 0.001, "built-in plan damage");
    assert!((write.stats[4] - 88.0).abs() < 0.001, "built-in plan range");
}

#[test]
fn part_effects_removed_on_f3_reload_returns_to_builtin_defaults() {
    let _guard = lock_settings();
    let temp = TempRoot::new("part-effects-reload-remove");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\noptic = \"optic.scope4x\"\n",
    )
    .unwrap();
    let settings_path = temp.path().join("settings.ini");
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[part_effects]\nmuzzle.suppressor = damage=2\noptic.scope4x = zoom=2\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let write = host.writes.last().expect("tuned part was not applied");
    assert!((write.game.damage - 7.0).abs() < 0.001, "tuned damage");
    assert!((write.stats[10] - 2.0).abs() < 0.001, "tuned zoom");

    // Remove [part_effects] and reload with F3: built-in defaults return.
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    let write = host.writes.last().expect("F3 did not reapply built-in stats");
    assert!((write.game.damage - 4.7).abs() < 0.001, "built-in damage");
    assert!((write.game.accuracy - 5.3).abs() < 0.001, "built-in accuracy");
    assert!((write.game.handling - 4.6).abs() < 0.001, "built-in handling");
    assert!((write.game.range - 4.2).abs() < 0.001, "built-in range");
    assert!((write.game.raw_damage - 24.7).abs() < 0.001, "built-in raw");
    assert!((write.stats[0] - 92.0).abs() < 0.001, "built-in plan damage");
    // Suppressor -12 plus scope4x built-in +25.
    assert!((write.stats[4] - 113.0).abs() < 0.001, "built-in plan range");
    assert!((write.stats[10] - 4.0).abs() < 0.001, "built-in zoom");
}

#[test]
fn part_effects_bad_lines_warn_without_zeroing_stats() {
    let _guard = lock_settings();
    let temp = TempRoot::new("part-effects-bad");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 1\nonly_listed = 0\n\n[part_effects]\nnot.a.part = damage=3\nmuzzle.suppressor = damage=oops accuracy=99 handling=nan bogus=4\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let warnings: Vec<&str> = host
        .logs
        .iter()
        .filter(|(level, _)| *level == LogLevel::Warn)
        .map(|(_, message)| message.as_str())
        .collect();
    let joined = warnings.join("\n");
    assert!(joined.contains("unknown part") && joined.contains("not.a.part"), "{joined}");
    assert!(joined.contains("bad number") && joined.contains("oops"), "{joined}");
    assert!(joined.contains("bad number") && joined.contains("nan"), "{joined}");
    assert!(joined.contains("unknown field") && joined.contains("bogus"), "{joined}");
    assert!(joined.contains("clamped"), "{joined}");
    let write = host.writes.last().expect("bad settings must not stop stats");
    assert!((write.game.damage - 4.7).abs() < 0.001, "bad number keeps default");
    assert!((write.game.accuracy - 10.0).abs() < 0.001, "accuracy clamped to bar max");
    assert!((write.game.handling - 4.6).abs() < 0.001, "nan keeps default");
    assert!((write.game.range - 4.2).abs() < 0.001);
    assert!((write.game.raw_damage - 24.7).abs() < 0.001);
    assert!((write.stats[0] - 92.0).abs() < 0.001, "built-in plan damage");
    assert!((write.stats[4] - 88.0).abs() < 0.001, "built-in plan range");
}

#[test]
fn stats_readout_missing_gun_and_quiet_noop_cases() {
    let _guard = lock_settings();
    let stock = "family = \"rifle\"\nrounds = 30\n[items]\n";

    let temp = TempRoot::new("stats-readout-missing");
    make_package(temp.path());
    fs::write(temp.path().join("config.toml"), stock).unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(0xDEAD_BEEF, 30));
    host.gun_name = Some("Unknown Test Gun".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[6]);
    assert!(host
        .logs
        .iter()
        .any(|(_, message)| message
            == "stats readout: \"Unknown Test Gun\" is not in the weapon database; no stats logged"));
    assert!(!host.log_text().contains("Damage: stock"));
    assert_eq!(
        host.toasts.last().map(String::as_str),
        Some("Stats: Unknown Test Gun not in database")
    );

    let temp = TempRoot::new("stats-readout-off");
    make_package(temp.path());
    fs::write(temp.path().join("config.toml"), stock).unwrap();
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 0\nonly_listed = 0\n\n[guns]\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(0x1CDD_313E, 30));
    host.gun_name = Some("Hillinger Heathen".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let logs_before = host.logs.len();
    let toasts_before = host.toasts.len();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[6]);
    assert_eq!(host.logs.len(), logs_before);
    assert_eq!(host.toasts.len(), toasts_before);

    let temp = TempRoot::new("stats-readout-no-gun");
    make_package(temp.path());
    fs::write(temp.path().join("config.toml"), stock).unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(0x1CDD_313E, 30));
    host.equipped = None;
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let logs_before = host.logs.len();
    let toasts_before = host.toasts.len();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[6]);
    assert_eq!(host.logs.len(), logs_before);
    assert_eq!(host.toasts.len(), toasts_before);

    let temp = TempRoot::new("stats-readout-not-allowed");
    make_package(temp.path());
    fs::write(temp.path().join("config.toml"), stock).unwrap();
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 1\nonly_listed = 1\n\n[guns]\nSome Other Gun = 1\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(0x1CDD_313E, 30));
    host.gun_name = Some("Duke 556".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(!runtime.gun_allowed);
    let logs_before = host.logs.len();
    let toasts_before = host.toasts.len();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[6]);
    assert_eq!(host.logs.len(), logs_before);
    assert_eq!(host.toasts.len(), toasts_before);
}

#[test]
fn stats_readout_omits_zoom_without_optic() {
    let _guard = lock_settings();
    let temp = TempRoot::new("stats-readout-no-optic");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(0x1CDD_313E, 30));
    host.gun_name = Some("Hillinger Heathen".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[6]);
    let block = host
        .logs
        .iter()
        .rev()
        .find(|(_, message)| message.starts_with("stats readout:"))
        .map(|(_, message)| message.as_str())
        .expect("F10 did not write a stats block");
    assert!(block.contains("Optic=empty"), "{block}");
    assert!(block.ends_with("optic zoom: none"), "{block}");
    assert!(!block.contains("reticle:"), "{block}");
    assert!(block.contains("  Damage: stock 5.00, fitted 4.70, diff -0.30"), "{block}");
    assert!(block.contains("  Raw damage: stock 30.00, fitted 29.64, diff -0.36"), "{block}");
}

#[test]
fn stock_sights_and_non_optic_overrides_never_change_zoom() {
    let _guard = lock_settings();
    let temp = TempRoot::new("stock-optic-no-zoom");
    make_package(temp.path());
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 1\nonly_listed = 0\n[part_effects]\noptic.irons = zoom=4\nmuzzle.brake = zoom=4\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\noptic = \"optic.irons\"\nmuzzle = \"muzzle.brake\"\n[optic_zoom]\n\"optic.irons\" = 4.0\n\"optic.reddot\" = 4.0\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let write = host.writes.last().expect("no weapon write");
    assert!((write.stats[10] - 1.0).abs() < 0.001, "stock optic zoom {}", write.stats[10]);
    assert!(
        host.optic_zooms.iter().all(|zoom| (*zoom - 1.0).abs() < 0.001),
        "zoom calls: {:?}",
        host.optic_zooms
    );
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[6]);
    let block = host
        .logs
        .iter()
        .rev()
        .find(|(_, message)| message.starts_with("stats readout:"))
        .map(|(_, message)| message.as_str())
        .expect("F10 did not write a stats block");
    assert!(block.ends_with("optic zoom: none"), "{block}");

    // With no optic fitted, an [optic_zoom] row and a non-optic override stay at 1.
    let loaded = parse_and_plan(
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.brake\"\n[optic_zoom]\n\"optic.reddot\" = 4.0\n",
    )
    .unwrap();
    assert!((loaded.plan.stats[10] - 1.0).abs() < 0.001);
}

#[test]
fn wav_validation_and_base_sounds_load() {
    let root = repo_root();
    let base_shot = root.join("assets/sounds/base/shot.wav");
    let base_reload = root.join("assets/sounds/base/reload.wav");
    let shot_before = fs::read(&base_shot).unwrap();
    let reload_before = fs::read(&base_reload).unwrap();
    let bank = SoundBank::load(&root, None);
    let shot_specs = SOUND_TABLE
        .iter()
        .filter(|spec| spec.source == SourceKind::Shot)
        .count();
    let reload_specs = SOUND_TABLE
        .iter()
        .filter(|spec| spec.source == SourceKind::Reload)
        .count();
    assert_eq!(
        bank.shot_file_count(),
        shot_specs,
        "warnings: {:?}",
        bank.warnings
    );
    assert_eq!(bank.cases.len(), shot_specs);
    assert_eq!(bank.reload_file_count(), reload_specs);
    assert_eq!(bank.reload_cases.len(), reload_specs);
    assert!(bank
        .reload_base
        .as_ref()
        .unwrap()
        .ends_with("base/reload.wav"));
    for file in bank.cases.values() {
        let info = validate_wav(file).unwrap();
        assert_eq!(info.bits, 16);
        assert_eq!(info.channels, 1);
        assert_eq!(info.sample_rate, 22050);
        assert!(file.ends_with("generated/") || file.to_string_lossy().contains("generated"));
    }
    assert!(bank.shot_path("plain", 1).is_none());
    assert!(bank
        .shot_path("suppressed", 4)
        .unwrap()
        .ends_with("generated/suppressed.wav"));
    assert!(bank.reload_path(1).unwrap().ends_with("base/reload.wav"));
    assert_eq!(
        fs::read(&base_shot).unwrap(),
        shot_before,
        "base shot changed"
    );
    assert_eq!(
        fs::read(&base_reload).unwrap(),
        reload_before,
        "base reload changed"
    );

    let temp = TempRoot::new("badwav");
    fs::write(temp.path().join("bad.wav"), b"not a wav").unwrap();
    assert!(validate_wav(&temp.path().join("bad.wav")).is_err());
    fs::write(temp.path().join("short.wav"), b"RIFFxxxxWAVE").unwrap();
    assert!(validate_wav(&temp.path().join("short.wav")).is_err());
}

#[test]
fn each_recipe_writes_a_wav_with_balanced_level_and_safe_peak() {
    let root = repo_root();
    let base_path = root.join("assets/sounds/base/shot.wav");
    let base = test_wav_samples(&base_path);
    let base_zcr = zero_crossings(&base);
    let base_rms = rms(&base);
    let base_lu = loudness_lu(&base, 22050);
    let ceiling = 10f32.powf(-1.0 / 20.0);
    let bank = SoundBank::load(&root, None);
    for spec in SOUND_TABLE {
        let path = match spec.source {
            SourceKind::Shot => bank.shot_path(spec.case_id, 1).unwrap(),
            SourceKind::Reload => bank.reload_path_for(Some(spec.case_id), 1).unwrap(),
        };
        assert!(
            path.ends_with(format!("generated/{}.wav", spec.case_id)),
            "{}",
            spec.case_id
        );
        let samples = test_wav_samples(&path);
        assert!(validate_wav(&path).is_ok(), "{}", spec.case_id);
        assert!(rms(&samples) > 0.0001, "{} is silent", spec.case_id);
        let peak = samples.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
        assert!(
            peak <= ceiling + 1e-4,
            "{} peak {peak} over -1 dB",
            spec.case_id
        );
        let loudness = loudness_lu(&samples, 22050);
        assert!(
            (loudness - base_lu).abs() <= 2.0,
            "{} loudness {loudness:.2} LU vs base {base_lu:.2} LU",
            spec.case_id
        );
        assert_eq!(
            samples.len(),
            (spec.seconds * 22050.0).round() as usize,
            "{} length",
            spec.case_id
        );
        assert!(
            samples.last().unwrap().abs() < 0.002,
            "{} did not fade at the end",
            spec.case_id
        );
    }
    let suppressed = test_wav_samples(&bank.shot_path("suppressed", 1).unwrap());
    assert!(zero_crossings(&suppressed) < base_zcr);
    let brake = test_wav_samples(&bank.shot_path("brake", 1).unwrap());
    let compensated = test_wav_samples(&bank.shot_path("compensated", 1).unwrap());
    assert!(zero_crossings(&compensated) > zero_crossings(&brake));
    assert!(base_rms > 0.0);
}

#[test]
fn legacy_sidearm_and_reload_folders_do_not_replace_per_gun_sounds() {
    let temp = TempRoot::new("extra-sounds-ignored");
    make_package(temp.path());
    let sidearm = temp.path().join("SideArmSounds");
    let reloads = temp.path().join("PistolReloads");
    write_valid_wav(&sidearm.join("sidearm.1.wav"));
    write_valid_wav(&sidearm.join("sidearm.2.wav"));
    write_valid_wav(&reloads.join("reload.1.wav"));
    fs::write(reloads.join("broken.wav"), b"broken").unwrap();

    let bank = SoundBank::load(temp.path(), None);
    assert!(
        bank.warnings.is_empty(),
        "legacy folders must be ignored without warnings: {:?}",
        bank.warnings
    );
    let paths = bank.shot_paths("suppressed");
    assert_eq!(paths.len(), 1, "one case must hold one clip: {paths:?}");
    assert!(
        paths[0].ends_with("generated/suppressed.wav"),
        "{}",
        paths[0].display()
    );
    let first = bank.shot_path("suppressed", 1).unwrap();
    let tenth = bank.shot_path("suppressed", 10).unwrap();
    assert_eq!(first, tenth, "shot selection must not cycle variants");
    assert!(!first.to_string_lossy().contains("SideArmSounds"));
    let reloads = bank.reload_paths_for(Some("reload-extended"));
    assert_eq!(reloads.len(), 1);
    assert!(reloads[0].ends_with("generated/reload-extended.wav"));
    assert!(bank
        .reload_path(1)
        .unwrap()
        .ends_with("base/reload.wav"));
    assert!(!bank
        .reload_path_for(Some("reload-extended"), 1)
        .unwrap()
        .to_string_lossy()
        .contains("PistolReloads"));

    let mut items = BTreeMap::new();
    items.insert("muzzle".to_string(), "muzzle.suppressor".to_string());
    assert_eq!(shot_case(&items), "suppressed");
    items.insert("muzzle".to_string(), "muzzle.brake".to_string());
    assert_eq!(shot_case(&items), "brake");
    items.insert("muzzle".to_string(), "muzzle.compensator".to_string());
    assert_eq!(shot_case(&items), "compensated");
    items.insert("muzzle".to_string(), "muzzle.flashhider".to_string());
    assert_eq!(shot_case(&items), "hider");
    items.insert("muzzle".to_string(), "muzzle.none".to_string());
    items.insert("barrel".to_string(), "barrel.long".to_string());
    assert_eq!(shot_case(&items), "long-barrel");
    items.insert("barrel".to_string(), "barrel.short".to_string());
    assert_eq!(shot_case(&items), "short-barrel");
    items.clear();
    assert_eq!(shot_case(&items), "plain");
    assert_eq!(reload_case(&items), None);
    for (part, case_id) in [
        ("magazine.extended", "reload-extended"),
        ("magazine.drum", "reload-drum"),
        ("magazine.quickdraw", "reload-quickdraw"),
        ("magazine.taped", "reload-taped"),
        ("magazine.belt", "reload-belt"),
    ] {
        let mut items = BTreeMap::new();
        items.insert("magazine".to_string(), part.to_string());
        assert_eq!(reload_case(&items), Some(case_id), "{part}");
        assert_eq!(
            shot_case(&items),
            "plain",
            "{part} does not change the shot"
        );
    }
}

#[test]
fn every_config_gun_with_no_attachments_keeps_stock_shape_and_plays_no_mod_sounds() {
    let _guard = lock_settings();
    let shipped = fs::read_to_string(repo_root().join("config.toml")).unwrap();
    let parsed = parse_config(&shipped).unwrap();
    assert_eq!(parsed.guns.len(), 59, "config gun list");
    let temp = TempRoot::new("all-guns-stock");
    make_package(temp.path());
    let empty = render_config_items(&shipped, &BTreeMap::new()).unwrap();
    fs::write(temp.path().join("config.toml"), &empty).unwrap();

    for gun in &parsed.guns {
        let mut host = FakeHost::normal(WeaponState::stock(7, 30));
        host.gun_name = Some(gun.name.clone());
        host.events.push_back(EVENT_SHOT);
        host.events.push_back(EVENT_RELOAD);
        let mut runtime = runtime_for(temp.path(), &mut host);
        runtime.tick(&mut host);
        runtime.tick(&mut host);
        assert!(
            host.sounds.is_empty(),
            "{} with no attachments played mod sounds: {:?}",
            gun.name,
            host.sounds
        );
        assert!(
            host.spawned_parts.is_empty(),
            "{} with no attachments spawned parts: {:?}",
            gun.name,
            host.spawned_parts
        );
        assert!(
            host.models
                .iter()
                .all(|(_, model)| model.override_glb.is_none() && model.placements.is_empty()),
            "{} with no attachments changed its model: {:?}",
            gun.name,
            host.models
        );
        let stock = WeaponState::stock(7, 30);
        assert_eq!(
            host.writes.last().copied(),
            Some(stock),
            "{} with no attachments wrote a non-stock state",
            gun.name
        );
    }
}

#[test]
fn only_fitted_sound_parts_play_mod_sounds_and_other_parts_stay_stock() {
    let _guard = lock_settings();
    let temp = TempRoot::new("sound-matrix");
    make_package(temp.path());
    let families = ["pistol", "smg", "rifle", "sniper", "lmg", "shotgun"];
    let mut sound_parts = 0usize;
    let mut quiet_parts = 0usize;
    let mut checked_slots: BTreeSet<&str> = BTreeSet::new();
    for item in bolt_on_mod::catalogue::ITEMS {
        let family = families
            .iter()
            .copied()
            .find(|family| family_allows(item.slot, family))
            .unwrap_or_else(|| panic!("{} fits no family", item.id));
        fs::write(
            temp.path().join("config.toml"),
            format!(
                "family = \"{family}\"\nrounds = 30\n[items]\n{} = \"{}\"\n",
                item.slot, item.id
            ),
        )
        .unwrap();
        checked_slots.insert(item.slot);
        let mut items = BTreeMap::new();
        items.insert(item.slot.to_string(), item.id.to_string());
        let shot_expected = shot_spec_for_items(&items).is_some();
        let reload_expected = reload_spec_for_items(&items).is_some();
        assert_eq!(
            part_changes_sound(item.id),
            spec_for_part(item.id).is_some(),
            "{} sound-change predicate disagrees with the table",
            item.id
        );

        let mut host = FakeHost::normal(WeaponState::stock(7, 30));
        host.events.push_back(EVENT_SHOT);
        host.events.push_back(EVENT_RELOAD);
        let mut runtime = runtime_for(temp.path(), &mut host);
        runtime.tick(&mut host);
        runtime.tick(&mut host);
        let shots = host
            .sounds
            .iter()
            .filter(|(_, channel, _)| *channel == SoundChannel::Shot)
            .count();
        let reloads = host
            .sounds
            .iter()
            .filter(|(_, channel, _)| *channel == SoundChannel::Reload)
            .count();
        assert_eq!(
            shots,
            usize::from(shot_expected),
            "{} shot sound count: {:?}",
            item.id,
            host.sounds
        );
        assert_eq!(
            reloads,
            usize::from(reload_expected),
            "{} reload sound count: {:?}",
            item.id,
            host.sounds
        );
        if shot_expected || reload_expected {
            sound_parts += 1;
        } else {
            quiet_parts += 1;
        }
        if is_stock_item(item.id) {
            assert!(
                host.spawned_parts.is_empty(),
                "stock item {} spawned parts",
                item.id
            );
            assert!(
                host.models
                    .iter()
                    .all(|(_, model)| model.placements.is_empty()),
                "stock item {} changed the gun model",
                item.id
            );
        } else {
            assert!(
                !host.spawned_parts.is_empty(),
                "fitted part {} spawned nothing",
                item.id
            );
        }
    }
    assert_eq!(sound_parts, SOUND_TABLE.len());
    assert_eq!(checked_slots.len(), 14, "all 14 slots were not checked");
    assert!(
        quiet_parts >= 7,
        "stock and non-sound parts were not checked"
    );
}

#[test]
fn catalogue_fit_rules_accept_every_compatible_gun_and_reject_others() {
    let families = ["pistol", "smg", "rifle", "sniper", "lmg", "shotgun"];
    let slots = [
        "muzzle",
        "barrel",
        "optic",
        "underbarrel",
        "magazine",
        "stock",
        "ammo",
        "charm",
        "paint",
    ];
    let mut allowed = 0usize;
    let mut denied = 0usize;
    for family in families {
        for slot in slots {
            for item in bolt_on_mod::catalogue::ITEMS
                .iter()
                .filter(|i| i.slot == slot)
            {
                let text = format!("family = \"{family}\"\n[items]\n{slot} = \"{}\"\n", item.id);
                let result = parse_config(&text);
                if family_allows(slot, family) {
                    assert!(
                        result.is_ok(),
                        "{family} should accept {} in {slot}: {:?}",
                        item.id,
                        result
                    );
                    allowed += 1;
                } else {
                    assert!(
                        result.is_err(),
                        "{family} must reject {} in {slot}",
                        item.id
                    );
                    denied += 1;
                }
            }
        }
    }
    assert!(allowed > 300);
    assert!(denied > 15);

    // Conflicting parts are refused.
    assert!(parse_config(
        "family = \"rifle\"\n[items]\nbarrel = \"barrel.short\"\nunderbarrel = \"underbarrel.bipod\"\n"
    )
    .is_err());
    assert!(parse_config("family = \"rifle\"\n[items]\nmuzzle = \"muzzle.nope\"\n").is_err());
    assert!(parse_config("family = \"nope\"\n[items]\n").is_err());

    // A rifle loadout fitted to a pistol keeps the pistol-compatible parts.
    let rifle = parse_config(
        "family = \"rifle\"\n[items]\nmuzzle = \"muzzle.suppressor\"\nbarrel = \"barrel.long\"\noptic = \"optic.reddot\"\nstock = \"stock.heavy\"\n",
    )
    .unwrap();
    let (filtered, skipped) = filter_for_family(&rifle.items, "pistol");
    assert!(filtered.contains_key("muzzle"));
    assert!(filtered.contains_key("optic"));
    assert!(!filtered.contains_key("barrel"));
    assert!(!filtered.contains_key("stock"));
    assert_eq!(skipped.len(), 2);
}

#[test]
fn catalogue_plan_matches_the_shipped_config() {
    let text = fs::read_to_string(repo_root().join("config.toml")).unwrap();
    let loaded = parse_and_plan(&text).unwrap();
    assert_eq!(loaded.config.family, "rifle");
    assert_eq!(loaded.plan.price, 3830);
    assert_eq!(loaded.plan.rounds, Some(48));
    let expected = [
        93.0, 100.0, 60.0, 92.0, 91.0, 117.0, 112.0, 28.0, 160.0, 79.0, 1.2, 1.0,
    ];
    for (index, value) in expected.iter().enumerate() {
        assert!(
            (loaded.plan.stats[index] - value).abs() < 0.001,
            "stat {index}: got {} expected {value}",
            loaded.plan.stats[index]
        );
    }
}

#[test]
fn shipped_config_parses_the_59_gun_list_once() {
    let text = fs::read_to_string(repo_root().join("config.toml")).unwrap();
    let config = parse_config(&text).unwrap();
    let expected = [
        "Arras Flasher",
        "Duke 1922",
        "Fairview Kalinga .50",
        "Girardi ES18",
        "Girardi ES9",
        "Klose K17",
        "Klose K17 MCD",
        "Pistol*",
        "Schlamm DRX",
        "Scorpio Nipper .38",
        "Duke Mustang .357",
        "Hawk & Little .38",
        "Hawk & Little Morgan",
        "Scorpio Akulus",
        "Wortham WCR1",
        "AdB PD-90",
        "BZI Vatra",
        "Deever Tech DSG",
        "Schlamm DW-9",
        "Vom Feuer VF5",
        "Vom Feuer VF5C",
        "Wortham W-10",
        "Zhang Wu Type 9",
        "AdB FRA",
        "Assault Rifle*",
        "Duke 556",
        "Hawk & Little Mediator",
        "Hillinger Heathen",
        "Hillinger M306",
        "Hillinger M306 TMR",
        "Kozlov Hind",
        "Kozlov KZ-59",
        "Vom Feuer VF-G1",
        "Wortham W-14",
        "Wortham W-22",
        "Fortune & Son Gorse 425",
        "Fortune & Son Moreland 850",
        "Girardi AZ1200",
        "Girardi Super400",
        "Girardi Verro",
        "Goodwin Comshot 12",
        "Kozlov KVGA-12",
        "Mason & Keen Longshot",
        "Mason & Keen Shortstraw",
        "Shotgun*",
        "Shrewsbury Drifter",
        "Shrewsbury Hobo",
        "Fairview FF-50",
        "Fairview FF-SR",
        "Fortune & Son Laird 350",
        "Shrewsbury SM-69",
        "Shrewsbury SMS-01",
        "AdB M350",
        "Goodwin LMG 6",
        "Arras Bullhead",
        "Deever Tech GLR40",
        "Hauners H-AT",
        "Hillinger Boomer",
        "Coil Shocker",
    ];
    assert_eq!(expected.len(), 59);
    assert_eq!(config.guns.len(), expected.len());
    let found: std::collections::BTreeSet<&str> =
        config.guns.iter().map(|gun| gun.name.as_str()).collect();
    let wanted: std::collections::BTreeSet<&str> = expected.iter().copied().collect();
    assert_eq!(found, wanted, "all 59 names are present exactly once");
    let all_slots = [
        "muzzle",
        "barrel",
        "optic",
        "underbarrel",
        "laser",
        "magazine",
        "stock",
        "ammo",
        "charm",
        "paint",
        "bipod",
        "bayonet",
        "flashlight",
        "grenade_launcher",
    ];
    let launcher_slots = ["muzzle", "underbarrel", "ammo", "charm", "paint"];
    let shotgun_slots = [
        "muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo",
        "charm", "paint", "bayonet", "flashlight", "grenade_launcher",
    ];
    let sniper_slots = [
        "muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo",
        "charm", "paint", "bipod", "bayonet", "flashlight",
    ];
    let machine_gun_slots = [
        "muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo",
        "charm", "paint", "bipod", "flashlight",
    ];
    let pistol_slots = [
        "muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo",
        "charm", "paint", "flashlight",
    ];
    let revolver_slots = [
        "muzzle", "barrel", "optic", "underbarrel", "laser", "stock", "ammo", "charm",
        "paint", "flashlight",
    ];
    for gun in &config.guns {
        match gun.class.as_str() {
            "launcher" => assert_eq!(gun.slots, launcher_slots, "{}", gun.name),
            "stun" => assert_eq!(gun.slots, ["charm", "paint"], "{}", gun.name),
            "revolver" => assert_eq!(gun.slots, revolver_slots, "{}", gun.name),
            "pistol" => assert_eq!(gun.slots, pistol_slots, "{}", gun.name),
            "shotgun" => assert_eq!(gun.slots, shotgun_slots, "{}", gun.name),
            "sniper" => assert_eq!(gun.slots, sniper_slots, "{}", gun.name),
            "machine-gun" => assert_eq!(gun.slots, machine_gun_slots, "{}", gun.name),
            _ => assert_eq!(gun.slots, all_slots, "{}", gun.name),
        }
    }
}

#[test]
fn an_unmatched_gun_name_logs_and_the_mod_keeps_running() {
    let _guard = lock_settings();
    let temp = TempRoot::new("gun-match");
    make_package(temp.path());
    let text = fs::read_to_string(temp.path().join("config.toml")).unwrap();
    let config = parse_config(&text).unwrap();
    let mut game_names: Vec<String> = config
        .guns
        .iter()
        .map(|gun| gun.name.clone())
        .filter(|name| name != "Coil Shocker")
        .collect();
    game_names.push("Some Other Gun".to_string());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_names = Some(game_names);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(log.contains("guns: 58 of 59 matched"), "{log}");
    assert!(log.contains("gun unmatched: Coil Shocker"), "{log}");
    assert_eq!(host.writes.len(), 1, "the mod still applies its loadout");
}

#[test]
fn missing_gun_name_list_logs_once_without_marking_every_gun_unmatched() {
    let _guard = lock_settings();
    let temp = TempRoot::new("gun-names-missing");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    // Default FakeHost has no game gun name list; the runtime must not invent
    // an unmatched warning for every configured gun.
    host.gun_names = None;
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert_eq!(
        log.matches("guns: game gun name list not available")
            .count(),
        1,
        "{log}"
    );
    assert!(log.contains("configured gun(s) not checked"), "{log}");
    assert!(!log.contains("gun unmatched:"), "{log}");
    assert!(!log.contains("guns: 0 of"), "{log}");
    assert_eq!(host.writes.len(), 1, "the mod still applies its loadout");
}

#[test]
fn attachment_sets_load() {
    let root = repo_root();
    assert_eq!(SET_NAMES.len(), 4);
    let shipped = load_set(0, Some(&root)).unwrap();
    assert_eq!(shipped.plan.price, 3830);
    let stock = load_set(1, Some(&root)).unwrap();
    assert_eq!(stock.config.family, "rifle");
    assert_eq!(stock.plan.price, 0);
    assert!(stock.config.items.is_empty());
    assert_eq!(stock.plan.stats[0], 100.0);
    let quiet = load_set(2, Some(&root)).unwrap();
    assert_eq!(quiet.config.family, "rifle");
    assert_eq!(quiet.config.items.len(), 9);
    let long = load_set(3, Some(&root)).unwrap();
    assert_eq!(long.config.family, "sniper");
    assert_eq!(long.plan.rounds, Some(16));
    assert_eq!(long.config.items.get("optic").unwrap(), "optic.scope8x");
    assert!(load_set(0, None).is_err());
}

#[test]
fn optic_zoom_config_override_changes_the_plan() {
    let text = "family = \"rifle\"\nrounds = 30\n[items]\noptic = \"optic.reddot\"\n[optic_zoom]\n\"optic.reddot\" = 2.5\n";
    let loaded = parse_and_plan(text).unwrap();
    assert_eq!(loaded.config.optic_zoom.get("optic.reddot"), Some(&2.5));
    assert!((loaded.plan.stats[10] - 2.5).abs() < 0.001);
    assert!(parse_config("family = \"rifle\"\n[optic_zoom]\n\"muzzle.brake\" = 2.0\n").is_err());
    assert!(parse_config("family = \"rifle\"\n[optic_zoom]\n\"optic.reddot\" = 0\n").is_err());
}

#[test]
fn optic_zoom_follows_the_fitted_optic_and_restores_on_f8() {
    let _guard = lock_settings();
    let temp = TempRoot::new("optic-zoom");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\noptic = \"optic.scope4x\"\n[optic_zoom]\n\"optic.scope4x\" = 3.0\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.optic_zooms.last().copied(), Some(3.0));
    host.set_key(0x77, true);
    runtime.tick(&mut host);
    assert_eq!(host.optic_zooms.last().copied(), Some(1.0));
    host.set_key(0x77, false);
    runtime.tick(&mut host);
    host.set_key(0x77, true);
    runtime.tick(&mut host);
    assert_eq!(host.optic_zooms.last().copied(), Some(3.0));
}

#[test]
fn build_write_state_uses_the_baseline_without_compounding() {
    let text = fs::read_to_string(repo_root().join("config.toml")).unwrap();
    let loaded = parse_and_plan(&text).unwrap();
    let base = WeaponState::stock(7, 30);
    let write = build_write_state(&base, &loaded.plan, &loaded.config.items);
    assert_eq!(write.weapon_id, 7);
    assert_eq!(write.rounds, 48);
    assert_eq!(write.flags & WEAPON_EQUIPPED, WEAPON_EQUIPPED);
    for (index, value) in loaded.plan.stats.iter().enumerate() {
        assert!((write.stats[index] - value).abs() < 0.001, "stat {index}");
    }
    assert_eq!(write.slot_text(0), "muzzle.suppressor");
    assert_eq!(write.slot_text(1), "barrel.long");
    assert_eq!(write.slot_text(2), "optic.reddot");
    assert_eq!(write.slot_text(9), "");
    let again = build_write_state(&base, &loaded.plan, &loaded.config.items);
    assert_eq!(again.stats[0], write.stats[0]);
    assert_eq!(item_by_id("muzzle.suppressor").unwrap().slot, "muzzle");
    let plan = plan_for_items(&loaded.config.items, Some(30.0)).unwrap();
    assert_eq!(plan.rounds, Some(48));
}

#[test]
fn build_write_state_clamps_bad_baseline_and_plan_values() {
    let text = fs::read_to_string(repo_root().join("config.toml")).unwrap();
    let loaded = parse_and_plan(&text).unwrap();
    let mut base = WeaponState::stock(7, 30);
    base.stats[0] = f32::NAN;
    base.stats[10] = -5.0;
    base.stats[11] = f32::INFINITY;
    let mut plan = loaded.plan.clone();
    plan.stats[1] = f32::NAN;
    plan.stats[8] = f32::NAN;
    let write = build_write_state(&base, &plan, &loaded.config.items);
    assert!(write.stats.iter().all(|value| value.is_finite() && *value >= 0.0));
    assert!(write.rounds >= 1);
}

#[test]
fn reload_while_off_refreshes_config_for_later_f8() {
    let _guard = lock_settings();
    let temp = TempRoot::new("off-refresh");
    make_package(temp.path());
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 0\nonly_listed = 0\n\n[guns]\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(host.writes.is_empty());
    host.set_key(DEFAULT_KEYS[2], true);
    runtime.tick(&mut host);
    host.set_key(DEFAULT_KEYS[2], false);
    runtime.tick(&mut host);
    assert!(host.writes.is_empty());
    host.set_key(0x77, true);
    runtime.tick(&mut host);
    host.set_key(0x77, false);
    runtime.tick(&mut host);
    let last = host.writes.last().expect("F8 enable did not write");
    assert_eq!(last.slot_text(0), "muzzle.suppressor");
    runtime.shutdown(&mut host);
}

#[test]
fn failed_reload_keeps_applied_weapon_and_shutdown_restores_it() {
    let _guard = lock_settings();
    let temp = TempRoot::new("failed-reload");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(runtime.applied.contains(&7));
    assert!(host.restores.is_empty());
    let writes_before = host.writes.len();
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\n[items]\nmuzzle = \"muzzle.nope\"\n",
    )
    .unwrap();
    host.set_key(DEFAULT_KEYS[2], true);
    runtime.tick(&mut host);
    host.set_key(DEFAULT_KEYS[2], false);
    runtime.tick(&mut host);
    assert!(host.log_text().contains("keeping previous loadout"));
    assert!(host.restores.is_empty(), "broken reload restored stock");
    assert!(runtime.applied.contains(&7));
    assert_eq!(host.writes.len(), writes_before);
    runtime.shutdown(&mut host);
    assert!(host.restores.contains(&7), "shutdown did not restore stock");
}

#[test]
fn settings_sounds_off_skips_bank_and_switch_rebuilds() {
    let _guard = lock_settings();
    let temp = TempRoot::new("sounds-switch");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    settings::set_sounds(false);
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.events.push_back(EVENT_SHOT);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(host.sounds.is_empty());
    assert!(!temp.path().join("assets/sounds/generated").exists());
    assert!(!host.log_text().contains("sounds: 1 base shot"));
    settings::set_sounds(true);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert!(temp.path().join("assets/sounds/generated").exists());
    assert!(!host.sounds.is_empty());
    runtime.shutdown(&mut host);
}

#[test]
fn editor_session_without_gun_name_does_not_flip_allow_state() {
    let _guard = lock_settings();
    let temp = TempRoot::new("editor-no-name");
    make_package(temp.path());
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 1\nonly_listed = 1\n\n[guns]\nDuke 556 = 1\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = None;
    let mut runtime = runtime_for(temp.path(), &mut host);
    assert!(runtime.gun_allowed);
    let session = runtime.build_editor_session(&mut host).unwrap();
    assert!(runtime.gun_allowed, "editor flipped runtime allow state");
    assert!(
        bolt_on_mod::user_settings::gun_allowed(),
        "editor flipped global allow state"
    );
    assert!(session.gun_allowed);
}

#[test]
fn reload_recipes_build_without_base_shot() {
    let temp = TempRoot::new("reload-no-shot");
    fs::create_dir_all(temp.path().join("assets/sounds/base")).unwrap();
    fs::copy(
        repo_root().join("assets/sounds/base/reload.wav"),
        temp.path().join("assets/sounds/base/reload.wav"),
    )
    .unwrap();
    let bank = SoundBank::load(temp.path(), None);
    assert!(bank.cases.is_empty());
    assert!(!bank.reload_cases.is_empty(), "reload recipes missing");
    assert!(bank
        .warnings
        .iter()
        .any(|warning| warning.contains("base shot missing")));
}

#[test]
fn runtime_applies_loadout_through_fake_host() {
    let _guard = lock_settings();
    let temp = TempRoot::new("apply");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);

    let log = host.log_text();
    assert!(log.contains("Bolt-On plugin"), "{log}");
    assert!(log.contains("applied to weapon 7"), "{log}");
    assert_eq!(host.writes.len(), 1);
    let write = host.writes[0];
    assert_eq!(write.weapon_id, 7);
    assert_eq!(write.rounds, 48);
    assert_eq!(write.slot_text(0), "muzzle.suppressor");
    assert!((write.stats[0] - 93.0).abs() < 0.001);
    assert!((write.stats[10] - 1.2).abs() < 0.001);
    assert_eq!(host.models.len(), 1);
    assert_eq!(host.models[0].0, 7);
    let model = &host.models[0].1;
    assert!(model.override_glb.is_none());
    assert!(!model.placements.is_empty());
    let muzzle = model
        .placements
        .iter()
        .find(|placement| placement.slot == "muzzle")
        .unwrap();
    assert_eq!(muzzle.anchor, [0.608, 0.006, 0.0]);
    assert!((muzzle.min()[0] - muzzle.anchor[0]).abs() < 1e-5);
    assert_eq!(muzzle.kind, bolt_on_mod::shape::ShapeKind::Tube);

    // F2 toggles off and restores, once per press. F2 is DEFAULT_KEYS[1].
    let toggle = DEFAULT_KEYS[1];
    host.set_key(toggle, true);
    runtime.tick(&mut host);
    assert_eq!(host.restores, vec![7]);
    assert!(!settings::attachments());
    assert!(host.log_text().contains("toggle: off"));
    runtime.tick(&mut host);
    assert_eq!(host.restores, vec![7]);
    host.set_key(toggle, false);
    runtime.tick(&mut host);
    host.set_key(toggle, true);
    runtime.tick(&mut host);
    assert_eq!(host.writes.len(), 2);
    assert!(settings::attachments());
    assert!(host.log_text().contains("toggle: on"));
}

#[test]
fn runtime_settings_switches_and_attachment_set_choice() {
    let _guard = lock_settings();
    let temp = TempRoot::new("settings");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.writes.len(), 1);

    // Attachments switch off restores, on applies again.
    settings::set_attachments(false);
    runtime.tick(&mut host);
    assert_eq!(host.restores, vec![7]);
    assert_eq!(
        host.logs
            .iter()
            .filter(|(_, m)| m.contains("attachments: off"))
            .count(),
        1
    );
    settings::set_attachments(true);
    runtime.tick(&mut host);
    assert_eq!(host.writes.len(), 2);

    // Sounds switch off suppresses WAV calls.
    settings::set_sounds(false);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 0);
    settings::set_sounds(true);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 1);

    // Keybinds switch off ignores F2.
    let restores_before = host.restores.len();
    settings::set_keybinds(false);
    host.set_key(DEFAULT_KEYS[1], true);
    runtime.tick(&mut host);
    assert_eq!(host.restores.len(), restores_before);
    host.set_key(DEFAULT_KEYS[1], false);
    runtime.tick(&mut host);
    settings::set_keybinds(true);

    // Choice 1 is Stock: reloads and writes no parts and stock stats.
    settings::set_set_index(1);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(log.contains("attachment set: Stock"), "{log}");
    let last = host.writes.last().unwrap();
    assert_eq!(last.slot_text(0), "");
    assert!((last.stats[0] - 100.0).abs() < 0.001);
    assert_eq!(runtime.set_index, 1);
}

#[test]
fn runtime_family_fit_keeps_compatible_parts() {
    let _guard = lock_settings();
    let temp = TempRoot::new("family");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.family = Some("pistol".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let write = host.writes.last().unwrap();
    assert_eq!(write.slot_text(0), "muzzle.suppressor");
    assert_eq!(write.slot_text(2), "optic.reddot");
    assert_eq!(write.slot_text(1), "");
    assert_eq!(write.slot_text(6), "");
    let log = host.log_text();
    assert!(log.contains("fit: pistol skips"), "{log}");
    assert!(log.contains("barrel=barrel.long"), "{log}");
}

#[test]
fn runtime_sound_events_play_wavs_and_reload_preference() {
    let _guard = lock_settings();
    let temp = TempRoot::new("sounds-run");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(0);
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);

    let shots: Vec<&(PathBuf, SoundChannel, f32)> = host
        .sounds
        .iter()
        .filter(|(_, channel, _)| *channel == SoundChannel::Shot)
        .collect();
    let reload_plays: Vec<&(PathBuf, SoundChannel, f32)> = host
        .sounds
        .iter()
        .filter(|(_, channel, _)| *channel == SoundChannel::Reload)
        .collect();
    assert_eq!(shots.len(), 2);
    assert_eq!(reload_plays.len(), 1);
    assert!(shots[0].0.ends_with("generated/suppressed.wav"));
    assert!(shots[1].0.ends_with("generated/suppressed.wav"));
    assert!(reload_plays[0]
        .0
        .ends_with("generated/reload-extended.wav"));
    assert_eq!(shots[0].2, 1.0);
    assert_eq!(reload_plays[0].2, 1.0);
}

#[test]
fn clip_selection_returns_one_path_per_gun_and_case() {
    let temp = TempRoot::new("clip-selection");
    make_package(temp.path());
    write_valid_wav(&temp.path().join("assets/attachment_sounds/Duke 556_suppressor.wav"));
    write_valid_wav(&temp.path().join("assets/attachment_sounds/Girardi ES9_suppressor.wav"));
    for name in ["other.1.wav", "other.2.wav", "other.3.wav"] {
        write_valid_wav(&temp.path().join("SideArmSounds").join(name));
    }
    for name in ["reload.1.wav", "reload.2.wav"] {
        write_valid_wav(&temp.path().join("PistolReloads").join(name));
    }

    let bank = SoundBank::load(temp.path(), None);
    assert!(
        bank.warnings.is_empty(),
        "unexpected sound warnings: {:?}",
        bank.warnings
    );
    let recipe = bank.shot_paths("suppressed");
    assert_eq!(recipe.len(), 1, "one case must give one clip: {recipe:?}");
    assert!(
        recipe[0].ends_with("generated/suppressed.wav"),
        "{}",
        recipe[0].display()
    );
    assert_eq!(
        bank.shot_path("suppressed", 1),
        bank.shot_path("suppressed", 7),
        "a shot must not cycle to another take"
    );

    let duke = bank.clip_variant("duke-556", "suppressor").unwrap();
    assert!(
        duke.ends_with("attachment_sounds/Duke 556_suppressor.wav"),
        "{}",
        duke.display()
    );
    let girardi = bank.clip_variant("girardi-es9", "suppressor").unwrap();
    assert!(
        girardi.ends_with("attachment_sounds/Girardi ES9_suppressor.wav"),
        "{}",
        girardi.display()
    );
    assert_ne!(duke, girardi, "a gun must never select another gun's clip");
    assert!(
        bank.clip_variant("duke-556", "drum").is_none(),
        "a missing variant must fall back to the recipe"
    );

    let reload = bank.reload_paths_for(Some("reload-extended"));
    assert_eq!(reload.len(), 1, "one magazine case gives one reload: {reload:?}");
    assert!(
        reload[0].ends_with("generated/reload-extended.wav"),
        "{}",
        reload[0].display()
    );
    assert!(bank.reload_path(1).unwrap().ends_with("base/reload.wav"));
    assert!(!reload[0].to_string_lossy().contains("PistolReloads"));
}

#[test]
fn one_shot_event_plays_one_clip_and_a_held_event_does_not_burst() {
    let _guard = lock_settings();
    let temp = TempRoot::new("one-shot-one-sound");
    make_package(temp.path());
    write_valid_wav(&temp.path().join("assets/attachment_sounds/Duke 556_suppressor.wav"));
    for name in ["other.1.wav", "other.2.wav", "other.3.wav"] {
        write_valid_wav(&temp.path().join("SideArmSounds").join(name));
    }
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.gun_key = Some(model_key::model_key64("w_ar_duke_01"));
    let mut runtime = runtime_for(temp.path(), &mut host);

    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 1, "one shot event played {:?}", host.sounds);
    let expected = "assets/attachment_sounds/Duke 556_suppressor.wav";
    assert_eq!(host.sounds[0].1, SoundChannel::Shot);
    assert!(
        host.sounds[0].0.ends_with(expected),
        "{}",
        host.sounds[0].0.display()
    );
    let first_path = host.sounds[0].0.clone();

    // The same shot hook staying set or firing again on later ticks is still
    // one shot: it must not replay or cycle through other clips.
    for _ in 0..4 {
        host.events.push_back(EVENT_SHOT);
        runtime.tick(&mut host);
    }
    assert_eq!(
        host.sounds.len(),
        1,
        "a held shot event burst into {:?}",
        host.sounds
    );

    // One clear tick, then a second real shot plays the same single clip.
    host.events.push_back(0);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 2, "second shot did not play: {:?}", host.sounds);
    assert_eq!(host.sounds[1].0, first_path);
    assert!(host
        .sounds
        .iter()
        .all(|(path, channel, _)| *channel == SoundChannel::Shot
            && !path.to_string_lossy().contains("SideArmSounds")));
}

#[test]
fn new_slot_parts_do_not_play_mod_sounds() {
    let _guard = lock_settings();
    let temp = TempRoot::new("new-slot-silent");
    make_package(temp.path());
    write_valid_wav(&temp.path().join("SideArmSounds/other.1.wav"));
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nbipod = \"bipod.harris\"\nbayonet = \"bayonet.blade\"\nflashlight = \"flashlight.torch\"\ngrenade_launcher = \"grenade_launcher.m203\"\noptic = \"optic.reddot\"\ncharm = \"charm.paracord\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert!(
        host.sounds.is_empty(),
        "new-slot cosmetic or model parts played mod sounds: {:?}",
        host.sounds
    );
}

#[test]
fn runtime_without_attachments_plays_no_mod_sounds() {
    let _guard = lock_settings();
    let temp = TempRoot::new("no-attachments-sound");
    make_package(temp.path());
    for path in [
        "assets/Duke 556.wav",
        "assets/reloads/Duke 556.wav",
        "assets/attachment_sounds/Duke 556_suppressor.wav",
        "assets/attachment_sounds/Duke 556_extended-mag.wav",
    ] {
        write_valid_wav(&temp.path().join(path));
    }
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert!(
        host.sounds.is_empty(),
        "a gun with no attachments played mod sounds: {:?}",
        host.sounds
    );

    // Parts that do not change the sound also keep the game's own sounds.
    let temp_parts = TempRoot::new("non-sound-parts");
    make_package(temp_parts.path());
    fs::write(
        temp_parts.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\noptic = \"optic.reddot\"\ncharm = \"charm.paracord\"\n",
    )
    .unwrap();
    let mut host_parts = FakeHost::normal(WeaponState::stock(7, 30));
    host_parts.events.push_back(EVENT_SHOT);
    host_parts.events.push_back(EVENT_RELOAD);
    let mut runtime_parts = runtime_for(temp_parts.path(), &mut host_parts);
    runtime_parts.tick(&mut host_parts);
    runtime_parts.tick(&mut host_parts);
    assert!(
        host_parts.sounds.is_empty(),
        "non-sound parts played mod sounds: {:?}",
        host_parts.sounds
    );

    // With attachments switched off the gun is stock again.
    let temp_off = TempRoot::new("attachments-off-sound");
    make_package(temp_off.path());
    fs::write(
        temp_off.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    settings::set_attachments(false);
    let mut host_off = FakeHost::normal(WeaponState::stock(7, 30));
    host_off.events.push_back(EVENT_SHOT);
    host_off.events.push_back(EVENT_RELOAD);
    let mut runtime_off = runtime_for(temp_off.path(), &mut host_off);
    runtime_off.tick(&mut host_off);
    runtime_off.tick(&mut host_off);
    assert!(
        host_off.sounds.is_empty(),
        "attachments off played mod sounds: {:?}",
        host_off.sounds
    );
    settings::set_attachments(true);
}

#[test]
fn runtime_fitted_parts_play_variant_clips() {
    let _guard = lock_settings();
    let temp = TempRoot::new("variant-clips");
    make_package(temp.path());
    for path in [
        "assets/Duke 556.wav",
        "assets/reloads/Duke 556.wav",
        "assets/attachment_sounds/Duke 556_suppressor.wav",
        "assets/attachment_sounds/Duke 556_extended-mag.wav",
    ] {
        write_valid_wav(&temp.path().join(path));
    }
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nmagazine = \"magazine.extended\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);

    let shots: Vec<&PathBuf> = host
        .sounds
        .iter()
        .filter(|(_, channel, _)| *channel == SoundChannel::Shot)
        .map(|(path, _, _)| path)
        .collect();
    let reloads: Vec<&PathBuf> = host
        .sounds
        .iter()
        .filter(|(_, channel, _)| *channel == SoundChannel::Reload)
        .map(|(path, _, _)| path)
        .collect();
    assert_eq!(shots.len(), 1, "sounds: {:?}", host.sounds);
    assert_eq!(reloads.len(), 1, "sounds: {:?}", host.sounds);
    assert!(
        shots[0].ends_with("assets/attachment_sounds/Duke 556_suppressor.wav"),
        "{}",
        shots[0].display()
    );
    assert!(
        reloads[0].ends_with("assets/attachment_sounds/Duke 556_extended-mag.wav"),
        "{}",
        reloads[0].display()
    );
    let log = host.log_text();
    assert!(
        log.contains("sound clip: duke-556 (Duke 556): shot \"Duke 556.wav\", reload \"Duke 556.wav\", 2 attachment variants"),
        "{log}"
    );
    assert_eq!(
        log.lines()
            .filter(|line| line.starts_with("sound clip: "))
            .count(),
        59,
        "{log}"
    );
}

#[test]
fn runtime_missing_clip_falls_back_to_recipe_without_crashing() {
    let _guard = lock_settings();
    let temp = TempRoot::new("missing-clip");
    make_package(temp.path());
    // Another variant exists, but the fitted suppressor and extended magazine do not.
    write_valid_wav(
        &temp
            .path()
            .join("assets/attachment_sounds/Duke 556_brake.wav"),
    );
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nmagazine = \"magazine.extended\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 2, "sounds: {:?}", host.sounds);
    assert!(
        host.sounds[0]
            .0
            .ends_with("assets/sounds/generated/suppressed.wav"),
        "{}",
        host.sounds[0].0.display()
    );
    assert!(
        host.sounds[1]
            .0
            .ends_with("assets/sounds/generated/reload-extended.wav"),
        "{}",
        host.sounds[1].0.display()
    );
}

#[test]
fn runtime_matched_gun_uses_clip_without_config_gun_line() {
    let _guard = lock_settings();
    let temp = TempRoot::new("auto-match");
    make_package(temp.path());
    write_valid_wav(
        &temp
            .path()
            .join("assets/attachment_sounds/Duke 556_suppressor.wav"),
    );
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.gun_key = Some(model_key::model_key64("w_ar_duke_01"));
    host.events.push_back(EVENT_SHOT);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    host.events.push_back(0);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);

    assert_eq!(host.sounds.len(), 2, "sounds: {:?}", host.sounds);
    for (path, channel, _) in &host.sounds {
        assert_eq!(*channel, SoundChannel::Shot);
        assert!(
            path.ends_with("assets/attachment_sounds/Duke 556_suppressor.wav"),
            "{}",
            path.display()
        );
    }
    let log = host.log_text();
    assert!(
        log.contains("sound clip: matched Duke 556 -> duke-556"),
        "{log}"
    );
    assert_eq!(
        log.lines()
            .filter(|line| *line == "sound clip: matched Duke 556 -> duke-556")
            .count(),
        1,
        "the match is logged once per gun change: {log}"
    );
}

#[test]
fn runtime_unmatched_gun_uses_recipes_and_logs() {
    let _guard = lock_settings();
    let temp = TempRoot::new("auto-unmatched");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nmagazine = \"magazine.extended\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Mystery Gun".to_string());
    host.gun_key = Some(0xDEAD_BEEF_CAFE_1234);
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);

    assert_eq!(host.sounds.len(), 2, "sounds: {:?}", host.sounds);
    assert!(
        host.sounds[0]
            .0
            .ends_with("assets/sounds/generated/suppressed.wav"),
        "{}",
        host.sounds[0].0.display()
    );
    assert!(
        host.sounds[1]
            .0
            .ends_with("assets/sounds/generated/reload-extended.wav"),
        "{}",
        host.sounds[1].0.display()
    );
    let log = host.log_text();
    assert!(
        log.contains("sound clip: no gun match for \"Mystery Gun\", using recipes"),
        "{log}"
    );
    assert!(
        !log.contains("sound clip: matched"),
        "an unknown gun must not be guessed: {log}"
    );
}

#[test]
fn runtime_matched_stock_gun_still_plays_nothing() {
    let _guard = lock_settings();
    let temp = TempRoot::new("auto-stock");
    make_package(temp.path());
    for config in [
        "family = \"rifle\"\nrounds = 30\n[items]\n",
        "family = \"rifle\"\nrounds = 30\n[items]\noptic = \"optic.reddot\"\ncharm = \"charm.paracord\"\n",
    ] {
        fs::write(temp.path().join("config.toml"), config).unwrap();
        let mut host = FakeHost::normal(WeaponState::stock(7, 30));
        host.gun_name = Some("Duke 556".to_string());
        host.gun_key = Some(model_key::model_key64("w_ar_duke_01"));
        host.events.push_back(EVENT_SHOT);
        host.events.push_back(EVENT_RELOAD);
        let mut runtime = runtime_for(temp.path(), &mut host);
        runtime.tick(&mut host);
        runtime.tick(&mut host);
        assert!(
            host.sounds.is_empty(),
            "a matched stock or cosmetic-only gun played mod sounds: {:?}",
            host.sounds
        );
        assert!(
            host.log_text().contains("sound clip: matched Duke 556 -> duke-556"),
            "{}",
            host.log_text()
        );
    }
}

#[test]
fn runtime_ambiguous_model_key_is_not_guessed() {
    let _guard = lock_settings();
    let temp = TempRoot::new("auto-ambiguous");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = None;
    host.gun_key = Some(model_key::model_key64("w_ar_kozlov_01"));
    host.events.push_back(EVENT_SHOT);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 1, "sounds: {:?}", host.sounds);
    assert!(
        host.sounds[0]
            .0
            .ends_with("assets/sounds/generated/suppressed.wav"),
        "{}",
        host.sounds[0].0.display()
    );
    let log = host.log_text();
    assert!(log.contains("using recipes"), "{log}");
    assert!(!log.contains("sound clip: matched"), "{log}");
}

#[test]
fn sound_clips_are_indexed_lazily_and_cached_once() {
    let root = repo_root();
    let bank = SoundBank::load(&root, None);
    assert_eq!(bank.clip_shot_count(), 54, "warnings: {:?}", bank.warnings);
    assert_eq!(bank.clip_reload_count(), 53);
    assert_eq!(bank.clip_variant_count(), 863);
    assert_eq!(bank.clip_variant_gun_count(), 58);
    let lines = bank.clip_log_lines();
    assert_eq!(lines.len(), 59);
    assert!(
        lines.iter().any(|line| line
            == "sound clip: duke-556 (Duke 556): shot \"Duke 556.wav\", reload \"Duke 556.wav\", 16 attachment variants"),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|line| line
            == "sound clip: arras-flasher (Arras Flasher): shot none, reload none, 16 attachment variants"),
        "{lines:?}"
    );
    assert!(bank
        .clip_variant("duke-556", "suppressor")
        .unwrap()
        .ends_with("sound-clips/attachment_sounds/Duke 556_suppressor.wav"));
    assert!(bank
        .clip_variant("arras-flasher", "suppressor")
        .unwrap()
        .ends_with("sound-clips/attachment_sounds/Arras Flasher_suppressor.wav"));
    assert!(bank
        .clip_variant("generic-pistol", "choke")
        .unwrap()
        .ends_with("sound-clips/attachment_sounds/Pistol-star_choke.wav"));
    assert!(bank.clip_variant("coil-shocker", "suppressor").is_none());

    // Loading only scans names. Invalid bytes are accepted at startup and read
    // (and cached) only when the clip is first requested.
    let temp = TempRoot::new("lazy-clip");
    make_package(temp.path());
    let clip = temp
        .path()
        .join("assets/attachment_sounds/Duke 556_suppressor.wav");
    fs::create_dir_all(clip.parent().unwrap()).unwrap();
    fs::write(&clip, b"not a wav yet").unwrap();
    let lazy = SoundBank::load(temp.path(), None);
    let path = lazy.clip_variant("duke-556", "suppressor").unwrap();
    let mut cache = bolt_on_mod::audio::WavCache::default();
    let first = cache.get(&path).unwrap();
    assert_eq!(cache.disk_reads(), 1);
    let second = cache.get(&path).unwrap();
    assert_eq!(cache.disk_reads(), 1);
    assert!(std::sync::Arc::ptr_eq(&first, &second));
    assert_eq!(&*first, b"not a wav yet");
    assert!(cache
        .get(&temp.path().join("assets/attachment_sounds/missing.wav"))
        .is_err());
    assert_eq!(cache.disk_reads(), 1);
}

fn collect_wav_paths(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_wav_paths(&path, out);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
        {
            out.push(path);
        }
    }
}

#[test]
fn fake_host_loads_and_plays_all_970_clips_within_tick_budget() {
    let mut clips = Vec::new();
    collect_wav_paths(&repo_root().join("sound-clips"), &mut clips);
    assert_eq!(clips.len(), 970, "shipped recorded clip count");
    let mut host = FakeHost {
        sound_cache: Some(WavCache::default()),
        silent_sounds: true,
        ..FakeHost::default()
    };
    let tick_budget = Duration::from_millis(16);
    let mut total_nanos = 0u128;
    let mut peak = Duration::ZERO;
    let mut peak_path = None;
    let mut saw_eviction = false;
    for path in &clips {
        let start = Instant::now();
        host.sound_play(path, SoundChannel::Shot, 1.0)
            .unwrap_or_else(|code| panic!("{} failed with code {code}", path.display()));
        for line in host.sound_cache_log() {
            if !saw_eviction {
                assert!(line.starts_with("sound cache: evicted "), "{line}");
                assert!(line.contains("cache "), "{line}");
                saw_eviction = true;
            }
        }
        let elapsed = start.elapsed();
        total_nanos += elapsed.as_nanos();
        if elapsed > peak {
            peak = elapsed;
            peak_path = Some(path.clone());
        }
        assert!(
            elapsed <= tick_budget,
            "clip tick {} took {elapsed:?}, over budget {tick_budget:?}",
            path.display()
        );
    }
    let cache = host.sound_cache.as_ref().unwrap();
    let held = cache.bytes();
    let budget = cache.budget_bytes();
    assert_eq!(host.sound_play_count, 970);
    assert_eq!(cache.disk_reads(), 970);
    assert!(cache.evictions() > 0, "cache did not evict any clip");
    assert!(
        held <= budget,
        "cache holds {held} bytes over budget {budget}"
    );
    assert!(budget <= WAV_CACHE_BUDGET_BYTES);
    assert!(saw_eviction, "no eviction log line");
    let average = Duration::from_nanos((total_nanos / clips.len() as u128) as u64);
    eprintln!(
        "all-clip fake-host ticks: peak {peak:?} at {}, average {average:?}, cache {held}/{budget} bytes ({} entries, {} evictions, {} disk reads)",
        peak_path.unwrap().display(),
        cache.len(),
        cache.evictions(),
        cache.disk_reads()
    );
}

#[test]
fn steady_sound_ticks_allocate_nothing_once_clips_are_warm() {
    let _guard = lock_settings();
    let temp = TempRoot::new("sound-no-alloc");
    make_package(temp.path());
    let clips = temp.path().join("assets/attachment_sounds");
    fs::create_dir_all(&clips).unwrap();
    write_valid_wav(&clips.join("Duke 556_suppressor.wav"));
    write_valid_wav(&clips.join("Duke 556_extended-mag.wav"));
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nmagazine = \"magazine.extended\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.sound_cache = Some(WavCache::default());
    host.silent_sounds = true;
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    let reads = host.sound_cache.as_ref().unwrap().disk_reads();
    assert!(reads >= 2, "preload did not warm clips: {reads}");
    let plays = host.sound_play_count;
    host.events.reserve(2);
    for event in [EVENT_SHOT, EVENT_RELOAD] {
        host.events.push_back(event);
        start_alloc_count();
        runtime.tick(&mut host);
        let allocations = stop_alloc_count();
        assert_eq!(
            allocations, 0,
            "warm sound tick allocated {allocations} time(s)"
        );
        assert_eq!(
            host.sound_cache.as_ref().unwrap().disk_reads(),
            reads,
            "warm firing tick read a clip"
        );
    }
    assert_eq!(host.sound_play_count, plays + 2);
}

#[test]
fn fitted_parts_preload_clips_before_the_firing_tick() {
    let _guard = lock_settings();
    let temp = TempRoot::new("sound-preload");
    make_package(temp.path());
    let clip_dir = temp.path().join("assets/attachment_sounds");
    fs::create_dir_all(&clip_dir).unwrap();
    for name in [
        "Duke 556_suppressor.wav",
        "Duke 556_brake.wav",
        "Duke 556_extended-mag.wav",
    ] {
        fs::copy(
            repo_root().join("sound-clips/attachment_sounds").join(name),
            clip_dir.join(name),
        )
        .unwrap();
    }
    let config = |muzzle: &str| {
        format!(
            "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"{muzzle}\"\nmagazine = \"magazine.extended\"\n"
        )
    };
    fs::write(temp.path().join("config.toml"), config("muzzle.suppressor")).unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.sound_cache = Some(WavCache::default());
    host.silent_sounds = true;
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(
        log.contains("sound preload: preloaded 2 clip(s) for fitted parts"),
        "{log}"
    );
    assert!(log.contains("Duke 556_suppressor.wav"), "{log}");
    assert!(log.contains("Duke 556_extended-mag.wav"), "{log}");
    let reads_after_attach = host.sound_cache.as_ref().unwrap().disk_reads();
    assert!(
        reads_after_attach >= 2,
        "preload reads: {reads_after_attach}"
    );

    for event in [EVENT_SHOT, EVENT_RELOAD] {
        host.events.push_back(event);
        runtime.tick(&mut host);
        assert_eq!(
            host.sound_cache.as_ref().unwrap().disk_reads(),
            reads_after_attach,
            "first shot/reload tick after attach read a clip"
        );
    }
    assert_eq!(
        host.sound_play_count, 2,
        "first shot/reload did not play after attach"
    );

    fs::write(temp.path().join("config.toml"), config("muzzle.brake")).unwrap();
    runtime.smoke_reload_loadout(&mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(log.contains("Duke 556_brake.wav"), "{log}");
    let reads_after_swap = host.sound_cache.as_ref().unwrap().disk_reads();
    assert!(
        reads_after_swap > reads_after_attach,
        "swapped fitted part did not preload"
    );
    let plays_before = host.sound_play_count;
    for event in [EVENT_SHOT, EVENT_RELOAD] {
        host.events.push_back(event);
        runtime.tick(&mut host);
        assert_eq!(
            host.sound_cache.as_ref().unwrap().disk_reads(),
            reads_after_swap,
            "first shot/reload tick after swap read a clip"
        );
    }
    assert_eq!(
        host.sound_play_count,
        plays_before + 2,
        "swapped fitted part did not play shot/reload"
    );
}

#[test]
fn sound_cache_evictions_are_logged_through_runtime() {
    let _guard = lock_settings();
    let temp = TempRoot::new("sound-evict-log");
    make_package(temp.path());
    let clip_dir = temp.path().join("assets/attachment_sounds");
    fs::create_dir_all(&clip_dir).unwrap();
    write_valid_wav(&clip_dir.join("Duke 556_suppressor.wav"));
    write_valid_wav(&clip_dir.join("Duke 556_extended-mag.wav"));
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nmagazine = \"magazine.extended\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.sound_cache = Some(WavCache::with_budget(90));
    host.silent_sounds = true;
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(
        log.contains("sound cache: evicted Duke 556_suppressor.wav"),
        "{log}"
    );
    assert!(log.contains("/90 bytes"), "{log}");
    let cache = host.sound_cache.as_ref().unwrap();
    assert!(cache.bytes() <= 90);
    assert_eq!(cache.evictions(), 1);
}

#[test]
fn runtime_model_swap_fits_code_shapes_and_degrades() {
    let _guard = lock_settings();
    let temp = TempRoot::new("model");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.family = Some("sniper".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.models.len(), 1);
    assert!(host.models[0].1.override_glb.is_none());
    assert_eq!(host.models[0].1.placements.len(), 7);
    let log = host.log_text();
    assert!(
        log.contains("fitted 7 game model(s) and 0 code shape fallback(s)"),
        "{log}"
    );
    assert!(!log.contains(": no game model"), "{log}");
    assert!(
        host.models[0]
            .1
            .placements
            .iter()
            .all(|part| part.model_key.is_some()),
        "all fitted parts bind a game model key"
    );

    let mut host2 = FakeHost::normal(WeaponState::stock(7, 30));
    host2.model_error = Some(UNSUPPORTED);
    let mut runtime2 = runtime_for(temp.path(), &mut host2);
    runtime2.tick(&mut host2);
    runtime2.tick(&mut host2);
    let log = host2.log_text();
    assert_eq!(
        log.matches("model swap hook not verified").count(),
        1,
        "{log}"
    );
}

#[test]
fn runtime_uses_game_models_even_when_part_glbs_are_present() {
    let _guard = lock_settings();
    settings::set_spawn_parts(true);
    let temp = TempRoot::new("local-part-glbs");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\noptic = \"optic.scope8x\"\ncharm = \"charm.paracord\"\n",
    )
    .unwrap();
    let parts_dir = temp.path().join("assets/models");
    fs::create_dir_all(&parts_dir).unwrap();
    for item in ["muzzle.suppressor", "optic.scope8x"] {
        fs::copy(
            repo_root().join(format!("assets/models/{item}.glb")),
            parts_dir.join(format!("{item}.glb")),
        )
        .unwrap();
    }
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.models.len(), 1);
    let model = &host.models[0].1;
    assert_eq!(model.placements.len(), 3);

    let muzzle = model
        .placements
        .iter()
        .find(|part| part.slot == "muzzle")
        .unwrap();
    assert_eq!(muzzle.model_name.as_deref(), Some("w_at_pi_suppressor_01"));
    assert_eq!(
        muzzle.model_key,
        Some(model_key::model_key64("w_at_pi_suppressor_01"))
    );
    assert!(muzzle.scale.iter().all(|value| *value > 0.0));

    let charm = model
        .placements
        .iter()
        .find(|part| part.slot == "charm")
        .unwrap();
    assert_eq!(charm.model_name.as_deref(), Some("w_at_rail_side_01"));
    assert_eq!(
        charm.model_key,
        Some(model_key::model_key64("w_at_rail_side_01"))
    );

    let log = host.log_text();
    assert!(
        log.contains(
            "part model: muzzle muzzle.suppressor -> w_at_pi_suppressor_01 0x70E99EEAABEE0EC2"
        ),
        "{log}"
    );
    assert!(
        log.contains(
            "attachment coverage: 58 of 58 parts have a game model; 0 use code shape fallback"
        ),
        "{log}"
    );
    assert!(!log.contains("high-detail GLB"), "{log}");
    assert!(
        host.spawned_parts
            .iter()
            .any(|(slot, key, _, _)| slot == "muzzle"
                && *key == model_key::model_key64("w_at_pi_suppressor_01")),
        "spawned: {:?}",
        host.spawned_parts
    );
    assert!(
        host.spawned_parts
            .iter()
            .any(|(slot, key, _, _)| slot == "charm"
                && *key == model_key::model_key64("w_at_rail_side_01")),
        "spawned: {:?}",
        host.spawned_parts
    );
}

#[test]
fn runtime_model_swap_runs_when_stat_offsets_are_not_ready() {
    let _guard = lock_settings();
    let temp = TempRoot::new("model-no-stats");
    make_package(temp.path());
    let mut state = WeaponState::stock(7, 30);
    state.flags = WEAPON_EQUIPPED;
    let mut host = FakeHost::normal(state);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(host.writes.is_empty(), "no stat write without offsets");
    assert_eq!(host.models.len(), 1, "model hook still runs");
    assert_eq!(host.models[0].0, 7);
    let log = host.log_text();
    assert!(
        log.contains("weapon read has no valid slots or stats"),
        "{log}"
    );
    assert!(log.contains("fitted"), "{log}");
}

#[test]
fn runtime_optional_glb_override_is_used_when_present() {
    let _guard = lock_settings();
    let temp = TempRoot::new("override");
    make_package(temp.path());
    fs::create_dir_all(temp.path().join("assets/models/guns")).unwrap();
    fs::copy(
        repo_root().join("assets/models/guns/rifle.glb"),
        temp.path().join("assets/models/guns/rifle.glb"),
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_model = None;
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.models.len(), 1);
    let model = &host.models[0].1;
    assert!(model
        .override_glb
        .as_ref()
        .unwrap()
        .ends_with("assets/models/guns/rifle.glb"));
    assert!(!model.placements.is_empty());
    assert!(host.log_text().contains("override"));
}

#[test]
fn runtime_missing_or_unsupported_hooks_degrade_safely() {
    let _guard = lock_settings();
    let temp = TempRoot::new("degrade");
    make_package(temp.path());
    let mut host = FakeHost {
        equipped: Some(WeaponState::stock(7, 30)),
        ..FakeHost::default()
    };
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(log.contains("weapon slot/stat hook not verified"), "{log}");
    assert!(log.contains("sound playback not available"), "{log}");
    assert!(log.contains("gun model swap hook not verified"), "{log}");
    assert!(log.contains("event hook not available"), "{log}");
    assert!(host.writes.is_empty());

    let mut host2 = FakeHost::normal(WeaponState::stock(7, 30));
    host2.read_error = Some(UNSUPPORTED);
    let mut runtime2 = runtime_for(temp.path(), &mut host2);
    runtime2.tick(&mut host2);
    runtime2.tick(&mut host2);
    assert!(host2.writes.is_empty());
    assert_eq!(
        host2
            .log_text()
            .matches("attachments stay planned only")
            .count(),
        1,
        "one apply warning"
    );

    let mut host3 = FakeHost::normal(WeaponState::stock(7, 30));
    host3.equipped = None;
    let mut runtime3 = runtime_for(temp.path(), &mut host3);
    runtime3.tick(&mut host3);
    assert!(host3.writes.is_empty());
    host3.equipped = Some(WeaponState::stock(11, 12));
    runtime3.tick(&mut host3);
    assert_eq!(host3.writes.len(), 1);
    assert_eq!(host3.writes[0].weapon_id, 11);

    let mut host4 = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime4 = runtime_for(temp.path(), &mut host4);
    runtime4.tick(&mut host4);
    host4.restore_error = Some(5);
    host4.set_key(DEFAULT_KEYS[1], true);
    runtime4.tick(&mut host4);
    assert!(host4.log_text().contains("restore failed"));
}

#[test]
fn runtime_weapon_switch_restores_old_and_applies_new() {
    let _guard = lock_settings();
    let temp = TempRoot::new("weapon-switch");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.writes.len(), 1);
    assert_eq!(host.models.len(), 1);

    host.equipped = Some(WeaponState::stock(9, 60));
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert_eq!(host.restores, vec![7]);
    assert_eq!(host.writes.len(), 2);
    assert_eq!(host.writes[1].weapon_id, 9);
    assert_eq!(host.writes[1].rounds, 96);
    assert_eq!(host.models.len(), 2);
    assert_eq!(host.models[1].0, 9);
}

#[test]
fn runtime_key_actions_open_log_and_reload_config() {
    let _guard = lock_settings();
    let temp = TempRoot::new("keys-actions");
    make_package(temp.path());
    let keys_path = temp.path().join("bolt-on-keys.ini");
    fs::write(
        &keys_path,
        "open_editor = F1\ntoggle = F2\nreload = F3\nbad = F4\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), Some(keys_path), &mut host);
    runtime.tick(&mut host);
    assert!(host.log_text().contains("keybind file"));
    assert!(host.log_text().contains("unknown action `bad`"));

    // F1 open_editor writes the loadout and plan to the log.
    host.set_key(0x70, true);
    runtime.tick(&mut host);
    assert!(host.log_text().contains("editor: loadout: family rifle"));
    assert!(host.log_text().contains("editor: gun"));
    assert!(host.log_text().contains("LookupModelByKey"));
    host.set_key(0x70, false);
    runtime.tick(&mut host);
    bolt_on_mod::editor_win::close();
    runtime.tick(&mut host);

    // Rewrite config.toml: only the suppressor. F3 reload applies it.
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    host.set_key(0x72, true);
    runtime.tick(&mut host);
    assert!(host.log_text().contains("reload: loadout family rifle"));
    let last = host.writes.last().unwrap();
    assert_eq!(last.slot_text(0), "muzzle.suppressor");
    assert_eq!(last.slot_text(1), "");
    assert!((last.stats[0] - 92.0).abs() < 0.001);
    host.set_key(0x72, false);
    runtime.tick(&mut host);

    // Broken config keeps the previous loadout.
    let writes_before = host.writes.len();
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\n[items]\nmuzzle = \"muzzle.nope\"\n",
    )
    .unwrap();
    host.set_key(0x72, true);
    runtime.tick(&mut host);
    assert!(host.log_text().contains("keeping previous loadout"));
    assert_eq!(host.writes.len(), writes_before);
    assert_eq!(
        runtime
            .loadout
            .as_ref()
            .unwrap()
            .config
            .items
            .get("muzzle")
            .unwrap(),
        "muzzle.suppressor"
    );
}

#[test]
fn keybind_file_is_read_from_plain_text() {
    let temp = TempRoot::new("keyfile");
    let path = temp.path().join("keys.ini");
    fs::write(
        &path,
        "# plain file\nopen_editor = F1\ntoggle = G\nreload = F3\n",
    )
    .unwrap();
    let keys = load_keybinds(Some(&path));
    assert!(keys.from_file);
    assert_eq!(
        keys.keys,
        [0x70, b'G' as u32, 0x72, 0x74, 0x76, 0x78, 0x79]
    );
    let missing = load_keybinds(Some(&temp.path().join("none.ini")));
    assert_eq!(missing.keys, DEFAULT_KEYS);
    assert!(!missing.from_file);
}

#[test]
fn glb_validation_and_model_paths() {
    let root = repo_root();
    for name in ["carbine", "rifle", "marksman"] {
        let path = root.join("assets/models/guns").join(format!("{name}.glb"));
        let info = validate_glb(&path).unwrap();
        assert!(info.file_len > 20);
        assert!(info.json_len > 2);
    }
    assert_eq!(model_for_family("pistol"), Some("carbine"));
    assert_eq!(model_for_family("smg"), Some("carbine"));
    assert_eq!(model_for_family("rifle"), Some("rifle"));
    assert_eq!(model_for_family("sniper"), Some("marksman"));
    assert_eq!(model_for_family("lmg"), Some("marksman"));
    assert_eq!(model_for_family("shotgun"), Some("marksman"));
    assert_eq!(model_for_family("unknown"), None);
    assert!(model_path(&root, "rifle")
        .unwrap()
        .ends_with("assets/models/guns/rifle.glb"));

    for name in ["carbine", "rifle", "marksman"] {
        let path = root.join("assets/models/guns").join(format!("{name}.glb"));
        let nodes = attachment_nodes(&path).unwrap();
        // Existing gun GLBs stay untouched, so they carry the 10 core attach
        // nodes; the four new mounts are mapped offline in index.json.
        assert_eq!(nodes.len(), 10, "{name} attachment nodes");
        for slot in [
            "muzzle",
            "barrel",
            "optic",
            "underbarrel",
            "laser",
            "magazine",
            "stock",
            "ammo",
            "charm",
            "paint",
        ] {
            let node = nodes
                .get(slot)
                .unwrap_or_else(|| panic!("{name} missing {slot}"));
            assert!(node.is_sane());
            assert!(node.scale.iter().all(|v| (*v - 1.0).abs() < 1e-6));
        }
        let mut items = BTreeMap::new();
        items.insert("muzzle".to_string(), "muzzle.suppressor".to_string());
        let (placements, fallbacks) = placements_for_items(&nodes, &items);
        assert_eq!(placements.len(), 1);
        assert!(fallbacks.is_empty());
    }

    let temp = TempRoot::new("badglb");
    fs::write(temp.path().join("bad.glb"), b"not a glb").unwrap();
    assert!(validate_glb(&temp.path().join("bad.glb")).is_err());
}

#[test]
fn runtime_missing_attachment_node_falls_back_and_logs() {
    let _guard = lock_settings();
    let temp = TempRoot::new("missing-node");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.named_models = Some(Vec::new());
    let mut model = test_gun_model();
    model.nodes.remove("magazine");
    host.gun_model = Some(model);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.models.len(), 1);
    let placements = &host.models[0].1.placements;
    assert_eq!(placements.len(), 7);
    let magazine = placements.iter().find(|p| p.slot == "magazine").unwrap();
    assert!(magazine.fell_back);
    assert!((magazine.max()[1] - magazine.anchor[1]).abs() < 1e-5);
    let log = host.log_text();
    assert!(
        log.contains("no attach node for magazine=magazine.extended"),
        "{log}"
    );
    assert!(
        log.contains("placed from the rifle bounding box edge"),
        "{log}"
    );
}

#[test]
fn asset_root_finds_both_bbc_mods_drop_layouts() {
    let temp = TempRoot::new("layout");
    let larp = temp.path().join("Larp");
    let dll_dir = larp.join("bin").join("mods");
    let data = larp.join("mods").join("BoltOn");
    fs::create_dir_all(&dll_dir).unwrap();
    fs::create_dir_all(&data).unwrap();
    make_package(&data);
    fs::write(data.join("bolt-on-keys.ini"), "open_editor = F1\n").unwrap();

    assert_eq!(larp_root_from_dir(&dll_dir), larp);
    assert_eq!(larp_root_from_dir(&larp.join("mods")), larp);
    assert_eq!(larp_root_from_dir(&larp.join("bin")), larp);
    assert_eq!(larp_root_from_dir(&larp), larp);
    let found = resolve_asset_root_from(Some(&dll_dir), None).unwrap();
    assert_eq!(found, data);
    let user_drop = resolve_asset_root_from(Some(&larp.join("mods")), None).unwrap();
    assert_eq!(user_drop, data);
    let exe_bin = resolve_asset_root_from(None, Some(&larp.join("bin"))).unwrap();
    assert_eq!(exe_bin, data);
    let keys = resolve_keys_path(Some(&found));
    assert_eq!(keys, data.join("bolt-on-keys.ini"));
}

#[test]
fn attachment_matrix_conversion_from_known_bone() {
    let pose = GunPose {
        right: [1.0, 0.0, 0.0],
        forward: [0.0, 0.0, 1.0],
        up: [0.0, -1.0, 0.0],
        position: [12.25, -4.5, 1.75],
        scale: [1.0, 1.0, 1.0],
    };
    let matrix = bolt_on_mod::attach::matrix_from_bone(&pose);
    assert_eq!(matrix.right, [1.0, 0.0, 0.0, 0.0]);
    assert_eq!(matrix.forward, [0.0, 0.0, 1.0, 0.0]);
    assert_eq!(matrix.up, [0.0, -1.0, 0.0, 0.0]);
    assert_eq!(
        matrix.position,
        bolt_on_mod::attach::pack_world_pos(pose.position)
    );
    let back = bolt_on_mod::attach::unpack_world_pos(matrix.position);
    for (axis, value) in back.iter().enumerate() {
        assert!((*value - pose.position[axis]).abs() < 1e-4);
    }
    assert!(bolt_on_mod::attach::pose_is_sane(&pose));
}

#[test]
fn runtime_attachment_parts_follow_a_moving_gun() {
    let _guard = lock_settings();
    let temp = TempRoot::new("attach-follow");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let gun_key = 0x1234_5678_9ABC_DEF0u64;
    host.gun_key = Some(gun_key);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.spawned_parts.len(), 7);
    let muzzle_key = model_key::model_key64("w_at_pi_suppressor_01");
    let spawn_key = |slot: &str| {
        host.spawned_parts
            .iter()
            .find(|part| part.0 == slot)
            .map(|part| part.1)
            .unwrap()
    };
    assert_eq!(spawn_key("muzzle"), muzzle_key);
    assert_eq!(
        spawn_key("optic"),
        model_key::model_key64("w_at_optic_dot_01")
    );
    assert_eq!(
        spawn_key("stock"),
        model_key::model_key64("w_at_sg_shellsaddle_01"),
        "stock geometry fallback"
    );
    let log = host.log_text();
    assert!(
        log.contains(&format!(
            "attach: spawned muzzle model 0x{muzzle_key:016X} (w_at_pi_suppressor_01)"
        )),
        "{log}"
    );
    assert!(log.contains("attach: matrix ok"), "{log}");

    let placement = host.models[0]
        .1
        .placements
        .iter()
        .find(|part| part.slot == "muzzle")
        .unwrap()
        .clone();
    let handle = host
        .spawned_parts
        .iter()
        .find(|part| part.0 == "muzzle")
        .unwrap()
        .2;
    host.updated_parts.clear();
    let moved = test_gun_pose([5.0, -2.0, 1.0]);
    host.attach_pose = Some(moved);
    runtime.tick(&mut host);
    let expected = bolt_on_mod::attach::place_on_bone(&moved, &placement);
    let followed = host.updated_parts.iter().any(|(object, pose)| {
        *object == handle
            && (pose.position[0] - expected.position[0]).abs() < 1e-5
            && (pose.position[1] - expected.position[1]).abs() < 1e-5
            && (pose.position[2] - expected.position[2]).abs() < 1e-5
    });
    assert!(followed, "muzzle did not follow the moved bone");
}

#[test]
fn runtime_attachment_parts_are_freed_on_part_change_and_unequip() {
    let _guard = lock_settings();
    let temp = TempRoot::new("attach-free");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let initial: Vec<(String, usize)> = host
        .spawned_parts
        .iter()
        .map(|part| (part.0.clone(), part.2))
        .collect();
    let muzzle_handle = initial.iter().find(|(slot, _)| slot == "muzzle").unwrap().1;
    let other_handles: Vec<usize> = initial
        .iter()
        .filter(|(slot, _)| slot != "muzzle")
        .map(|(_, handle)| *handle)
        .collect();

    // Change the loadout to only a muzzle: every other part object is freed.
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    host.freed_parts.clear();
    host.set_key(DEFAULT_KEYS[2], true);
    runtime.tick(&mut host);
    host.set_key(DEFAULT_KEYS[2], false);
    runtime.tick(&mut host);
    for handle in &other_handles {
        assert!(host.freed_parts.contains(handle), "part {handle} not freed");
    }
    assert!(!host.freed_parts.contains(&muzzle_handle));

    // Unequip: the gun is gone, so the remaining muzzle object is freed.
    host.freed_parts.clear();
    host.equipped = None;
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(host.freed_parts.contains(&muzzle_handle));
}

#[test]
fn runtime_attachment_uses_stand_in_model_and_missing_call_keeps_running() {
    let _guard = lock_settings();
    let temp = TempRoot::new("attach-model");
    make_package(temp.path());
    let keys_path = temp.path().join("bolt-on-keys.ini");
    fs::write(
        &keys_path,
        "open_editor = F1\ntoggle = F2\nreload = F3\nstand_in_model = 0xCBDE_FCAE_0147_919B\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    // Keep only the muzzle model in the catalog so the stock part exercises
    // the unmatched stand_in_model path while muzzle still uses its game key.
    host.named_models = Some(vec![NamedModel {
        name: "w_at_pi_suppressor_01".to_string(),
        key: model_key::model_key64("w_at_pi_suppressor_01"),
    }]);
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), Some(keys_path), &mut host);
    runtime.tick(&mut host);
    let stand_in = 0xCBDE_FCAE_0147_919Bu64;
    let muzzle_key = model_key::model_key64("w_at_pi_suppressor_01");
    let muzzle = host
        .spawned_parts
        .iter()
        .find(|part| part.0 == "muzzle")
        .unwrap();
    let stock = host
        .spawned_parts
        .iter()
        .find(|part| part.0 == "stock")
        .unwrap();
    assert_eq!(muzzle.1, muzzle_key, "game model wins over stand_in_model");
    assert_eq!(stock.1, stand_in, "only unmatched parts use stand_in_model");
    let log = host.log_text();
    assert!(log.contains("stand_in_model 0xCBDEFCAE0147919B"), "{log}");
    assert!(
        log.contains(&format!(
            "attach: spawned muzzle model 0x{muzzle_key:016X} (w_at_pi_suppressor_01)"
        )),
        "{log}"
    );
    assert!(
        log.contains("attach: fallback stock uses code shape stick for stock.heavy"),
        "{log}"
    );

    let temp2 = TempRoot::new("attach-missing");
    make_package(temp2.path());
    let mut host2 = FakeHost::normal(WeaponState::stock(7, 30));
    host2.attach_missing = Some("EntityRef16ToEntity");
    let mut runtime2 = runtime_for(temp2.path(), &mut host2);
    runtime2.tick(&mut host2);
    runtime2.tick(&mut host2);
    let log2 = host2.log_text();
    assert_eq!(
        log2.matches("attach: missing EntityRef16ToEntity").count(),
        1,
        "{log2}"
    );
    assert!(host2.spawned_parts.is_empty());
    assert_eq!(host2.writes.len(), 1, "weapon path kept running");
    assert_eq!(host2.models.len(), 1, "model path kept running");
}

#[test]
fn attach_missing_after_spawn_frees_live_parts() {
    let _guard = lock_settings();
    let temp = TempRoot::new("attach-missing-frees");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let live = active_objects(&host);
    assert!(!live.is_empty(), "no parts spawned before the attach error");
    host.attach_missing = Some("EntityRef16ToEntity");
    runtime.tick(&mut host);
    assert!(
        active_objects(&host).is_empty(),
        "parts stayed live after attach turned off: {:?}",
        active_objects(&host)
    );
    for object in live {
        assert!(
            host.freed_parts.contains(&object),
            "object {object} was not freed"
        );
    }
    assert_eq!(
        host.log_text()
            .matches("attach: missing EntityRef16ToEntity")
            .count(),
        1,
        "{}",
        host.log_text()
    );
    runtime.shutdown(&mut host);
}

#[test]
fn attach_missing_during_spawn_frees_earlier_parts() {
    let _guard = lock_settings();
    let temp = TempRoot::new("attach-spawn-missing-frees");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.attach_fail_at_part_count = Some(1);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.spawned_parts.len(), 1);
    assert!(
        active_objects(&host).is_empty(),
        "earlier part stayed live after a later spawn failed: {:?}",
        active_objects(&host)
    );
    assert_eq!(host.freed_parts, vec![host.spawned_parts[0].2]);
    runtime.shutdown(&mut host);
}

#[test]
fn runtime_attachment_switch_frees_and_restarts_the_path() {
    let _guard = lock_settings();
    let temp = TempRoot::new("attach-switch");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let spawned = host.spawned_parts.len();
    assert!(spawned > 0);
    settings::set_spawn_parts(false);
    runtime.tick(&mut host);
    assert_eq!(host.freed_parts.len(), spawned);
    let spawned_after_off = host.spawned_parts.len();
    runtime.tick(&mut host);
    assert_eq!(host.spawned_parts.len(), spawned_after_off);
    settings::set_spawn_parts(true);
    runtime.tick(&mut host);
    assert!(host.spawned_parts.len() > spawned_after_off);
}

#[test]
fn hook_report_requires_every_feature_hook() {
    let mut report = VerifyReport::default();
    for spec in bolt_on_mod::hooks::SPECS.iter() {
        if spec.verified {
            report.verified.push(spec.name);
        } else {
            report.unverified.push(spec.name);
        }
    }
    assert!(!report.feature_ready(FEATURE_ATTACHMENTS));
    assert!(!report.feature_ready(FEATURE_MODEL));
    assert!(!report.feature_ready(FEATURE_SOUND_EVENTS));
    assert!(report.any_unverified());
    report.patched = vec!["GunModelSwap"];
    assert!(report.feature_ready(FEATURE_MODEL));
    assert!(!report.feature_ready(FEATURE_ATTACHMENTS));
    report.patched.push("ShotEvent");
    // ReloadEvent has no verified hook, so the shot hook is enough for the event feature.
    assert!(report.feature_ready(FEATURE_SOUND_EVENTS));
    let pattern = Pattern::parse("48 8B 05").unwrap();
    assert_eq!(pattern.exact_bytes(), Some(vec![0x48, 0x8B, 0x05]));
}

fn make_composite_package(root: &Path) {
    make_package(root);
    fs::copy(
        repo_root().join("config-attachment-models.toml"),
        root.join("config-attachment-models.toml"),
    )
    .unwrap();
}

fn seed_recipe_bounds(host: &mut FakeHost, root: &Path) {
    let (table, warnings) = model_key::load_attachment_model_table(Some(root));
    assert!(warnings.is_empty(), "{warnings:?}");
    let catalog = model_key::game_model_catalog();
    let bounds = GunBounds {
        min: [-0.10, -0.03, -0.03],
        max: [0.10, 0.03, 0.03],
    };
    for raw in table.values() {
        let specs = model_key::parse_recipe_row(raw).unwrap();
        for spec in specs {
            let model = catalog
                .iter()
                .find(|model| model.name.eq_ignore_ascii_case(&spec.model))
                .unwrap_or_else(|| panic!("recipe model {} not in catalog", spec.model));
            host.part_bounds.insert(model.key, bounds);
        }
    }
}

fn pose_close(left: &GunPose, right: &GunPose) -> bool {
    let vector_close =
        |a: [f32; 3], b: [f32; 3]| (0..3).all(|axis| (a[axis] - b[axis]).abs() < 1e-4);
    vector_close(left.right, right.right)
        && vector_close(left.forward, right.forward)
        && vector_close(left.up, right.up)
        && vector_close(left.position, right.position)
}

fn active_objects(host: &FakeHost) -> BTreeSet<usize> {
    let freed: BTreeSet<usize> = host.freed_parts.iter().copied().collect();
    host.spawned_parts
        .iter()
        .map(|(_, _, object, _)| *object)
        .filter(|object| !freed.contains(object))
        .collect()
}

#[test]
fn runtime_spawns_composite_recipe_models_and_editor_preview_matches() {
    let _guard = lock_settings();
    let temp = TempRoot::new("recipe-preview");
    make_composite_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.family = Some("rifle".to_string());
    seed_recipe_bounds(&mut host, temp.path());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);

    assert_eq!(
        host.spawned_parts.len(),
        12,
        "spawned: {:?}",
        host.spawned_parts
    );
    let catalog = model_key::game_model_catalog();
    let (table, _) = model_key::load_attachment_model_table(Some(temp.path()));
    let recipe_for = |slot: &str, item: &str| {
        model_key::resolve_attachment_recipe_choice(slot, item, &catalog, &table)
            .unwrap()
            .models
    };
    let barrel_recipe = recipe_for("barrel", "barrel.long");
    assert_eq!(barrel_recipe.len(), 3);
    let barrel_spawns: Vec<(String, u64, usize, GunPose)> = host
        .spawned_parts
        .iter()
        .filter(|(slot, _, _, _)| slot == "barrel")
        .cloned()
        .collect();
    assert_eq!(barrel_spawns.len(), 3);
    let stock_spawns = host
        .spawned_parts
        .iter()
        .filter(|(slot, _, _, _)| slot == "stock")
        .count();
    assert_eq!(stock_spawns, 4);
    let runtime_placements = host.models.last().unwrap().1.placements.clone();
    let barrel_placement = runtime_placements
        .iter()
        .find(|placement| placement.slot == "barrel")
        .unwrap();
    assert_eq!(barrel_placement.recipe.len(), 3);
    for (index, piece) in barrel_placement.recipe.iter().enumerate() {
        assert_eq!(barrel_spawns[index].1, piece.key);
        assert_eq!(barrel_spawns[index].1, barrel_recipe[index].key);
        assert_eq!(piece.offset, barrel_recipe[index].offset);
        let expected = attach::place_local_on_bone(
            &host.attach_pose.unwrap(),
            piece.local_origin,
            piece.rotation,
            piece.scale,
        );
        assert!(
            pose_close(&barrel_spawns[index].3, &expected),
            "spawn pose {}: {:?} vs {:?}",
            index,
            barrel_spawns[index].3,
            expected
        );
    }

    let session = runtime.build_editor_session(&mut host).unwrap();
    assert_eq!(session.placements(), runtime_placements);
    let preview = session
        .preview_parts()
        .into_iter()
        .find(|part| part.slot == "barrel")
        .unwrap();
    assert_eq!(preview.models.len(), 3);
    for (index, piece) in barrel_placement.recipe.iter().enumerate() {
        let model = &preview.models[index];
        assert_eq!(model.name, piece.name);
        assert_eq!(model.key, piece.key);
        assert_eq!(model.offset, piece.offset);
        assert_eq!(model.tint, piece.tint);
        let bounds = shape::placed_model_bounds(barrel_placement, piece);
        assert_eq!(model.min, bounds.min);
        assert_eq!(model.max, bounds.max);
    }
}

#[test]
fn runtime_recipe_cleanup_is_exact_on_swap_unequip_stop_and_shutdown() {
    let _guard = lock_settings();
    let temp = TempRoot::new("recipe-cleanup");
    make_composite_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    seed_recipe_bounds(&mut host, temp.path());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.spawned_parts.len(), 12);
    let old_barrel: BTreeSet<usize> = host
        .spawned_parts
        .iter()
        .filter(|(slot, _, _, _)| slot == "barrel")
        .map(|(_, _, object, _)| *object)
        .collect();
    assert_eq!(old_barrel.len(), 3);

    // Swap the barrel part: every old barrel model is freed and the new
    // recipe's models replace them with no orphan left behind.
    let config_path = temp.path().join("config.toml");
    let text = fs::read_to_string(&config_path).unwrap();
    fs::write(
        &config_path,
        text.replace("barrel = \"barrel.long\"", "barrel = \"barrel.short\""),
    )
    .unwrap();
    host.set_key(DEFAULT_KEYS[2], true);
    runtime.tick(&mut host);
    host.set_key(DEFAULT_KEYS[2], false);
    runtime.tick(&mut host);
    for object in &old_barrel {
        assert!(
            host.freed_parts.contains(object),
            "swap left old model {object}"
        );
    }
    let active = active_objects(&host);
    let active_barrel_keys: Vec<u64> = host
        .spawned_parts
        .iter()
        .filter(|(slot, _, object, _)| slot == "barrel" && active.contains(object))
        .map(|(_, key, _, _)| *key)
        .collect();
    let catalog = model_key::game_model_catalog();
    let (table, _) = model_key::load_attachment_model_table(Some(temp.path()));
    let short_recipe =
        model_key::resolve_attachment_recipe_choice("barrel", "barrel.short", &catalog, &table)
            .unwrap()
            .models;
    assert_eq!(active_barrel_keys.len(), 3);
    let mut expected_keys: Vec<u64> = short_recipe.iter().map(|model| model.key).collect();
    expected_keys.sort();
    let mut active_sorted = active_barrel_keys.clone();
    active_sorted.sort();
    assert_eq!(active_sorted, expected_keys);
    assert_eq!(active.len(), 12);

    // Unequip the weapon: every model of every recipe is freed.
    host.equipped = None;
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(active_objects(&host).is_empty(), "unequip left objects");

    // Stop attachment spawning: every model is freed.
    let temp_stop = TempRoot::new("recipe-stop");
    make_composite_package(temp_stop.path());
    let mut host_stop = FakeHost::normal(WeaponState::stock(7, 30));
    seed_recipe_bounds(&mut host_stop, temp_stop.path());
    let mut runtime_stop = runtime_for(temp_stop.path(), &mut host_stop);
    runtime_stop.tick(&mut host_stop);
    assert_eq!(host_stop.spawned_parts.len(), 12);
    settings::set_spawn_parts(false);
    runtime_stop.tick(&mut host_stop);
    assert!(active_objects(&host_stop).is_empty(), "stop left objects");
    assert!(host_stop.log_text().contains("attach: off"));
    settings::set_spawn_parts(true);

    // Mod shutdown: every model is freed and counted.
    let temp_shutdown = TempRoot::new("recipe-shutdown");
    make_composite_package(temp_shutdown.path());
    let mut host_shutdown = FakeHost::normal(WeaponState::stock(7, 30));
    seed_recipe_bounds(&mut host_shutdown, temp_shutdown.path());
    let mut runtime_shutdown = runtime_for(temp_shutdown.path(), &mut host_shutdown);
    runtime_shutdown.tick(&mut host_shutdown);
    assert_eq!(host_shutdown.spawned_parts.len(), 12);
    runtime_shutdown.shutdown(&mut host_shutdown);
    assert!(
        active_objects(&host_shutdown).is_empty(),
        "shutdown left objects"
    );
    assert!(
        host_shutdown
            .log_text()
            .contains("shutdown: freed 12 model(s) in 7 part(s)"),
        "{}",
        host_shutdown.log_text()
    );
    assert!(
        host_shutdown
            .log_text()
            .contains("objects: spawned 12, freed 12, live 0 at shutdown"),
        "{}",
        host_shutdown.log_text()
    );
}

#[test]
fn shutdown_warns_when_a_free_fails_and_leaves_an_orphan() {
    let _guard = lock_settings();
    let temp = TempRoot::new("orphan-warning");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(!host.spawned_parts.is_empty());
    host.fail_free = true;
    runtime.shutdown(&mut host);
    let logs = host.log_text();
    assert!(logs.contains("objects: spawned"), "{logs}");
    assert!(logs.contains("have no matching free"), "{logs}");
}

#[test]
fn old_config_version_is_rejected_and_stock_loadout_still_works() {
    let error = parse_config("version = 2\nfamily = \"rifle\"\n").unwrap_err();
    assert!(error.contains("version 2"), "{error}");
    assert!(error.contains("stock fallback"), "{error}");
    let stock = bolt_on_mod::sets::stock_loadout().unwrap();
    assert_eq!(stock.config.family, "rifle");
    assert!(stock.config.items.is_empty());
}

#[test]
fn missing_config_and_key_file_fall_back_with_a_clear_log() {
    let _guard = lock_settings();
    let temp = TempRoot::new("missing-config");
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let _runtime = runtime_for(temp.path(), &mut host);
    let logs = host.log_text();
    assert!(
        logs.contains("config fallback: using the Stock set"),
        "{logs}"
    );
    assert!(
        logs.contains("keybinds: no keybind file; using defaults"),
        "{logs}"
    );
}

#[test]
fn steady_state_attach_tick_allocates_nothing() {
    let _guard = lock_settings();
    let temp = TempRoot::new("no-alloc");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(!host.spawned_parts.is_empty(), "no part spawned");
    // Warm the pose cache and the one-time matrix log line.
    runtime.tick(&mut host);
    host.updated_parts.clear();

    start_alloc_count();
    runtime.tick(&mut host);
    let allocations = stop_alloc_count();

    assert_eq!(
        allocations, 0,
        "steady-state attach tick allocated {allocations} time(s)"
    );
    assert!(
        host.updated_parts.is_empty(),
        "unchanged pose still wrote matrices"
    );
}

#[test]
fn steady_laser_tick_allocates_nothing() {
    let _guard = lock_settings();
    let temp = TempRoot::new("laser-no-alloc");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nlaser = \"laser.dbla\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    let (beam, dot) = laser_object_ids(&host);
    assert!(beam != 0 && dot != 0);

    start_alloc_count();
    runtime.tick(&mut host);
    let allocations = stop_alloc_count();
    assert_eq!(allocations, 0, "steady laser tick allocated {allocations} time(s)");
}

#[test]
fn steady_editor_fallback_tick_allocates_nothing() {
    let _guard = lock_settings();
    let temp = TempRoot::new("fallback-no-alloc");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_model = Some(test_gun_model());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let session = runtime.build_editor_session(&mut host).unwrap();
    runtime.editor_fallback = Some(session);
    runtime.tick(&mut host);

    start_alloc_count();
    runtime.tick(&mut host);
    let allocations = stop_alloc_count();
    assert_eq!(
        allocations, 0,
        "steady editor fallback tick allocated {allocations} time(s)"
    );
}

#[test]
fn runtime_partial_recipe_spawn_failure_frees_earlier_models() {
    let _guard = lock_settings();
    let temp = TempRoot::new("recipe-partial");
    make_composite_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    seed_recipe_bounds(&mut host, temp.path());
    host.fail_spawn_key = Some(model_key::model_key64("w_at_sr_muzzle_01"));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let barrel_spawns: Vec<usize> = host
        .spawned_parts
        .iter()
        .filter(|(slot, _, _, _)| slot == "barrel")
        .map(|(_, _, object, _)| *object)
        .collect();
    assert!(
        !barrel_spawns.is_empty(),
        "the first tube spawned before the failure"
    );
    for object in &barrel_spawns {
        assert!(
            host.freed_parts.contains(object),
            "partial recipe spawn left model {object}"
        );
    }
    let active_barrel = host
        .spawned_parts
        .iter()
        .filter(|(slot, _, object, _)| slot == "barrel" && active_objects(&host).contains(object))
        .count();
    assert_eq!(active_barrel, 0);
    assert!(
        host.log_text().contains("attach: barrel failed (code 42)"),
        "{}",
        host.log_text()
    );
}

#[test]
fn runtime_never_spawns_more_than_the_recipe_cap_for_an_oversized_row() {
    let _guard = lock_settings();
    let temp = TempRoot::new("recipe-cap-runtime");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nbarrel = \"barrel.long\"\n",
    )
    .unwrap();
    let names = &model_key::GAME_MODEL_NAMES[..model_key::MAX_RECIPE_MODELS + 1];
    let row = format!(
        "[{}]",
        names
            .iter()
            .map(|name| format!("{{ model = \"{name}\" }}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    fs::write(
        temp.path().join("config-attachment-models.toml"),
        format!("[models]\n\"barrel.long\" = {row}\n"),
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let barrel_spawns = host
        .spawned_parts
        .iter()
        .filter(|(slot, _, _, _)| slot == "barrel")
        .count();
    assert!(
        barrel_spawns <= 1,
        "oversized recipe must fall back, not spawn {} models",
        barrel_spawns
    );
    assert!(barrel_spawns <= model_key::MAX_RECIPE_MODELS);
    let placement = host
        .models
        .last()
        .unwrap()
        .1
        .placements
        .iter()
        .find(|placement| placement.slot == "barrel")
        .unwrap();
    assert!(placement.recipe.is_empty());
    assert!(placement.model_key.is_none());
}

#[test]
fn composite_recipes_leave_a_stock_gun_shape_and_sounds_untouched() {
    let _guard = lock_settings();
    let temp = TempRoot::new("recipe-stock");
    make_composite_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.gun_key = Some(model_key::model_key64("w_ar_duke_01"));
    seed_recipe_bounds(&mut host, temp.path());
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert!(host.spawned_parts.is_empty(), "stock gun spawned parts");
    assert!(host.sounds.is_empty(), "stock gun played mod sounds");
    assert!(host
        .models
        .iter()
        .all(|(_, model)| model.override_glb.is_none() && model.placements.is_empty()));
    assert!(host
        .writes
        .iter()
        .all(|write| write.slot_text(0).is_empty() && (write.stats[0] - 100.0).abs() < 0.001));
    assert!(host
        .log_text()
        .contains("sound clip: matched Duke 556 -> duke-556"));
}

#[test]
fn settings_parsing_missing_bad_values_comments_and_gun_names() {
    let _guard = lock_settings();
    let temp = TempRoot::new("settings-parse");
    let missing = bolt_on_mod::user_settings::load_settings(Some(temp.path()));
    assert!(missing.mod_enabled);
    assert!(!missing.only_listed);
    assert!(missing.gun_allowed("Duke 556"));
    assert!(missing
        .warnings
        .iter()
        .any(|line| line.contains("settings.ini") && line.contains("using defaults")));

    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = maybe\nonly_listed = 2\n[guns]\nKozlov KZ-59 = yes\n",
    )
    .unwrap();
    let bad = bolt_on_mod::user_settings::load_settings(Some(temp.path()));
    assert!(bad.mod_enabled, "bad mod_enabled must fall back to on");
    assert!(!bad.only_listed);
    assert!(bad.gun_allowed("Kozlov KZ-59"));
    assert!(bad.warnings.iter().any(|line| line.contains("bad value")));

    let parsed = bolt_on_mod::user_settings::parse_settings(
        "; comment\nmod_enabled = 0 # inline\nonly_listed = 1\n\n[guns]\n  Hawk & Little .38 = 0 ; off\nKozlov KZ-59=1\nDuke 556 = 1\n",
    );
    assert!(!parsed.mod_enabled);
    assert!(parsed.only_listed);
    assert!(!parsed.gun_allowed("Hawk & Little .38"));
    assert!(parsed.gun_allowed("Kozlov KZ-59"));
    assert!(parsed.gun_allowed("duke 556"));
    assert!(!parsed.gun_allowed("Arras Flasher"));
    assert!(!parsed.active_for_gun("Arras Flasher"));
}

#[test]
fn mod_off_tick_skips_game_lookups_sounds_and_editor() {
    let _guard = lock_settings();
    let temp = TempRoot::new("off-early-exit");
    make_package(temp.path());
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 0\nonly_listed = 0\n\n[guns]\nDuke 556 = 1\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.events.push_back(EVENT_WEAPON_CHANGED);
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    host.set_key(DEFAULT_KEYS[0], true); // F1 editor
    host.set_key(DEFAULT_KEYS[1], true); // F2 toggle
    host.set_key(DEFAULT_KEYS[3], true); // F5 self-check
    host.set_key(DEFAULT_KEYS[4], true); // F7 box dump
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert_eq!(host.weapon_reads, 0, "off tick read the weapon");
    assert_eq!(host.poll_events_calls, 0, "off tick polled events");
    assert_eq!(host.gun_name_calls, 0, "off tick looked up the gun name");
    assert_eq!(host.gun_model_key_calls, 0, "off tick looked up the gun model");
    assert!(host.writes.is_empty(), "off tick wrote stats");
    assert!(host.restores.is_empty(), "off tick restored a weapon");
    assert!(host.models.is_empty(), "off tick swapped a model");
    assert!(host.spawned_parts.is_empty(), "off tick spawned parts");
    assert!(host.sounds.is_empty(), "off tick played sounds");
    assert!(!host.log_text().contains("editor:"), "{}", host.log_text());
    assert!(
        host.key_queries[..host.key_query_count]
            .iter()
            .all(|vk| *vk == 0x77 || *vk == DEFAULT_KEYS[2]),
        "off tick queried other keys: {:?}",
        &host.key_queries[..host.key_query_count]
    );
    assert!(
        !temp.path().join("assets/sounds/generated").exists(),
        "off tick built the sound bank"
    );
}

#[test]
fn sound_bank_loads_lazily_on_first_fitted_sound_use() {
    let _guard = lock_settings();
    let temp = TempRoot::new("lazy-bank");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    assert!(!temp.path().join("assets/sounds/generated").exists());
    assert!(!host.log_text().contains("sounds: 1 base shot"));
    runtime.tick(&mut host);
    assert!(
        !temp.path().join("assets/sounds/generated").exists(),
        "stock gun loaded the sound bank"
    );
    assert!(!host.log_text().contains("sounds: 1 base shot"));

    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    runtime.smoke_reload_loadout(&mut host);
    assert!(
        !temp.path().join("assets/sounds/generated").exists(),
        "loadout reload built the sound bank before sound use"
    );
    runtime.tick(&mut host);
    assert!(temp.path().join("assets/sounds/generated").exists());
    assert_eq!(host.log_text().matches("sounds: 1 base shot").count(), 1);
    runtime.tick(&mut host);
    assert_eq!(host.log_text().matches("sounds: 1 base shot").count(), 1);
}

#[test]
fn settings_mod_disabled_at_load_does_nothing() {
    let _guard = lock_settings();
    let temp = TempRoot::new("settings-off");
    make_package(temp.path());
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 0\nonly_listed = 0\n\n[guns]\nDuke 556 = 1\nKozlov KZ-59 = 1\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(log.contains("mod disabled by settings.ini"), "{log}");
    assert!(host.writes.is_empty(), "writes: {:?}", host.writes);
    assert!(host.models.is_empty(), "models: {:?}", host.models);
    assert!(
        host.spawned_parts.is_empty(),
        "parts: {:?}",
        host.spawned_parts
    );
    assert!(host.sounds.is_empty(), "sounds: {:?}", host.sounds);
    assert!(host.restores.is_empty(), "restores: {:?}", host.restores);
}

#[test]
fn settings_per_gun_off_stays_stock_and_f3_reload_applies_edit() {
    let _guard = lock_settings();
    let temp = TempRoot::new("settings-gun-off");
    make_package(temp.path());
    let settings_path = temp.path().join("settings.ini");
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[guns]\nDuke 556 = 1\nKozlov KZ-59 = 0\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Kozlov KZ-59".to_string());
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert!(host.writes.is_empty());
    assert!(host.models.is_empty());
    assert!(host.spawned_parts.is_empty());
    assert!(host.sounds.is_empty());
    assert!(host
        .log_text()
        .contains("settings.ini: gun \"Kozlov KZ-59\" is not allowed"));

    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[guns]\nKozlov KZ-59 = 1\nDuke 556 = 1\n",
    )
    .unwrap();
    host.set_key(DEFAULT_KEYS[2], true);
    runtime.tick(&mut host);
    host.set_key(DEFAULT_KEYS[2], false);
    runtime.tick(&mut host);
    assert!(
        !host.writes.is_empty(),
        "F3 reload did not apply allowed gun"
    );
    assert!(!host.models.is_empty(), "F3 reload did not swap model");
    assert!(
        !host.spawned_parts.is_empty(),
        "F3 reload did not spawn parts"
    );
    assert!(host
        .log_text()
        .contains("settings.ini: reload; mod enabled"));
}

#[test]
fn settings_only_listed_blocks_unlisted_gun_and_restores_stock() {
    let _guard = lock_settings();
    let temp = TempRoot::new("settings-only-listed");
    make_package(temp.path());
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 1\nonly_listed = 1\n\n[guns]\nDuke 556 = 1\nKozlov KZ-59 = 0\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(!host.writes.is_empty());
    assert!(!host.spawned_parts.is_empty());
    let writes_before = host.writes.len();

    // Switch to a gun that is not set to 1 in [guns]. It must behave stock,
    // and the previously allowed gun is restored right away.
    host.equipped = Some(WeaponState::stock(8, 30));
    host.gun_name = Some("Arras Flasher".to_string());
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(host.restores.contains(&7), "restores: {:?}", host.restores);
    assert_eq!(host.writes.len(), writes_before, "blocked gun was written");
    assert!(active_objects(&host).is_empty(), "parts still active");
    let models_before = host.models.len();
    host.sounds.clear();
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert_eq!(
        host.models.len(),
        models_before,
        "blocked gun swapped model"
    );
    assert!(host.sounds.is_empty(), "blocked gun played mod sounds");
    assert!(host
        .log_text()
        .contains("settings.ini: gun \"Arras Flasher\" is not allowed"));
}

#[test]
fn settings_f8_toggle_writes_file_and_restores_stock() {
    let _guard = lock_settings();
    let temp = TempRoot::new("settings-f8");
    make_package(temp.path());
    let settings_path = temp.path().join("settings.ini");
    fs::write(
        &settings_path,
        "; keep this comment\nmod_enabled = 1\nonly_listed = 0\n\n[guns]\nDuke 556 = 1\n\n[part_effects]\n; keep this table comment\nmuzzle.suppressor = damage=1\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(!host.writes.is_empty());
    assert!(!host.spawned_parts.is_empty());
    let writes_before = host.writes.len();

    // F8 flips mod_enabled off, writes settings.ini and restores stock.
    host.set_key(0x77, true);
    runtime.tick(&mut host);
    host.set_key(0x77, false);
    runtime.tick(&mut host);
    let text = fs::read_to_string(&settings_path).unwrap();
    assert!(text.contains("mod_enabled = 0"), "{text}");
    assert!(text.contains("; keep this comment"), "{text}");
    assert!(text.contains("; keep this table comment"), "{text}");
    assert!(
        text.contains("muzzle.suppressor = damage=1"),
        "F8 lost the part tune table: {text}"
    );
    assert!(host.restores.contains(&7), "restores: {:?}", host.restores);
    assert!(active_objects(&host).is_empty(), "parts still active");
    assert_eq!(host.writes.len(), writes_before, "F8 off wrote a weapon");
    assert!(host.log_text().contains("mod disabled by F8"));
    host.sounds.clear();
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert!(
        host.sounds.is_empty(),
        "sounds after F8 off: {:?}",
        host.sounds
    );

    // F8 flips it back on and writes 1 again.
    host.set_key(0x77, true);
    runtime.tick(&mut host);
    host.set_key(0x77, false);
    runtime.tick(&mut host);
    let text = fs::read_to_string(&settings_path).unwrap();
    assert!(text.contains("mod_enabled = 1"), "{text}");
    assert!(host.writes.len() > writes_before, "F8 on did not re-apply");
    assert!(!active_objects(&host).is_empty(), "F8 on spawned no parts");
    assert!(host.log_text().contains("mod enabled by F8"));
}

#[test]
fn settings_f3_reload_picks_up_master_switch_edit() {
    let _guard = lock_settings();
    let temp = TempRoot::new("settings-f3");
    make_package(temp.path());
    let settings_path = temp.path().join("settings.ini");
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[guns]\nDuke 556 = 1\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(!host.writes.is_empty());
    let writes_before = host.writes.len();

    fs::write(
        &settings_path,
        "mod_enabled = 0\nonly_listed = 0\n\n[guns]\nDuke 556 = 1\n",
    )
    .unwrap();
    host.set_key(DEFAULT_KEYS[2], true);
    runtime.tick(&mut host);
    host.set_key(DEFAULT_KEYS[2], false);
    runtime.tick(&mut host);
    assert!(host.log_text().contains("mod disabled by settings.ini"));
    assert!(host.restores.contains(&7));
    assert!(active_objects(&host).is_empty());
    assert_eq!(host.writes.len(), writes_before);

    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[guns]\nDuke 556 = 1\n",
    )
    .unwrap();
    host.set_key(DEFAULT_KEYS[2], true);
    runtime.tick(&mut host);
    host.set_key(DEFAULT_KEYS[2], false);
    runtime.tick(&mut host);
    assert!(
        host.writes.len() > writes_before,
        "F3 reload did not re-enable"
    );
    assert!(!active_objects(&host).is_empty());
}

#[test]
fn f3_reload_ignores_lines_after_bad_section_header_and_logs() {
    let _guard = lock_settings();
    let temp = TempRoot::new("f3-bad-section");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let settings_path = temp.path().join("settings.ini");
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n[guns]\nDuke 556 = 0\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(active_objects(&host).is_empty(), "blocked gun spawned parts");

    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n[guns]\nDuke 556 = 0\n[extras\nDuke 556 = 1\nphoto_mode = 1\nmod_enabled = 0\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    let log = host.log_text();
    assert!(log.contains("bad section header"), "{log}");
    assert!(log.contains("settings.ini: reload; mod enabled"), "{log}");
    assert!(
        active_objects(&host).is_empty(),
        "bad header turned the blocked gun on: {log}"
    );
    assert!(
        !log.contains("settings.ini: extras enabled: badge, photo_mode"),
        "{log}"
    );
    assert!(runtime.mod_enabled, "bad header changed mod_enabled");
}

#[test]
fn f3_reload_after_deleted_settings_and_config_keeps_last_loadout_and_logs() {
    let _guard = lock_settings();
    let temp = TempRoot::new("f3-deleted");
    make_package(temp.path());
    let config_path = temp.path().join("config.toml");
    fs::write(
        &config_path,
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let settings_path = temp.path().join("settings.ini");
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n[guns]\nDuke 556 = 0\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(active_objects(&host).is_empty(), "blocked gun spawned parts");

    // Delete both files while the mod is on: F3 falls back to defaults for
    // settings and keeps the last good loadout for the missing config.
    fs::remove_file(&settings_path).unwrap();
    fs::remove_file(&config_path).unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    let log = host.log_text();
    assert!(log.contains("settings.ini: not found"), "{log}");
    assert!(log.contains("using defaults"), "{log}");
    assert!(log.contains("keeping previous loadout"), "{log}");
    assert!(runtime.mod_enabled, "deleted settings must use enabled default");
    assert!(runtime.loadout.is_some(), "deleted config lost the loadout");
    runtime.shutdown(&mut host);
}

#[test]
fn settings_editor_session_shows_mod_and_gun_allowed_state() {
    let _guard = lock_settings();
    let temp = TempRoot::new("settings-editor");
    make_package(temp.path());
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 0\nonly_listed = 1\n\n[guns]\nDuke 556 = 0\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let session = runtime.build_editor_session(&mut host).unwrap();
    assert!(!session.mod_enabled);
    assert!(!session.gun_allowed);
    assert!(session.only_listed);
    let status = session.status_line();
    assert!(status.contains("Mod OFF"), "{status}");
    assert!(status.contains("blocked"), "{status}");

    host.set_key(0x77, true);
    runtime.tick(&mut host);
    host.set_key(0x77, false);
    runtime.tick(&mut host);
    let session = runtime.build_editor_session(&mut host).unwrap();
    assert!(session.mod_enabled);
    assert!(!session.gun_allowed);
    let status = session.status_line();
    assert!(status.contains("Mod ON"), "{status}");
    assert!(status.contains("blocked"), "{status}");
}

#[test]
fn runtime_game_stats_apply_restore_and_never_double_apply() {
    let _guard = lock_settings();
    let temp = TempRoot::new("game-stats");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nbarrel = \"barrel.long\"\nammo = \"ammo.hollow\"\noptic = \"optic.scope8x\"\n",
    )
    .unwrap();
    let mut base = WeaponState::stock(7, 30);
    base.game = GameStats::new(5.0, 6.0, 5.8, 6.2, 25.0);
    base.raw_damage_min = 12.0;
    base.accuracy_block = AccuracyBlock {
        accuracy_spread: 2.5,
        recoil_accuracy_max: 1.0,
        recoil_error_time: 0.0,
        recoil_recovery_rate: 1.0,
        bloom_per_shot: 0.175,
    };
    let mut host = FakeHost::normal(base);
    host.emulate_memory = true;
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);

    assert_eq!(host.writes.len(), 1);
    let first = host.writes[0];
    assert!((first.game.accuracy - 6.8).abs() < 0.001, "long barrel + suppressor");
    assert!(first.game.range > base.game.range);
    assert!(first.game.handling < base.game.handling);
    assert!(first.game.raw_damage > base.game.raw_damage);
    assert!(first.raw_damage_min > base.raw_damage_min);
    assert!(first.accuracy_block.accuracy_spread < base.accuracy_block.accuracy_spread);
    assert!(first.accuracy_block.recoil_accuracy_max < base.accuracy_block.recoil_accuracy_max);
    assert!(first.accuracy_block.bloom_per_shot < base.accuracy_block.bloom_per_shot);
    assert_eq!(first.accuracy_block.recoil_error_time, 0.0);
    assert_eq!(first.accuracy_block.recoil_recovery_rate, 1.0);
    // The fake memory now holds the applied values.
    assert_eq!(host.equipped.unwrap().accuracy_block, first.accuracy_block);

    // Re-applying against already modified memory must use the saved
    // baseline, never scale the modified values a second time.
    runtime.needs_apply = true;
    runtime.tick(&mut host);
    assert_eq!(host.writes.len(), 2);
    assert_eq!(host.writes[1].game, first.game);
    assert_eq!(host.writes[1].accuracy_block, first.accuracy_block);
    assert_eq!(host.writes[1].raw_damage_min, first.raw_damage_min);

    // Turning attachments off restores the exact stock accuracy block and
    // game stats, and restores only once.
    settings::set_attachments(false);
    runtime.tick(&mut host);
    assert_eq!(host.restores, vec![7]);
    assert_eq!(host.equipped.unwrap().accuracy_block, base.accuracy_block);
    assert_eq!(host.equipped.unwrap().game, base.game);
    assert_eq!(host.equipped.unwrap().raw_damage_min, base.raw_damage_min);
    runtime.tick(&mut host);
    assert_eq!(host.restores, vec![7]);

    // Turning back on applies from the restored stock baseline (same values).
    settings::set_attachments(true);
    runtime.tick(&mut host);
    assert_eq!(host.writes.len(), 3);
    assert_eq!(host.writes[2].game, first.game);
    assert_eq!(host.writes[2].accuracy_block, first.accuracy_block);
    assert_eq!(host.writes[2].raw_damage_min, first.raw_damage_min);

    // F3 reload restores stock first, then applies once from that baseline.
    let restores_before = host.restores.len();
    host.set_key(DEFAULT_KEYS[2], true);
    runtime.tick(&mut host);
    host.set_key(DEFAULT_KEYS[2], false);
    runtime.tick(&mut host);
    assert_eq!(host.restores.len(), restores_before + 1);
    let last = *host.writes.last().unwrap();
    assert_eq!(last.game, first.game);
    assert_eq!(last.accuracy_block, first.accuracy_block);
    assert_eq!(last.raw_damage_min, first.raw_damage_min);
    assert_eq!(host.equipped.unwrap().accuracy_block, first.accuracy_block);
    assert_eq!(host.equipped.unwrap().raw_damage_min, first.raw_damage_min);
}

fn laser_object_ids(host: &FakeHost) -> (usize, usize) {
    let beam = host
        .spawned_parts
        .iter()
        .rev()
        .find(|entry| entry.0 == "laser_beam")
        .map(|entry| entry.2)
        .expect("laser beam spawned");
    let dot = host
        .spawned_parts
        .iter()
        .rev()
        .find(|entry| entry.0 == "laser_dot")
        .map(|entry| entry.2)
        .expect("laser dot spawned");
    (beam, dot)
}

fn last_pose_for(host: &FakeHost, object: usize) -> Option<GunPose> {
    host.updated_parts
        .iter()
        .rev()
        .find(|entry| entry.0 == object)
        .map(|entry| entry.1)
}

#[test]
fn f3_reload_frees_parts_when_weapon_read_fails() {
    let _guard = lock_settings();
    let temp = TempRoot::new("reload-read-error");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let spawned = active_objects(&host);
    assert!(!spawned.is_empty(), "no part spawned before reload");
    host.read_error = Some(5);
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    for object in &spawned {
        assert!(
            host.freed_parts.contains(object),
            "old part {object} not freed on reload with read error"
        );
    }
    assert!(
        active_objects(&host).is_empty(),
        "parts remain active after reload with read error: {:?}",
        active_objects(&host)
    );
}

#[test]
fn f3_reload_frees_parts_when_gun_becomes_blocked() {
    let _guard = lock_settings();
    let temp = TempRoot::new("reload-blocked");
    make_package(temp.path());
    let settings_path = temp.path().join("settings.ini");
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[guns]\nDuke 556 = 1\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let spawned = active_objects(&host);
    assert!(!spawned.is_empty(), "no part spawned before reload");
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 1\n\n[guns]\nDuke 556 = 0\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    for object in &spawned {
        assert!(
            host.freed_parts.contains(object),
            "old part {object} not freed when gun became blocked"
        );
    }
    assert!(
        active_objects(&host).is_empty(),
        "parts remain active after blocked reload: {:?}",
        active_objects(&host)
    );
}

#[test]
fn settings_keys_are_primary_with_fallback_and_f3_reload() {
    let _guard = lock_settings();
    let temp = TempRoot::new("keys-settings");
    make_package(temp.path());
    let settings_path = temp.path().join("settings.ini");
    let keys_path = temp.path().join("bolt-on-keys.ini");
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[guns]\nDuke 556 = 1\n\n[keys]\n; settings keys win\nopen_editor = G\nreload = F3\nmod_toggle = F8\n",
    )
    .unwrap();
    fs::write(
        &keys_path,
        "open_editor = F1\ntoggle = H\nreload = F9\nquick_cycle = F9\neditor_photo = Q\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), Some(keys_path.clone()), &mut host);
    runtime.tick(&mut host);
    assert_eq!(runtime.keys.keys[0], b'G' as u32, "settings.ini [keys] wins");
    assert_eq!(runtime.keys.keys[1], b'H' as u32, "missing action comes from fallback");
    assert_eq!(runtime.keys.keys[2], 0x72, "settings.ini reload wins over fallback");
    assert_eq!(runtime.keys.editor.photo, b'Q' as u32, "fallback editor key still works");
    assert!(
        host.log_text().contains("keys: keybind file"),
        "{}",
        host.log_text()
    );
    assert!(
        !host.log_text().contains("both use key"),
        "override must not count as a conflict: {}",
        host.log_text()
    );

    // G opens the editor.
    press_key(&mut host, &mut runtime, b'G' as u32);
    assert!(host.log_text().contains("editor: open requested from F1 key"));
    bolt_on_mod::editor_win::close();
    runtime.tick(&mut host);

    // Edit settings.ini [keys]; F3 reload picks up the new key, comments stay.
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[guns]\nDuke 556 = 1\n\n[keys]\n; keep keys comment\nopen_editor = J\nreload = F3\nmod_toggle = F8\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, 0x72);
    assert_eq!(runtime.keys.keys[0], b'J' as u32);
    assert!(host.log_text().contains("reload: keys open_editor=0x4A"));
    let opens_before = host.logs.iter().filter(|(_, m)| m.contains("editor: open requested")).count();
    press_key(&mut host, &mut runtime, b'G' as u32);
    assert_eq!(
        host.logs.iter().filter(|(_, m)| m.contains("editor: open requested")).count(),
        opens_before,
        "old key must do nothing after reload"
    );
    press_key(&mut host, &mut runtime, b'J' as u32);
    assert_eq!(
        host.logs.iter().filter(|(_, m)| m.contains("editor: open requested")).count(),
        opens_before + 1
    );
    bolt_on_mod::editor_win::close();
    runtime.tick(&mut host);
    let saved = fs::read_to_string(&settings_path).unwrap();
    assert!(saved.contains("; keep keys comment"), "{saved}");
}

#[test]
fn clashing_key_keeps_default_and_never_fires_two_actions() {
    let _guard = lock_settings();
    let temp = TempRoot::new("keys-clash-runtime");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 1\n[guns]\nDuke 556 = 1\n\n[keys]\nopen_editor = F1\ntoggle = F1\nreload = F1\neditor_photo = F1\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(runtime.keys.keys[0], 0x70);
    assert_eq!(runtime.keys.keys[1], 0x71);
    assert_eq!(runtime.keys.keys[2], 0x72);
    assert_eq!(runtime.keys.editor.photo, b'P' as u32);
    let log = host.log_text();
    assert!(log.contains("`toggle` cannot use key 0x70"), "{log}");
    assert!(log.contains("`reload` cannot use key 0x70"), "{log}");
    assert!(log.contains("`editor_photo` cannot use key 0x70"), "{log}");
    press_key(&mut host, &mut runtime, 0x70);
    bolt_on_mod::editor_win::close();
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(!log.contains("toggle: off"), "{log}");
    assert!(!log.contains("toggle: on"), "{log}");
    assert!(!log.contains("settings.ini reload"), "{log}");
}

#[test]
fn extras_runtime_default_off_f3_reload_and_live_editor_sync() {
    let _guard = lock_settings();
    let temp = TempRoot::new("extras-runtime");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\noptic = \"optic.reddot\"\n",
    )
    .unwrap();
    let settings_path = temp.path().join("settings.ini");
    let base = "; keep header\nmod_enabled = 1\nonly_listed = 0\n\n[extras]\n; keep extras comment\nphoto_mode = 0\nloadout_card = 0\n\n[keys]\n; keep keys comment\nopen_editor = F1\nreload = F3\nmod_toggle = F8\n";
    fs::write(&settings_path, base).unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(0x1CDD_313E, 30));
    host.gun_name = Some("Hillinger Heathen".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(
        host.log_text().contains("settings.ini: extras enabled: badge"),
        "{}",
        host.log_text()
    );
    assert!(!host.log_text().contains("photo_mode"), "{}", host.log_text());

    // Badge defaults on; editor extras default off and F10 readout has no reticle.
    let session = runtime.build_editor_session(&mut host).unwrap();
    assert!(session.extras.badge);
    assert!(!session.extras.photo_mode && !session.extras.loadout_card);
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[6]);
    let block = host
        .logs
        .iter()
        .rev()
        .find(|(_, message)| message.starts_with("stats readout:"))
        .map(|(_, message)| message.as_str())
        .expect("F10 did not write a stats block");
    assert!(!block.contains("reticle:"), "{block}");
    assert!(block.ends_with("optic zoom: 1.20"), "{block}");

    // Open editor, turn photo mode on and open photo, then F3 reload turns
    // extras off and closes photo cleanly. On Windows the live window may open
    // instead of the fallback session, so close it and set up the fallback.
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[0]);
    bolt_on_mod::editor_win::close();
    runtime.tick(&mut host);
    let session = runtime.build_editor_session(&mut host).unwrap();
    runtime.editor_fallback = Some(session);
    let fallback = runtime.editor_fallback.as_mut().expect("fallback editor session");
    assert!(!fallback.extras.photo_mode);
    assert!(!fallback.open_photo());
    let on = "; keep header\nmod_enabled = 1\nonly_listed = 0\n\n[extras]\n; keep extras comment\nphoto_mode = 1\nloadout_card = 1\n\n[keys]\n; keep keys comment\nopen_editor = F1\nreload = F3\nmod_toggle = F8\n";
    fs::write(&settings_path, on).unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    assert!(host.log_text().contains(
        "settings.ini: extras enabled: badge, photo_mode, loadout_card"
    ));
    let reopened = runtime.build_editor_session(&mut host).unwrap();
    assert_eq!(reopened.extras, bolt_on_mod::user_settings::Extras::ALL_ON);
    let fallback = runtime.editor_fallback.as_mut().expect("fallback stays ready");
    assert_eq!(fallback.extras, bolt_on_mod::user_settings::Extras::ALL_ON);
    assert!(fallback.open_photo());
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[6]);
    let block = host
        .logs
        .iter()
        .rev()
        .find(|(_, message)| message.starts_with("stats readout:"))
        .map(|(_, message)| message.as_str())
        .expect("F10 did not write a stats block");
    assert!(block.ends_with("optic zoom: 1.20"), "{block}");

    // F3 back to off closes the open fallback photo and updates the session.
    fs::write(&settings_path, base).unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    let fallback = runtime.editor_fallback.as_ref().expect("fallback stays ready");
    assert_eq!(fallback.extras, bolt_on_mod::user_settings::Extras::default());
    assert!(!fallback.photo.open, "extras off must not leave photo half open");

    // F8 writes mod_enabled and keeps [extras] and [keys] comments.
    press_key(&mut host, &mut runtime, 0x77);
    let saved = fs::read_to_string(&settings_path).unwrap();
    assert!(saved.contains("mod_enabled = 0"), "{saved}");
    assert!(saved.contains("; keep extras comment"), "{saved}");
    assert!(saved.contains("photo_mode = 0"), "{saved}");
    assert!(saved.contains("loadout_card = 0"), "{saved}");
    assert!(saved.contains("; keep keys comment"), "{saved}");
    assert!(saved.contains("open_editor = F1"), "{saved}");
    assert!(saved.contains("mod_toggle = F8"), "{saved}");
}

#[test]
fn laser_partial_spawn_failure_counts_beam_once() {
    let _guard = lock_settings();
    let temp = TempRoot::new("laser-partial-spawn");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nlaser = \"laser.dbla\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.fail_spawn_key = Some(model_key::model_key64("w_at_pi_muzzle_03"));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let beam = host
        .spawned_parts
        .iter()
        .find(|entry| entry.0 == "laser_beam")
        .map(|entry| entry.2)
        .expect("laser beam spawned before dot failure");
    assert!(
        host.freed_parts.contains(&beam),
        "beam was not freed after dot failure"
    );
    runtime.shutdown(&mut host);
    let line = host
        .logs
        .iter()
        .rev()
        .map(|(_, message)| message.as_str())
        .find(|message| message.starts_with("objects: spawned "))
        .expect("shutdown object count line");
    let numbers: Vec<usize> = line
        .split(|ch: char| !ch.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect();
    assert_eq!(numbers.len(), 3, "{line}");
    assert_eq!(
        numbers[0], numbers[1],
        "spawned and freed counts differ after partial laser spawn: {line}"
    );
    assert_eq!(numbers[2], 0, "live objects at shutdown: {line}");
}

#[test]
fn laser_slot_config_catalogue_and_stats_are_wired() {
    let slots: Vec<&str> = bolt_on_mod::catalogue::SLOTS.to_vec();
    assert_eq!(slots.len(), 14);
    assert_eq!(
        slots.iter().position(|slot| *slot == "laser"),
        Some(4),
        "laser slot sits after underbarrel"
    );
    let items: BTreeMap<&str, &bolt_on_mod::catalogue::Item> = bolt_on_mod::catalogue::ITEMS
        .iter()
        .map(|item| (item.id, item))
        .collect();
    let none = items.get("laser.none").expect("laser.none item");
    assert_eq!(none.slot, "laser");
    assert_eq!(none.price, 0);
    let dbla = items.get("laser.dbla").expect("laser.dbla item");
    assert_eq!(dbla.slot, "laser");
    assert_eq!(dbla.price, 300);
    assert!(dbla.effect.iter().any(|(key, value)| *key == "spread" && *value == -5.0));
    assert!(dbla.effect.iter().any(|(key, value)| *key == "move" && *value == -1.0));
    let effect = bolt_on_mod::stats::item_effect("laser.dbla");
    assert_eq!(effect.damage, 0.0);
    assert!((effect.accuracy - 0.6).abs() < 1e-6, "accuracy");
    assert!((effect.handling + 0.1).abs() < 1e-6, "handling");
    assert_eq!(effect.range, 0.0);

    let text = fs::read_to_string(repo_root().join("config.toml")).unwrap();
    let config = parse_config(&text).unwrap();
    let duke = config
        .guns
        .iter()
        .find(|gun| gun.name == "Duke 556")
        .expect("Duke 556 in config.toml");
    assert_eq!(
        duke.slots.iter().position(|slot| slot == "laser"),
        Some(4),
        "assault-rifle config slots include laser after underbarrel"
    );
    let launcher = config
        .guns
        .iter()
        .find(|gun| gun.class == "launcher")
        .expect("a launcher in config.toml");
    assert!(
        !launcher.slots.iter().any(|slot| slot == "laser"),
        "launchers keep their old slot list"
    );

    let (table, warnings) = model_key::load_attachment_model_table(Some(&repo_root()));
    assert!(warnings.is_empty(), "{warnings:?}");
    let row = table.get("laser.dbla").expect("laser.dbla model row");
    let specs = model_key::parse_recipe_row(row).expect("laser.dbla recipe");
    assert_eq!(specs.len(), 3);
    let names: Vec<&str> = specs.iter().map(|spec| spec.model.as_str()).collect();
    assert!(names.contains(&"w_at_pi_flashlight_02"));
    assert!(names.contains(&"w_at_flashlight_mount_02"));
    assert!(names.contains(&"w_at_pi_railplate_01"));

    assert_eq!(bolt_on_mod::editor::SLOT_LABELS[4], "Laser");
    assert_eq!(bolt_on_mod::editor::pretty_item_name("laser.dbla"), "DBLA laser");
    assert_eq!(bolt_on_mod::editor::pretty_item_name("laser.none"), "No laser");
    let target = shape::slot_target_size("laser", [1.0, 0.2, 0.07]);
    assert!((target[0] - 0.16).abs() < 1e-6);
    assert!((target[1] - 0.048).abs() < 1e-6);
    assert!((target[2] - 0.0525).abs() < 1e-6);
    assert!(bolt_on_mod::fit_limits::SLOT_SCALE_LIMITS
        .iter()
        .any(|(slot, low, high)| *slot == "laser" && *low == 0.25 && *high == 2.5));
}

#[test]
fn laser_dbla_spawns_beam_and_dot_and_follows_aim_hit_and_movement() {
    let _guard = lock_settings();
    let temp = TempRoot::new("laser-follow");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nlaser = \"laser.dbla\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);

    let (beam, dot) = laser_object_ids(&host);
    let spawned: Vec<&(String, u64, usize, GunPose)> = host
        .spawned_parts
        .iter()
        .filter(|entry| entry.0 == "laser_beam" || entry.0 == "laser_dot")
        .collect();
    assert_eq!(spawned.len(), 2, "one beam and one dot model");
    let beam_spawn = spawned.iter().find(|entry| entry.0 == "laser_beam").unwrap();
    let dot_spawn = spawned.iter().find(|entry| entry.0 == "laser_dot").unwrap();
    assert_eq!(beam_spawn.1, model_key::model_key64("w_at_sr_suppressor_01"));
    assert_eq!(dot_spawn.1, model_key::model_key64("w_at_pi_muzzle_03"));
    // Gun pose origin [0.5, 0, 0], laser node [0.34, -0.062, 0], 0.04 m
    // forward offset, fallback 25 m: dot centre is 25.88 m along +X.
    assert!((dot_spawn.3.position[0] - 25.88).abs() < 1e-4, "{:?}", dot_spawn.3);
    assert!((dot_spawn.3.position[1] + 0.062).abs() < 1e-4, "{:?}", dot_spawn.3);
    assert!((beam_spawn.3.position[0] - 13.38).abs() < 1e-4, "{:?}", beam_spawn.3);
    assert!(beam_spawn.3.scale[0] > 100.0, "beam is long and thin: {:?}", beam_spawn.3.scale);
    assert!(beam_spawn.3.scale[1] < 1.0 && beam_spawn.3.scale[2] < 1.0);
    assert!(host.log_text().contains("laser: beam 0x"), "{}", host.log_text());

    // A WorldProbe hit point moves the dot there and shortens the beam.
    host.laser_hit = Some([7.88, -0.062, 0.0]);
    host.time_ms += 60;
    runtime.tick(&mut host);
    let dot_pose = last_pose_for(&host, dot).expect("dot updated for hit");
    assert!((dot_pose.position[0] - 7.88).abs() < 1e-4, "{dot_pose:?}");
    let beam_pose = last_pose_for(&host, beam).expect("beam updated for hit");
    assert!((beam_pose.position[0] - 4.38).abs() < 1e-4, "{beam_pose:?}");

    // Moving the gun moves both objects while following the same world hit.
    host.attach_pose = Some(test_gun_pose([1.0, 0.0, 0.0]));
    host.time_ms += 60;
    runtime.tick(&mut host);
    let dot_pose = last_pose_for(&host, dot).expect("dot updated after gun move");
    assert!((dot_pose.position[0] - 7.88).abs() < 1e-4, "{dot_pose:?}");
    let beam_pose = last_pose_for(&host, beam).expect("beam updated after gun move");
    assert!((beam_pose.position[0] - 4.63).abs() < 1e-4, "{beam_pose:?}");

    // Turning the gun aim turns the beam and dot with it; no hit falls back
    // to the fixed 25 m length.
    host.laser_hit = None;
    host.attach_pose = Some(GunPose {
        right: [0.0, 1.0, 0.0],
        forward: [-1.0, 0.0, 0.0],
        up: [0.0, 0.0, 1.0],
        position: [1.0, 0.0, 0.0],
        scale: [1.0, 1.0, 1.0],
    });
    host.time_ms += 60;
    runtime.tick(&mut host);
    let dot_pose = last_pose_for(&host, dot).expect("dot updated after aim turn");
    assert!((dot_pose.position[0] - 1.062).abs() < 1e-4, "{dot_pose:?}");
    assert!((dot_pose.position[1] - 25.38).abs() < 1e-4, "{dot_pose:?}");
    let beam_pose = last_pose_for(&host, beam).expect("beam updated after aim turn");
    assert!((beam_pose.position[1] - 12.88).abs() < 1e-4, "{beam_pose:?}");

    runtime.shutdown(&mut host);
    assert!(host.freed_parts.contains(&beam) && host.freed_parts.contains(&dot));
}

#[test]
fn laser_off_is_empty_and_laser_frees_on_f8_part_removal_gun_change_and_shutdown() {
    let _guard = lock_settings();
    let temp = TempRoot::new("laser-lifecycle");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nlaser = \"laser.dbla\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let (beam, dot) = laser_object_ids(&host);

    // F8 off removes the laser and spawns nothing while off.
    host.set_key(0x77, true);
    runtime.tick(&mut host);
    host.set_key(0x77, false);
    runtime.tick(&mut host);
    assert!(host.freed_parts.contains(&beam), "F8 off did not free beam");
    assert!(host.freed_parts.contains(&dot), "F8 off did not free dot");
    let spawned_before = host.spawned_parts.len();
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert_eq!(
        host.spawned_parts.len(),
        spawned_before,
        "mod off tick spawned a laser object"
    );

    // F8 on brings it back.
    host.set_key(0x77, true);
    runtime.tick(&mut host);
    host.set_key(0x77, false);
    runtime.tick(&mut host);
    let (beam, dot) = laser_object_ids(&host);
    assert_ne!(beam, 0);
    assert!(host
        .spawned_parts
        .iter()
        .rev()
        .take(4)
        .any(|entry| entry.0 == "laser_beam"));

    // Removing the laser part on F3 reload frees the beam and dot.
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nlaser = \"laser.none\"\n",
    )
    .unwrap();
    host.set_key(DEFAULT_KEYS[2], true);
    runtime.tick(&mut host);
    host.set_key(DEFAULT_KEYS[2], false);
    runtime.tick(&mut host);
    assert!(host.freed_parts.contains(&beam), "removed laser kept beam");
    assert!(host.freed_parts.contains(&dot), "removed laser kept dot");
    let spawned_after_remove = host.spawned_parts.len();
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert_eq!(host.spawned_parts.len(), spawned_after_remove);
    assert!(
        !host.spawned_parts[spawned_after_remove..]
            .iter()
            .any(|entry| entry.0.starts_with("laser_")),
        "laser.none spawned a laser"
    );

    // Gun change frees the old beam and dot and makes new ones for the new gun.
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nlaser = \"laser.dbla\"\n",
    )
    .unwrap();
    host.set_key(DEFAULT_KEYS[2], true);
    runtime.tick(&mut host);
    host.set_key(DEFAULT_KEYS[2], false);
    runtime.tick(&mut host);
    let (old_beam, old_dot) = laser_object_ids(&host);
    let spawned_before_change = host.spawned_parts.len();
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(host.freed_parts.contains(&old_beam), "gun change kept beam");
    assert!(host.freed_parts.contains(&old_dot), "gun change kept dot");
    let new_laser: Vec<&(String, u64, usize, GunPose)> = host.spawned_parts
        [spawned_before_change..]
        .iter()
        .filter(|entry| entry.0 == "laser_beam" || entry.0 == "laser_dot")
        .collect();
    assert_eq!(new_laser.len(), 2, "gun change did not respawn beam and dot");
    let (current_beam, current_dot) = laser_object_ids(&host);
    assert_ne!(current_beam, old_beam);
    assert_ne!(current_dot, old_dot);

    runtime.shutdown(&mut host);
    assert!(host.freed_parts.contains(&current_beam), "shutdown kept beam");
    assert!(host.freed_parts.contains(&current_dot), "shutdown kept dot");
}

#[test]
fn f8_off_retries_failed_restore_and_returns_exact_stock() {
    let _guard = lock_settings();
    let temp = TempRoot::new("f8-restore-retry");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut base = WeaponState::stock(7, 30);
    base.game = GameStats::new(5.0, 6.0, 5.8, 6.2, 25.0);
    base.raw_damage_min = 12.0;
    base.accuracy_block = AccuracyBlock {
        accuracy_spread: 2.5,
        recoil_accuracy_max: 1.0,
        recoil_error_time: 0.0,
        recoil_recovery_rate: 1.0,
        bloom_per_shot: 0.175,
    };
    let mut host = FakeHost::normal(base);
    host.emulate_memory = true;
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(runtime.applied.contains(&7));
    assert_ne!(host.equipped.unwrap().game, base.game);
    host.restore_error = Some(0);
    press_key(&mut host, &mut runtime, 0x77);
    assert!(runtime.applied.contains(&7), "failed restore dropped tracking");
    assert_eq!(
        host.log_text().matches("restore failed for weapon 7").count(),
        1,
        "{}",
        host.log_text()
    );
    assert_ne!(host.equipped.unwrap().game, base.game);
    let writes_before = host.writes.len();
    runtime.tick(&mut host);
    assert_eq!(
        host.log_text().matches("restore failed for weapon 7").count(),
        1,
        "retry log spam: {}",
        host.log_text()
    );
    assert_eq!(host.writes.len(), writes_before);
    host.restore_error = None;
    runtime.tick(&mut host);
    assert!(runtime.applied.is_empty());
    assert!(runtime.baselines.is_empty());
    assert_eq!(host.equipped.unwrap().game, base.game);
    assert_eq!(host.equipped.unwrap().accuracy_block, base.accuracy_block);
    assert_eq!(host.equipped.unwrap().raw_damage_min, base.raw_damage_min);
    assert_eq!(host.writes.len(), writes_before, "off retry wrote a weapon");
    assert!(host.log_text().contains("restored weapon 7 to its baseline"));
    press_key(&mut host, &mut runtime, 0x77);
    assert!(runtime.applied.contains(&7));
    assert_ne!(host.equipped.unwrap().game, base.game);
    runtime.shutdown(&mut host);
    assert_eq!(host.equipped.unwrap().game, base.game);
}

#[test]
fn f8_off_on_many_cycles_keeps_objects_hooks_and_logs_flat() {
    let _guard = lock_settings();
    let temp = TempRoot::new("f8-cycles");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\noptic = \"optic.scope4x\"\nlaser = \"laser.dbla\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.emulate_memory = true;
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let expected_active = active_objects(&host).len();
    assert!(expected_active >= 5, "active: {:?}", active_objects(&host));
    assert_eq!(
        host.ensure_hooks_calls.len(),
        1,
        "hooks: {:?}",
        host.ensure_hooks_calls
    );
    let writes_initial = host.writes.len();
    let models_initial = host.models.len();
    let restores_initial = host.restores.len();
    for cycle in 1..=25usize {
        press_key(&mut host, &mut runtime, 0x77);
        assert!(
            active_objects(&host).is_empty(),
            "cycle {cycle} off left objects: {:?}",
            active_objects(&host)
        );
        assert!(runtime.applied.is_empty(), "cycle {cycle} off left applied");
        assert!(runtime.baselines.is_empty(), "cycle {cycle} off left baselines");
        assert!(runtime.swapped.is_none(), "cycle {cycle} off left swapped");
        assert_eq!(
            host.optic_zooms.last().copied(),
            Some(1.0),
            "cycle {cycle} off zoom"
        );
        assert_eq!(
            host.writes.len(),
            writes_initial + cycle - 1,
            "cycle {cycle} off wrote"
        );
        assert_eq!(
            host.restores.len(),
            restores_initial + cycle,
            "cycle {cycle} restores"
        );
        assert_eq!(
            host.log_text().matches("mod disabled by F8").count(),
            cycle
        );
        assert_eq!(
            host.log_text().matches("mod enabled by F8").count(),
            cycle - 1
        );
        press_key(&mut host, &mut runtime, 0x77);
        assert_eq!(
            active_objects(&host).len(),
            expected_active,
            "cycle {cycle} on active: {:?}",
            active_objects(&host)
        );
        assert!(runtime.applied.contains(&7));
        assert!(runtime.swapped.is_some());
        assert_eq!(
            host.optic_zooms.last().copied(),
            Some(4.0),
            "cycle {cycle} on zoom"
        );
        assert_eq!(
            host.writes.len(),
            writes_initial + cycle,
            "cycle {cycle} on writes"
        );
        assert_eq!(
            host.models.len(),
            models_initial + cycle,
            "cycle {cycle} on models"
        );
        assert_eq!(
            host.log_text().matches("mod enabled by F8").count(),
            cycle
        );
        assert_eq!(
            host.ensure_hooks_calls.len(),
            1,
            "cycle {cycle} stacked hooks: {:?}",
            host.ensure_hooks_calls
        );
        assert_eq!(
            host.spawned_parts.len(),
            host.freed_parts.len() + expected_active,
            "cycle {cycle} leaked objects"
        );
    }
    assert!(!host.log_text().contains("restore failed"), "{}", host.log_text());
    let unique_freed: BTreeSet<usize> = host.freed_parts.iter().copied().collect();
    assert_eq!(unique_freed.len(), host.freed_parts.len(), "double free");
    runtime.shutdown(&mut host);
    assert!(active_objects(&host).is_empty());
    assert_eq!(host.spawned_parts.len(), host.freed_parts.len());
}

#[test]
fn f8_off_clears_stale_events_and_held_keys() {
    let _guard = lock_settings();
    let temp = TempRoot::new("f8-stale-events");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    host.set_key(DEFAULT_KEYS[0], true);
    press_key(&mut host, &mut runtime, 0x77);
    assert!(host.sounds.is_empty(), "off played sounds: {:?}", host.sounds);
    press_key(&mut host, &mut runtime, 0x77);
    assert!(
        host.sounds.is_empty(),
        "stale event played on F8 on: {:?}",
        host.sounds
    );
    assert!(
        !host.log_text().contains("editor: open requested"),
        "held F1 opened editor on F8 on: {}",
        host.log_text()
    );
    host.set_key(DEFAULT_KEYS[0], false);
    runtime.tick(&mut host);
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[0]);
    assert!(
        host.log_text().contains("editor: open requested"),
        "F1 did not work after release: {}",
        host.log_text()
    );
    bolt_on_mod::editor_win::close();
    runtime.tick(&mut host);
    runtime.shutdown(&mut host);
}

#[test]
fn f8_on_reads_config_changed_while_off() {
    let _guard = lock_settings();
    let temp = TempRoot::new("f8-refresh-config");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.writes.last().unwrap().slot_text(0), "muzzle.suppressor");
    press_key(&mut host, &mut runtime, 0x77);
    assert!(active_objects(&host).is_empty());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nbarrel = \"barrel.long\"\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, 0x77);
    let last = host.writes.last().unwrap();
    assert_eq!(last.slot_text(0), "");
    assert_eq!(last.slot_text(1), "barrel.long");
    assert!(
        host.spawned_parts
            .iter()
            .rev()
            .take(4)
            .any(|entry| entry.0 == "barrel"),
        "new config part was not spawned"
    );
    runtime.shutdown(&mut host);
}

#[test]
fn editor_remove_optic_and_laser_resets_zoom_and_frees_beam() {
    let _guard = lock_settings();
    let temp = TempRoot::new("editor-remove-optic-laser");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\noptic = \"optic.scope4x\"\nlaser = \"laser.dbla\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.family = Some("rifle".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.optic_zooms.last().copied(), Some(4.0));
    let (beam, dot) = laser_object_ids(&host);
    let session = runtime.build_editor_session(&mut host).unwrap();
    runtime.editor_fallback = Some(session);
    runtime
        .editor_fallback
        .as_mut()
        .unwrap()
        .select_slot_name("laser");
    settings::request_editor_remove_part();
    runtime.tick(&mut host);
    assert!(host.freed_parts.contains(&beam), "laser removal kept beam");
    assert!(host.freed_parts.contains(&dot), "laser removal kept dot");
    let spawned_after_laser = host.spawned_parts.len();
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert_eq!(
        host.spawned_parts.len(),
        spawned_after_laser,
        "laser respawned after editor removal"
    );
    assert_eq!(
        host.optic_zooms.last().copied(),
        Some(4.0),
        "optic zoom changed when only laser was removed"
    );
    runtime
        .editor_fallback
        .as_mut()
        .unwrap()
        .select_slot_name("optic");
    settings::request_editor_remove_part();
    runtime.tick(&mut host);
    assert_eq!(
        host.optic_zooms.last().copied(),
        Some(1.0),
        "optic removal did not reset zoom"
    );
    let saved = fs::read_to_string(temp.path().join("config.toml")).unwrap();
    assert!(!saved.contains("optic.scope4x"), "{saved}");
    assert!(!saved.contains("laser.dbla"), "{saved}");
    assert!(
        active_objects(&host).is_empty(),
        "parts left after removing optic/laser: {:?}",
        active_objects(&host)
    );
    runtime.shutdown(&mut host);
}

#[test]
fn f8_off_retries_failed_laser_free_before_respawning() {
    let _guard = lock_settings();
    let temp = TempRoot::new("f8-laser-free-retry");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nlaser = \"laser.dbla\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let expected = active_objects(&host).len();
    assert!(expected >= 3, "active: {:?}", active_objects(&host));
    host.fail_free = true;
    press_key(&mut host, &mut runtime, 0x77);
    assert_eq!(
        active_objects(&host).len(),
        expected,
        "failed free lost objects"
    );
    let spawned_before_on = host.spawned_parts.len();
    press_key(&mut host, &mut runtime, 0x77);
    assert_eq!(
        host.spawned_parts.len(),
        spawned_before_on,
        "spawned duplicates while old free failed"
    );
    assert_eq!(
        active_objects(&host).len(),
        expected,
        "active changed while old free failed"
    );
    host.fail_free = false;
    host.time_ms += 501;
    runtime.tick(&mut host);
    assert_eq!(
        active_objects(&host).len(),
        expected,
        "did not recover after free succeeded: {:?}",
        active_objects(&host)
    );
    assert_eq!(
        host.spawned_parts.len(),
        host.freed_parts.len() + expected
    );
    runtime.shutdown(&mut host);
    assert!(active_objects(&host).is_empty());
}

#[test]
fn high_stock_raw_damage_applies_without_999_clamp() {
    let _guard = lock_settings();
    let temp = TempRoot::new("raw-damage-high");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut base = WeaponState::stock(7, 30);
    base.game.raw_damage = 1500.0;
    base.raw_damage_min = 750.0;
    let mut host = FakeHost::normal(base);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let write = host.writes.last().expect("high raw weapon was not written");
    assert!(
        (write.game.raw_damage - 1482.0).abs() < 0.001,
        "raw damage: {}",
        write.game.raw_damage
    );
    assert!(
        (write.raw_damage_min - 741.0).abs() < 0.001,
        "min raw damage: {}",
        write.raw_damage_min
    );
    runtime.shutdown(&mut host);
}

#[test]
fn gun_change_to_missing_or_unreadable_weapon_restores_applied_stats() {
    let _guard = lock_settings();
    let temp = TempRoot::new("restore-early");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(runtime.applied.contains(&7));

    // Holstered gun (Ok(None)).
    let before = host.restores.len();
    host.equipped = None;
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(runtime.applied.is_empty(), "holstered gun left stats applied");
    assert_eq!(host.restores.len(), before + 1);
    assert_eq!(host.restores.last(), Some(&7));

    // Re-equip, then NO_WEAPON read error.
    host.equipped = Some(WeaponState::stock(7, 30));
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(runtime.applied.contains(&7));
    let before = host.restores.len();
    host.read_error = Some(NO_WEAPON);
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(runtime.applied.is_empty(), "NO_WEAPON left stats applied");
    assert_eq!(host.restores.len(), before + 1);
    assert_eq!(host.restores.last(), Some(&7));

    // Re-equip, then an unreadable weapon block (Err(code)).
    host.read_error = None;
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(runtime.applied.contains(&7));
    let before = host.restores.len();
    host.read_error = Some(5);
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(runtime.applied.is_empty(), "read error left stats applied");
    assert_eq!(host.restores.len(), before + 1);
    assert_eq!(host.restores.last(), Some(&7));

    // Re-equip, then an unsupported read error.
    host.read_error = None;
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(runtime.applied.contains(&7));
    let before = host.restores.len();
    host.read_error = Some(UNSUPPORTED);
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(runtime.applied.is_empty(), "UNSUPPORTED left stats applied");
    assert_eq!(host.restores.len(), before + 1);
    assert_eq!(host.restores.last(), Some(&7));

    // Re-equip, then weapon flags without the equipped bit.
    host.read_error = None;
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(runtime.applied.contains(&7));
    let before = host.restores.len();
    host.equipped = Some(WeaponState {
        flags: 0,
        ..WeaponState::stock(7, 30)
    });
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(
        runtime.applied.is_empty(),
        "unequipped flags left stats applied"
    );
    assert_eq!(host.restores.len(), before + 1);
    assert_eq!(host.restores.last(), Some(&7));

    // Re-equip, then lose the weapon hook: tracking is dropped.
    host.equipped = Some(WeaponState::stock(7, 30));
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(runtime.applied.contains(&7));
    let before = host.restores.len();
    host.has_weapon = false;
    runtime.needs_apply = true;
    runtime.tick(&mut host);
    assert!(
        runtime.applied.is_empty(),
        "lost weapon hook left stats applied"
    );
    assert_eq!(host.restores.len(), before);

    // Re-enable the hook, re-equip, then lose the loadout.
    host.has_weapon = true;
    host.equipped = Some(WeaponState::stock(7, 30));
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(runtime.applied.contains(&7));
    let before = host.restores.len();
    runtime.loadout = None;
    runtime.needs_apply = true;
    runtime.tick(&mut host);
    assert!(runtime.applied.is_empty(), "missing loadout left stats applied");
    assert_eq!(host.restores.len(), before + 1);
    assert_eq!(host.restores.last(), Some(&7));
}

#[test]
fn quick_cycle_picks_parts_that_fit_host_and_config_families() {
    let mut items = BTreeMap::new();
    let mut cursor = 0;
    let mut seen = Vec::new();
    for _ in 0..6 {
        let step = quick_cycle_step_for_families(&["rifle", "pistol"], &items, cursor).unwrap();
        seen.push(step.slot);
        items.insert(step.slot.to_string(), step.item.to_string());
        cursor = step.next_slot;
    }
    assert_eq!(
        seen,
        vec!["muzzle", "optic", "magazine", "ammo", "charm", "paint"]
    );

    let _guard = lock_settings();
    let temp = TempRoot::new("quick-cycle-family-mix");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"pistol\"\nrounds = 30\n[items]\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.family = Some("rifle".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let f9 = DEFAULT_KEYS[5];
    let expected = [
        ("muzzle", "muzzle.suppressor"),
        ("optic", "optic.reddot"),
        ("magazine", "magazine.extended"),
        ("ammo", "ammo.ap"),
        ("charm", "charm.brass-olive"),
        ("paint", "paint.olive"),
    ];
    for (index, (slot, item)) in expected.iter().enumerate() {
        press_key(&mut host, &mut runtime, f9);
        let saved = fs::read_to_string(temp.path().join("config.toml")).unwrap();
        let parsed = parse_config(&saved)
            .unwrap_or_else(|why| panic!("press {index} saved invalid config: {why}\n{saved}"));
        assert_eq!(
            parsed.items.get(*slot).map(String::as_str),
            Some(*item),
            "{saved}"
        );
        assert_eq!(
            runtime
                .loadout
                .as_ref()
                .unwrap()
                .config
                .items
                .get(*slot)
                .map(String::as_str),
            Some(*item),
            "press {index} reload rejected {slot}"
        );
        assert!(
            !host.log_text().contains("keeping previous loadout"),
            "press {index}: {}",
            host.log_text()
        );
        assert!(host.writes.last().is_some());
    }
    runtime.shutdown(&mut host);
}

#[test]
fn quick_cycle_works_for_a_gun_class_outside_the_slot_family_table() {
    let _guard = lock_settings();
    let temp = TempRoot::new("quick-cycle-launcher");
    make_package(temp.path());
    let base = fs::read_to_string(temp.path().join("config.toml")).unwrap();
    let text = base.replacen(
        "\nfamily = \"rifle\"\n",
        "\nfamily = \"rifle\"\ngun = \"arras-bullhead\"\n",
        1,
    );
    assert!(text.contains("gun = \"arras-bullhead\""), "{text}");
    fs::write(temp.path().join("config.toml"), text).unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Arras Bullhead".to_string());
    host.family = Some("launcher".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let writes_before = host.writes.len();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[5]);
    assert!(
        !host.log_text().contains("no parts fit this gun"),
        "quick cycle skipped a launcher: {}",
        host.log_text()
    );
    assert!(
        host.log_text().contains("quick cycle: "),
        "quick cycle logged no fitted part: {}",
        host.log_text()
    );
    let saved = fs::read_to_string(temp.path().join("config.toml")).unwrap();
    let parsed = parse_config(&saved)
        .unwrap_or_else(|why| panic!("quick cycle saved invalid config: {why}\n{saved}"));
    let muzzle = parsed.items.get("muzzle").map(String::as_str);
    assert!(
        muzzle.is_some_and(|item| item.starts_with("muzzle.") && item != "muzzle.suppressor"),
        "launcher muzzle was not cycled: {muzzle:?}\n{saved}"
    );
    assert!(host.writes.len() > writes_before, "quick cycle did not reapply");
    runtime.shutdown(&mut host);
}

#[test]
fn f3_reload_with_sounds_off_does_not_build_sound_bank() {
    let _guard = lock_settings();
    let temp = TempRoot::new("f3-sounds-off");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    settings::set_sounds(false);
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(!temp.path().join("assets/sounds/generated").exists());
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    assert!(
        !temp.path().join("assets/sounds/generated").exists(),
        "F3 built the sound bank while sounds were off"
    );
    assert!(!host.log_text().contains("reload: sounds"), "{}", host.log_text());
    assert!(!host.log_text().contains("sound preload:"), "{}", host.log_text());
    assert!(host.sounds.is_empty());
    settings::set_sounds(true);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert!(temp.path().join("assets/sounds/generated").exists());
    assert_eq!(host.sounds.len(), 1);
    runtime.shutdown(&mut host);
}

#[test]
fn missing_clip_at_play_time_reprepares_and_falls_back_to_recipe() {
    let _guard = lock_settings();
    for (label, event, expected) in [
        ("shot", EVENT_SHOT, "assets/sounds/generated/suppressed.wav"),
        (
            "reload",
            EVENT_RELOAD,
            "assets/sounds/generated/reload-extended.wav",
        ),
    ] {
        let temp = TempRoot::new(&format!("play-missing-clip-{label}"));
        make_package(temp.path());
        let clip_dir = temp.path().join("assets/attachment_sounds");
        let shot_clip = clip_dir.join("Duke 556_suppressor.wav");
        let reload_clip = clip_dir.join("Duke 556_extended-mag.wav");
        write_valid_wav(&shot_clip);
        write_valid_wav(&reload_clip);
        fs::write(
            temp.path().join("config.toml"),
            "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nmagazine = \"magazine.extended\"\n",
        )
        .unwrap();
        let mut host = FakeHost::normal(WeaponState::stock(7, 30));
        host.sound_cache = Some(WavCache::default());
        let mut runtime = runtime_for(temp.path(), &mut host);
        runtime.tick(&mut host);
        assert!(host.sound_preload_count >= 2);

        host.sound_error = Some(-1);
        host.events.push_back(event);
        runtime.tick(&mut host);
        assert!(
            host.sounds.is_empty(),
            "{label}: missing clip should not play: {:?}",
            host.sounds
        );
        fs::remove_file(&shot_clip).unwrap();
        fs::remove_file(&reload_clip).unwrap();
        host.sound_error = None;
        host.sound_cache = Some(WavCache::default());
        host.events.push_back(0);
        runtime.tick(&mut host);
        host.events.push_back(event);
        runtime.tick(&mut host);
        assert_eq!(
            host.sounds.len(),
            1,
            "{label}: sounds: {:?}",
            host.sounds
        );
        assert!(
            host.sounds[0].0.ends_with(expected),
            "{label}: {}",
            host.sounds[0].0.display()
        );
        runtime.shutdown(&mut host);
    }
}

#[test]
fn invalid_clip_wav_falls_back_to_recipe_at_preload() {
    let _guard = lock_settings();
    let temp = TempRoot::new("invalid-clip");
    make_package(temp.path());
    let clip_dir = temp.path().join("assets/attachment_sounds");
    fs::create_dir_all(&clip_dir).unwrap();
    fs::write(clip_dir.join("Duke 556_suppressor.wav"), b"not a wav file").unwrap();
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.sound_cache = Some(WavCache::default());
    host.events.push_back(EVENT_SHOT);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 1, "sounds: {:?}", host.sounds);
    assert!(
        host.sounds[0]
            .0
            .ends_with("assets/sounds/generated/suppressed.wav"),
        "{}",
        host.sounds[0].0.display()
    );
    assert_eq!(
        host.sound_preload_count, 1,
        "the corrupt clip was preloaded into the host cache before validation"
    );
    assert_eq!(
        host.sound_cache.as_ref().unwrap().len(),
        1,
        "the corrupt clip stayed in the host cache"
    );
    assert!(host.log_text().contains("sound clip invalid"), "{}", host.log_text());
    runtime.shutdown(&mut host);
}

#[test]
fn gun_change_without_model_clears_stale_parts_and_laser() {
    let _guard = lock_settings();
    let temp = TempRoot::new("stale-swap");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nlaser = \"laser.dbla\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let (beam, dot) = laser_object_ids(&host);
    let spawned_before = host.spawned_parts.len();
    assert!(runtime.swapped.as_ref().is_some_and(|(id, _)| *id == 7));
    host.equipped = Some(WeaponState::stock(9, 60));
    host.gun_model = None;
    runtime.needs_apply = true;
    runtime.tick(&mut host);
    assert!(
        runtime.swapped.is_none(),
        "stale swap plan kept after model missing"
    );
    assert!(host.freed_parts.contains(&beam), "old laser beam kept");
    assert!(host.freed_parts.contains(&dot), "old laser dot kept");
    assert_eq!(
        host.spawned_parts.len(),
        spawned_before,
        "old parts respawned: {:?}",
        &host.spawned_parts[spawned_before..]
    );
    assert!(
        active_objects(&host).is_empty(),
        "active: {:?}",
        active_objects(&host)
    );
    runtime.shutdown(&mut host);
}

fn beam_object_id(host: &FakeHost, label: &str) -> usize {
    host.spawned_parts
        .iter()
        .rev()
        .find(|entry| entry.0 == label)
        .map(|entry| entry.2)
        .unwrap_or_else(|| panic!("{label} spawned"))
}

#[test]
fn new_slot_family_rules_and_item_refusals_follow_the_catalogue() {
    let families = ["pistol", "smg", "rifle", "sniper", "lmg", "shotgun"];
    let rules: [(&str, &str, &[&str]); 4] = [
        ("bipod", "bipod.harris", &["smg", "rifle", "sniper", "lmg"]),
        ("bayonet", "bayonet.blade", &["smg", "rifle", "sniper", "shotgun"]),
        (
            "flashlight",
            "flashlight.torch",
            &["pistol", "smg", "rifle", "sniper", "lmg", "shotgun"],
        ),
        (
            "grenade_launcher",
            "grenade_launcher.m203",
            &["smg", "rifle", "shotgun"],
        ),
    ];
    for (slot, item, allowed) in rules {
        for family in families {
            let fits = allowed.contains(&family);
            assert_eq!(
                family_allows(slot, family),
                fits,
                "{slot} family rule for {family}"
            );
            let text = format!(
                "family = \"{family}\"\nrounds = 30\n[items]\n{slot} = \"{item}\"\n"
            );
            assert_eq!(
                parse_and_plan(&text).is_ok(),
                fits,
                "{item} on {family}"
            );
        }
        for (other_slot, _other_item, _) in rules {
            if other_slot == slot {
                continue;
            }
            let text = format!(
                "family = \"rifle\"\nrounds = 30\n[items]\n{other_slot} = \"{item}\"\n"
            );
            assert!(
                parse_and_plan(&text).is_err(),
                "{item} accepted in slot {other_slot}"
            );
        }
    }
}

#[test]
fn new_slot_stats_plan_write_restore_and_f10_readout() {
    let _guard = lock_settings();
    let temp = TempRoot::new("new-slot-stats");
    make_package(temp.path());
    let items = "bipod = \"bipod.harris\"\nbayonet = \"bayonet.blade\"\nflashlight = \"flashlight.torch\"\ngrenade_launcher = \"grenade_launcher.m203\"\n";
    let text = format!("family = \"rifle\"\nrounds = 30\n[items]\n{items}");
    fs::write(temp.path().join("config.toml"), &text).unwrap();
    let base = parse_and_plan("family = \"rifle\"\nrounds = 30\n[items]\n").unwrap();
    let loaded = parse_and_plan(&text).unwrap();
    let index = |name: &str| {
        bolt_on_mod::weapon::STAT_NAMES
            .iter()
            .position(|entry| *entry == name)
            .unwrap()
    };
    let deltas = |name: &str| loaded.plan.stats[index(name)] - base.plan.stats[index(name)];
    assert!((deltas("recoil") + 12.0).abs() < 0.001, "recoil delta");
    assert!((deltas("spread") + 8.0).abs() < 0.001, "spread delta");
    assert!((deltas("ads") - 18.0).abs() < 0.001, "aim delta");
    assert!((deltas("move") + 13.0).abs() < 0.001, "move delta");
    for name in ["damage", "rate", "range", "reload", "noise", "capacity"] {
        assert!(deltas(name).abs() < 0.001, "{name} changed");
    }
    assert_eq!(loaded.plan.price - base.plan.price, 1400);

    let stock = WeaponState::stock(7, 30);
    let expected = build_write_state(&stock, &loaded.plan, &loaded.config.items);
    assert_eq!(expected.slot_text(10), "bipod.harris");
    assert_eq!(expected.slot_text(11), "bayonet.blade");
    assert_eq!(expected.slot_text(12), "flashlight.torch");
    assert_eq!(expected.slot_text(13), "grenade_launcher.m203");

    let mut host = FakeHost::normal(stock);
    host.gun_name = Some("Duke 556".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let written = host.writes.last().expect("stats written for new slots");
    assert_eq!(written.slot_text(10), "bipod.harris");
    assert_eq!(written.slot_text(11), "bayonet.blade");
    assert_eq!(written.slot_text(12), "flashlight.torch");
    assert_eq!(written.slot_text(13), "grenade_launcher.m203");
    for stat in 0..10 {
        assert!(
            (written.stats[stat] - expected.stats[stat]).abs() < 0.001,
            "stat {stat}: wrote {} expected {}",
            written.stats[stat],
            expected.stats[stat]
        );
    }
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[6]);
    let log = host.log_text();
    assert!(
        log.contains("Bipod=Harris bipod | Bayonet=Bayonet blade | Flashlight=Rail flashlight | Launcher=M203 launcher"),
        "{log}"
    );
    runtime.shutdown(&mut host);
    assert!(host.restores.contains(&7), "shutdown did not restore stock stats");
}

#[test]
fn flashlight_torch_spawns_beam_and_dot_and_follows_aim_hit_and_movement() {
    let _guard = lock_settings();
    let temp = TempRoot::new("flashlight-follow");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nflashlight = \"flashlight.torch\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let beam = beam_object_id(&host, "flashlight_beam");
    let dot = beam_object_id(&host, "flashlight_dot");
    let listed: Vec<&(String, u64, usize, GunPose)> = host
        .spawned_parts
        .iter()
        .filter(|entry| entry.0 == "flashlight_beam" || entry.0 == "flashlight_dot")
        .collect();
    assert_eq!(listed.len(), 2, "one flashlight beam and one dot");
    let beam_spawn = listed.iter().find(|entry| entry.0 == "flashlight_beam").unwrap();
    let dot_spawn = listed.iter().find(|entry| entry.0 == "flashlight_dot").unwrap();
    assert_eq!(beam_spawn.1, model_key::model_key64("w_at_sr_suppressor_01"));
    assert_eq!(dot_spawn.1, model_key::model_key64("w_at_pi_muzzle_03"));
    // Gun origin 0.5, flashlight node 0.25, 0.04 m forward, fixed 14 m range.
    assert!((dot_spawn.3.position[0] - 14.79).abs() < 1e-4, "{:?}", dot_spawn.3);
    assert!((dot_spawn.3.position[1] + 0.062).abs() < 1e-4, "{:?}", dot_spawn.3);
    assert!((beam_spawn.3.position[0] - 7.79).abs() < 1e-4, "{:?}", beam_spawn.3);
    assert!(
        beam_spawn.3.scale[1] > 1.0 && beam_spawn.3.scale[0] > 20.0,
        "flashlight beam is wide and long: {:?}",
        beam_spawn.3.scale
    );
    assert!(dot_spawn.3.scale[1] > 5.0, "flashlight dot is wide: {:?}", dot_spawn.3.scale);
    assert!(
        host.log_text().contains("flashlight: beam 0x"),
        "{}",
        host.log_text()
    );

    // A WorldProbe hit moves the dot and shortens the beam.
    host.laser_hit = Some([6.0, -0.062, 0.0]);
    host.time_ms += 60;
    runtime.tick(&mut host);
    let dot_pose = last_pose_for(&host, dot).expect("flashlight dot updated for hit");
    assert!((dot_pose.position[0] - 6.0).abs() < 1e-4, "{dot_pose:?}");
    let beam_pose = last_pose_for(&host, beam).expect("flashlight beam updated for hit");
    assert!((beam_pose.position[0] - 3.395).abs() < 1e-4, "{beam_pose:?}");

    // Moving and turning the gun moves the beam and dot with it.
    host.laser_hit = None;
    host.attach_pose = Some(test_gun_pose([1.0, 0.0, 0.0]));
    host.time_ms += 60;
    runtime.tick(&mut host);
    let dot_pose = last_pose_for(&host, dot).expect("dot moved with gun");
    assert!((dot_pose.position[0] - 15.29).abs() < 1e-4, "{dot_pose:?}");
    let beam_pose = last_pose_for(&host, beam).expect("beam moved with gun");
    assert!((beam_pose.position[0] - 8.29).abs() < 1e-4, "{beam_pose:?}");

    runtime.shutdown(&mut host);
    assert!(host.freed_parts.contains(&beam) && host.freed_parts.contains(&dot));
}

#[test]
fn flashlight_and_laser_coexist_and_free_independently() {
    let _guard = lock_settings();
    let temp = TempRoot::new("flashlight-laser-coexist");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nlaser = \"laser.dbla\"\nflashlight = \"flashlight.torch\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let laser_beam = beam_object_id(&host, "laser_beam");
    let laser_dot = beam_object_id(&host, "laser_dot");
    let flash_beam = beam_object_id(&host, "flashlight_beam");
    let flash_dot = beam_object_id(&host, "flashlight_dot");
    assert_ne!(flash_beam, laser_beam, "both beams spawned");
    let log = host.log_text();
    assert!(log.contains("laser: beam 0x") && log.contains("flashlight: beam 0x"), "{log}");

    // Removing the laser on F3 keeps the flashlight beam and dot alive.
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nflashlight = \"flashlight.torch\"\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    assert!(host.freed_parts.contains(&laser_beam) && host.freed_parts.contains(&laser_dot));
    assert!(
        !host.freed_parts.contains(&flash_beam) && !host.freed_parts.contains(&flash_dot),
        "laser removal freed the flashlight"
    );
    assert_eq!(
        host.spawned_parts
            .iter()
            .filter(|entry| entry.0 == "flashlight_beam")
            .count(),
        1,
        "flashlight was respawned instead of kept"
    );

    // F8 off frees the flashlight; F8 on brings it back.
    host.set_key(0x77, true);
    runtime.tick(&mut host);
    host.set_key(0x77, false);
    runtime.tick(&mut host);
    assert!(host.freed_parts.contains(&flash_beam) && host.freed_parts.contains(&flash_dot));
    host.set_key(0x77, true);
    runtime.tick(&mut host);
    host.set_key(0x77, false);
    runtime.tick(&mut host);
    let flash_beam = beam_object_id(&host, "flashlight_beam");
    let flash_dot = beam_object_id(&host, "flashlight_dot");

    // Removing the flashlight part on F3 frees its beam and dot.
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nflashlight = \"flashlight.none\"\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    assert!(host.freed_parts.contains(&flash_beam) && host.freed_parts.contains(&flash_dot));
    let spawned_before = host.spawned_parts.len();
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert!(
        !host.spawned_parts[spawned_before..]
            .iter()
            .any(|entry| entry.0.starts_with("flashlight_")),
        "flashlight.none spawned a flashlight"
    );
    assert!(
        !host.spawned_parts[spawned_before..]
            .iter()
            .any(|entry| entry.0.starts_with("laser_")),
        "flashlight.none spawned a laser"
    );
    runtime.shutdown(&mut host);
}

#[test]
fn badge_shows_while_active_hides_on_f8_and_follows_badge_extra() {
    let _guard = lock_settings();
    let temp = TempRoot::new("badge-state");
    make_package(temp.path());
    let settings_path = temp.path().join("settings.ini");
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[extras]\nbadge = 1\nphoto_mode = 0\nloadout_card = 0\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.family = Some("rifle".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert!(runtime.mod_enabled && runtime.badge_visible(), "badge starts on");
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert!(runtime.badge_visible(), "badge stays steady without flicker");

    // F8 off hides the badge and keeps badge = 1 in settings.ini; F8 on shows it.
    host.set_key(0x77, true);
    runtime.tick(&mut host);
    host.set_key(0x77, false);
    runtime.tick(&mut host);
    assert!(!runtime.mod_enabled && !runtime.badge_visible());
    let saved = fs::read_to_string(&settings_path).unwrap();
    assert!(saved.contains("badge = 1"), "{saved}");
    host.set_key(0x77, true);
    runtime.tick(&mut host);
    host.set_key(0x77, false);
    runtime.tick(&mut host);
    assert!(runtime.mod_enabled && runtime.badge_visible());

    // badge = 0 turns it off on F3 while the mod stays on; badge = 1 brings it back.
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[extras]\nbadge = 0\nphoto_mode = 0\nloadout_card = 0\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    assert!(runtime.mod_enabled);
    assert!(!runtime.badge_visible(), "badge off setting hides badge");
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[extras]\nbadge = 1\nphoto_mode = 0\nloadout_card = 0\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    assert!(runtime.badge_visible(), "badge on setting shows badge");

    // F3 reload with mod_enabled = 0 also hides the badge; back on shows it.
    fs::write(
        &settings_path,
        "mod_enabled = 0\nonly_listed = 0\n\n[extras]\nbadge = 1\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    assert!(!runtime.mod_enabled);
    assert!(!runtime.badge_visible(), "badge hides when F3 disables the mod");
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[extras]\nbadge = 1\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    assert!(runtime.mod_enabled && runtime.badge_visible());

    // A gun turned off in [guns] turns effects off, so the badge hides too.
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 1\n\n[extras]\nbadge = 1\n\n[guns]\n0x123456789ABCDEF0 = 0\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    assert!(!runtime.gun_allowed);
    assert!(!runtime.badge_visible(), "badge hides when effects are not active");
    runtime.shutdown(&mut host);
}

#[test]
fn quick_cycle_skips_slots_outside_the_held_gun_class() {
    let _guard = lock_settings();
    let temp = TempRoot::new("quick-cycle-class-slots");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\n[gun_slots]\nassault-rifle = [\"muzzle\", \"optic\", \"laser\", \"magazine\", \"ammo\", \"charm\", \"paint\", \"flashlight\"]\n[guns]\n\"Duke 556\" = \"assault-rifle\"\n[gun_ids]\n\"Duke 556\" = \"duke-556\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.family = Some("rifle".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let f9 = DEFAULT_KEYS[5];
    for _ in 0..8 {
        press_key(&mut host, &mut runtime, f9);
    }
    let saved = fs::read_to_string(temp.path().join("config.toml")).unwrap();
    let parsed = parse_config(&saved).unwrap();
    let fitted: BTreeSet<&str> = parsed.items.keys().map(String::as_str).collect();
    let expected: BTreeSet<&str> = [
        "muzzle",
        "optic",
        "laser",
        "magazine",
        "ammo",
        "charm",
        "paint",
        "flashlight",
    ]
    .into_iter()
    .collect();
    assert_eq!(fitted, expected, "{saved}");
    runtime.shutdown(&mut host);
}

#[test]
fn gun_switch_stops_old_clip_and_uses_new_gun_shot_and_reload() {
    let _guard = lock_settings();
    let temp = TempRoot::new("sound-gun-switch");
    make_package(temp.path());
    for name in [
        "Duke 556_suppressor.wav",
        "Duke 556_extended-mag.wav",
        "Kozlov KZ-59_suppressor.wav",
        "Kozlov KZ-59_extended-mag.wav",
        "Girardi ES9_suppressor.wav",
        "Girardi ES9_extended-mag.wav",
    ] {
        write_valid_wav(&temp.path().join("assets/attachment_sounds").join(name));
    }
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nmagazine = \"magazine.extended\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(0x1234_5678, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.gun_key = Some(model_key::model_key64("w_ar_duke_01"));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);

    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 1, "sounds: {:?}", host.sounds);
    assert!(host.sounds[0]
        .0
        .ends_with("Duke 556_suppressor.wav"));
    host.events.push_back(0);
    runtime.tick(&mut host);

    // Same family switch: Duke 556 -> Kozlov KZ-59.
    let stops_before = host.sound_stops;
    host.equipped = Some(WeaponState::stock(0x8765_4321, 30));
    host.gun_name = Some("Kozlov KZ-59".to_string());
    host.gun_key = Some(model_key::model_key64("w_ar_kozlov_01"));
    host.events.push_back(EVENT_WEAPON_CHANGED | EVENT_SHOT);
    runtime.tick(&mut host);
    assert!(
        host.sound_stops > stops_before,
        "gun switch left the previous gun's clip playing"
    );
    assert_eq!(host.sounds.len(), 2, "sounds: {:?}", host.sounds);
    assert!(
        host.sounds[1].0.ends_with("Kozlov KZ-59_suppressor.wav"),
        "{}",
        host.sounds[1].0.display()
    );
    host.events.push_back(0);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_RELOAD);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 3, "sounds: {:?}", host.sounds);
    assert!(
        host.sounds[2].0.ends_with("Kozlov KZ-59_extended-mag.wav"),
        "{}",
        host.sounds[2].0.display()
    );

    // Different family switch: Kozlov KZ-59 -> Girardi ES9.
    host.events.push_back(0);
    runtime.tick(&mut host);
    host.equipped = Some(WeaponState::stock(0xABCD_EF01, 12));
    host.gun_name = Some("Girardi ES9".to_string());
    host.gun_key = Some(model_key::model_key64("w_pi_girardi_01"));
    host.family = Some("pistol".to_string());
    host.events.push_back(EVENT_WEAPON_CHANGED | EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 4, "sounds: {:?}", host.sounds);
    assert!(
        host.sounds[3].0.ends_with("Girardi ES9_suppressor.wav"),
        "{}",
        host.sounds[3].0.display()
    );
    host.events.push_back(0);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_RELOAD);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 5, "sounds: {:?}", host.sounds);
    assert!(
        host.sounds[4].0.ends_with("Girardi ES9_extended-mag.wav"),
        "{}",
        host.sounds[4].0.display()
    );
    assert!(host.sounds[1..]
        .iter()
        .all(|(path, _, _)| !path.to_string_lossy().contains("Duke 556")));
}

#[test]
fn f8_off_stops_active_sound_and_f8_on_plays_again() {
    let _guard = lock_settings();
    let temp = TempRoot::new("f8-stop-sound");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 1, "sounds: {:?}", host.sounds);
    assert_eq!(host.sound_stops, 0);

    let stops_before = host.sound_stops;
    press_key(&mut host, &mut runtime, 0x77); // F8 off
    assert!(
        host.sound_stops > stops_before,
        "F8 off did not stop the active sound"
    );
    let stops_off = host.sound_stops;
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 1, "F8 off played new sounds: {:?}", host.sounds);
    assert_eq!(host.sound_stops, stops_off, "F8 off kept restarting audio");
    host.events.clear();

    press_key(&mut host, &mut runtime, 0x77); // F8 on
    assert_eq!(host.sounds.len(), 1, "F8 on replayed an old clip");
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 2, "F8 on did not play again: {:?}", host.sounds);
}

#[test]
fn sound_switches_and_gun_off_stop_active_sound() {
    let _guard = lock_settings();
    let temp = TempRoot::new("settings-stop-sound");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);

    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    let stops = host.sound_stops;
    settings::set_sounds(false);
    runtime.tick(&mut host);
    assert!(host.sound_stops > stops, "sounds off left the shot clip playing");

    settings::set_sounds(true);
    host.events.push_back(0);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    let stops = host.sound_stops;
    settings::set_attachments(false);
    runtime.tick(&mut host);
    assert!(
        host.sound_stops > stops,
        "attachments off left the shot clip playing"
    );
    settings::set_attachments(true);
    runtime.tick(&mut host);

    // Gun turned off in settings.ini: switching to it must stop the old clip
    // and play no Bolt-On sound.
    let settings_path = temp.path().join("settings.ini");
    fs::write(
        &settings_path,
        "mod_enabled = 1\nonly_listed = 0\n\n[guns]\nDuke 556 = 0\n",
    )
    .unwrap();
    host.events.push_back(0);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    let sounds_before = host.sounds.len();
    let stops = host.sound_stops;
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    assert!(
        host.sound_stops > stops,
        "disallowed gun restore left the shot clip playing"
    );
    assert_eq!(host.sounds.len(), sounds_before, "disallowed gun played a sound");
}

#[test]
fn reload_without_magazine_clip_stops_the_shot_clip_and_stays_silent() {
    let _guard = lock_settings();
    let temp = TempRoot::new("reload-overlap");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 1);
    assert_eq!(host.sound_stops, 0);
    host.events.push_back(0);
    runtime.tick(&mut host);

    host.events.push_back(EVENT_RELOAD);
    runtime.tick(&mut host);
    assert_eq!(
        host.sounds.len(),
        1,
        "unchanged reload played a mod clip: {:?}",
        host.sounds
    );
    assert!(
        host.sound_stops > 0,
        "reload did not stop the still-playing shot clip"
    );
}

#[test]
fn empty_and_partial_state_changes_play_no_reload_sound() {
    let _guard = lock_settings();
    for items in ["", "muzzle = \"muzzle.suppressor\"\n"] {
        let temp = TempRoot::new("reload-empty-partial");
        make_package(temp.path());
        fs::write(
            temp.path().join("config.toml"),
            format!("family = \"rifle\"\nrounds = 30\n[items]\n{items}"),
        )
        .unwrap();
        let mut host = FakeHost::normal(WeaponState::stock(7, 30));
        let mut runtime = runtime_for(temp.path(), &mut host);
        runtime.tick(&mut host);
        host.events.push_back(EVENT_RELOAD);
        runtime.tick(&mut host);
        assert!(
            host.sounds.is_empty(),
            "items {items:?} played reload sound: {:?}",
            host.sounds
        );
    }
}

#[test]
fn reload_rising_edge_plays_once_and_held_bit_does_not_repeat() {
    let _guard = lock_settings();
    let temp = TempRoot::new("reload-latch");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmagazine = \"magazine.extended\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_RELOAD);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 1, "sounds: {:?}", host.sounds);
    assert_eq!(host.sounds[0].1, SoundChannel::Reload);
    for _ in 0..4 {
        host.events.push_back(EVENT_RELOAD);
        runtime.tick(&mut host);
    }
    assert_eq!(host.sounds.len(), 1, "held reload burst: {:?}", host.sounds);
    host.events.push_back(0);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_RELOAD);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 2, "second reload did not play: {:?}", host.sounds);
    assert_eq!(host.sounds[1].0, host.sounds[0].0);
}

#[test]
fn gun_off_without_weapon_hook_still_blocks_config_gun_sound() {
    let _guard = lock_settings();
    let temp = TempRoot::new("gun-off-no-hook");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 1\nonly_listed = 0\n\n[guns]\nDuke 556 = 0\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.has_weapon = false;
    host.gun_name = Some("Duke 556".to_string());
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert!(
        host.sounds.is_empty(),
        "disallowed gun played sound without a weapon hook: {:?}",
        host.sounds
    );
    assert!(
        host.log_text().contains("is not allowed"),
        "{}",
        host.log_text()
    );
}

#[test]
fn clipped_wav_data_with_partial_frame_is_rejected() {
    let _guard = lock_settings();
    let temp = TempRoot::new("partial-frame-wav");
    let mut data = Vec::new();
    data.extend_from_slice(b"RIFF");
    data.extend_from_slice(&(36u32 + 1).to_le_bytes());
    data.extend_from_slice(b"WAVEfmt ");
    data.extend_from_slice(&16u32.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&22050u32.to_le_bytes());
    data.extend_from_slice(&44100u32.to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&16u16.to_le_bytes());
    data.extend_from_slice(b"data");
    data.extend_from_slice(&1u32.to_le_bytes());
    data.push(0x7f);
    let path = temp.path().join("partial-frame.wav");
    fs::write(&path, data).unwrap();
    assert!(
        validate_wav(&path).is_err(),
        "a WAV with a partial sample frame was accepted"
    );
    let bank = SoundBank::load(temp.path(), None);
    assert!(
        bank.shot_file_count() == 0 && !bank.warnings.is_empty(),
        "a partial-frame base WAV built recipes: {:?}",
        bank.warnings
    );
}

#[test]
fn stowed_weapon_clears_prepared_sound_and_sound_returns_with_the_gun() {
    let _guard = lock_settings();
    for (index, gun_line) in ["", "gun = \"duke-556\"\n"].iter().enumerate() {
        let temp = TempRoot::new(&format!("stow-sound-{index}"));
        make_package(temp.path());
        let clips = temp.path().join("assets/attachment_sounds");
        write_valid_wav(&clips.join("Duke 556_suppressor.wav"));
        write_valid_wav(&clips.join("Duke 556_extended-mag.wav"));
        fs::write(
            temp.path().join("config.toml"),
            format!(
                "family = \"rifle\"\n{gun_line}rounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nmagazine = \"magazine.extended\"\n"
            ),
        )
        .unwrap();
        let mut host = FakeHost::normal(WeaponState::stock(7, 30));
        host.gun_name = Some("Duke 556".to_string());
        host.gun_key = Some(model_key::model_key64("w_ar_duke_01"));
        let mut runtime = runtime_for(temp.path(), &mut host);
        runtime.tick(&mut host);
        host.events.push_back(EVENT_SHOT);
        runtime.tick(&mut host);
        assert_eq!(host.sounds.len(), 1, "sounds: {:?}", host.sounds);
        assert!(host.sounds[0].0.ends_with("Duke 556_suppressor.wav"));
        host.events.push_back(0);
        runtime.tick(&mut host);

        let stops_before = host.sound_stops;
        host.equipped = None;
        host.events.push_back(EVENT_WEAPON_CHANGED);
        runtime.tick(&mut host);
        assert!(
            host.sound_stops > stops_before,
            "stowing left the old gun clip playing"
        );
        let stops_after_stow = host.sound_stops;
        let sounds_after_stow = host.sounds.len();
        for event in [EVENT_SHOT, EVENT_RELOAD] {
            host.events.push_back(event);
            runtime.tick(&mut host);
            assert_eq!(
                host.sounds.len(),
                sounds_after_stow,
                "stowed weapon played a stale clip on event {event}: {:?}",
                host.sounds
            );
        }
        for _ in 0..3 {
            host.events.push_back(0);
            runtime.tick(&mut host);
        }
        assert_eq!(
            host.sound_stops, stops_after_stow,
            "stowed weapon kept stopping audio every tick"
        );

        // The gun returns without a new weapon-changed event; the old clip
        // must work again even when the config has a fixed gun override.
        host.equipped = Some(WeaponState::stock(7, 30));
        host.events.push_back(0);
        runtime.tick(&mut host);
        host.events.push_back(EVENT_SHOT);
        runtime.tick(&mut host);
        assert_eq!(
            host.sounds.len(),
            sounds_after_stow + 1,
            "returning gun did not play again: {:?}",
            host.sounds
        );
        assert!(
            host.sounds
                .last()
                .unwrap()
                .0
                .ends_with("Duke 556_suppressor.wav"),
            "{}",
            host.sounds.last().unwrap().0.display()
        );
    }
}

#[test]
fn weapon_lost_without_a_weapon_event_blocks_sound_and_recovers() {
    let _guard = lock_settings();
    let temp = TempRoot::new("lost-no-event-sound");
    make_package(temp.path());
    write_valid_wav(
        &temp
            .path()
            .join("assets/attachment_sounds/Duke 556_suppressor.wav"),
    );
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.gun_key = Some(model_key::model_key64("w_ar_duke_01"));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 1, "sounds: {:?}", host.sounds);
    host.events.push_back(0);
    runtime.tick(&mut host);

    let stops_before = host.sound_stops;
    host.equipped = None;
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(
        host.sounds.len(),
        1,
        "lost gun played a stale shot clip: {:?}",
        host.sounds
    );
    assert!(
        host.sound_stops > stops_before,
        "lost gun did not stop the still-playing shot"
    );

    host.equipped = Some(WeaponState::stock(7, 30));
    host.events.push_back(0);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(
        host.sounds.len(),
        2,
        "gun return did not restore sound: {:?}",
        host.sounds
    );
}

#[test]
fn same_gun_weapon_event_does_not_stop_a_fresh_shot() {
    let _guard = lock_settings();
    let temp = TempRoot::new("same-gun-sound");
    make_package(temp.path());
    write_valid_wav(
        &temp
            .path()
            .join("assets/attachment_sounds/Duke 556_suppressor.wav"),
    );
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.gun_key = Some(model_key::model_key64("w_ar_duke_01"));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 1, "sounds: {:?}", host.sounds);
    assert_eq!(host.sound_stops, 0);

    // A duplicate weapon-changed event arrives one frame after the shot.
    host.events.clear();
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert_eq!(
        host.sound_stops, 0,
        "same-gun weapon event cut the current shot clip"
    );
    host.events.push_back(0);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 2, "sounds: {:?}", host.sounds);
    assert_eq!(host.sounds[1].0, host.sounds[0].0);
}

#[test]
fn shot_and_reload_in_one_tick_play_only_the_reload() {
    let _guard = lock_settings();
    let temp = TempRoot::new("shot-reload-same-tick");
    make_package(temp.path());
    let clips = temp.path().join("assets/attachment_sounds");
    write_valid_wav(&clips.join("Duke 556_suppressor.wav"));
    write_valid_wav(&clips.join("Duke 556_extended-mag.wav"));
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nmagazine = \"magazine.extended\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT | EVENT_RELOAD);
    runtime.tick(&mut host);
    assert_eq!(
        host.sounds.len(),
        1,
        "same-tick shot and reload played {:?}",
        host.sounds
    );
    assert_eq!(host.sounds[0].1, SoundChannel::Reload);
    assert!(host.sounds[0].0.ends_with("Duke 556_extended-mag.wav"));
    assert_eq!(
        host.sound_stops, 0,
        "same-tick reload stopped a clip Bolt-On never started"
    );
}

#[test]
fn transition_stops_only_call_the_host_when_a_mod_clip_is_active() {
    let _guard = lock_settings();
    let temp = TempRoot::new("stop-only-active");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.sound_stops, 0);

    settings::set_sounds(false);
    runtime.tick(&mut host);
    settings::set_sounds(true);
    runtime.tick(&mut host);
    settings::set_attachments(false);
    runtime.tick(&mut host);
    settings::set_attachments(true);
    runtime.tick(&mut host);
    press_key(&mut host, &mut runtime, 0x77); // F8 off
    press_key(&mut host, &mut runtime, 0x77); // F8 on
    let stops_before_shutdown = host.sound_stops;
    runtime.shutdown(&mut host);
    assert_eq!(
        host.sound_stops, stops_before_shutdown,
        "shutdown stopped audio with no Bolt-On clip active"
    );
    assert_eq!(
        host.sound_stops, 0,
        "turning features off before any shot called sound_stop"
    );
}

#[test]
fn f8_rapid_toggle_and_f3_reload_keep_sound_state() {
    let _guard = lock_settings();
    let temp = TempRoot::new("f8-f3-sound");
    make_package(temp.path());
    let clips = temp.path().join("assets/attachment_sounds");
    write_valid_wav(&clips.join("Duke 556_suppressor.wav"));
    write_valid_wav(&clips.join("Duke 556_extended-mag.wav"));
    write_valid_wav(&clips.join("Kozlov KZ-59_suppressor.wav"));
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nmagazine = \"magazine.extended\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.gun_key = Some(model_key::model_key64("w_ar_duke_01"));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 1, "sounds: {:?}", host.sounds);
    host.events.push_back(0);
    runtime.tick(&mut host);

    press_key(&mut host, &mut runtime, 0x77); // off: stop active clip
    press_key(&mut host, &mut runtime, 0x77); // on: do not replay
    assert_eq!(
        host.sounds.len(),
        1,
        "F8 on replayed old clip: {:?}",
        host.sounds
    );
    let stops_after_first_off = host.sound_stops;
    press_key(&mut host, &mut runtime, 0x77); // off again with nothing playing
    assert_eq!(
        host.sound_stops, stops_after_first_off,
        "second F8 off called sound_stop with no active clip"
    );
    press_key(&mut host, &mut runtime, 0x77); // on again
    host.events.clear();
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(
        host.sounds.len(),
        2,
        "F8 on did not play again: {:?}",
        host.sounds
    );
    host.events.push_back(0);
    runtime.tick(&mut host);

    // F3 reload with unchanged config while the shot clip is still playing:
    // the clip is not cut and no second clip starts.
    let stops_before_f3 = host.sound_stops;
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    assert_eq!(host.sounds.len(), 2, "F3 replayed sound: {:?}", host.sounds);
    assert_eq!(
        host.sound_stops, stops_before_f3,
        "F3 reload cut the same-loadout shot clip"
    );

    // F3 reload that changes the loadout gun stops the old gun's clip and
    // the next shot uses the new gun clip.
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"kozlov-kz-59\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let stops_before_change = host.sound_stops;
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    assert!(
        host.sound_stops > stops_before_change,
        "F3 loadout gun change left the old gun clip playing"
    );
    assert_eq!(host.sounds.len(), 2, "F3 replayed sound: {:?}", host.sounds);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 3, "sounds: {:?}", host.sounds);
    assert!(
        host.sounds[2].0.ends_with("Kozlov KZ-59_suppressor.wav"),
        "{}",
        host.sounds[2].0.display()
    );
}

#[test]
fn pause_map_cutscene_gaps_do_not_loop_or_drop_sound() {
    let _guard = lock_settings();
    let temp = TempRoot::new("pause-sound");
    make_package(temp.path());
    let clips = temp.path().join("assets/attachment_sounds");
    write_valid_wav(&clips.join("Duke 556_suppressor.wav"));
    write_valid_wav(&clips.join("Duke 556_extended-mag.wav"));
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nmagazine = \"magazine.extended\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.gun_key = Some(model_key::model_key64("w_ar_duke_01"));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 1, "sounds: {:?}", host.sounds);
    host.events.push_back(0);
    runtime.tick(&mut host);

    // No game events while paused, on the map or in a cutscene: no repeated
    // playback, no stuck loop and no stop calls.
    for _ in 0..120 {
        runtime.tick(&mut host);
    }
    assert_eq!(
        host.sounds.len(),
        1,
        "pause gap replayed sound: {:?}",
        host.sounds
    );
    assert_eq!(host.sound_play_count, 1);
    assert_eq!(host.sound_stops, 0, "pause gap stopped audio");

    // A held event across the pause plays once, not once per tick.
    for _ in 0..6 {
        host.events.push_back(EVENT_RELOAD);
        runtime.tick(&mut host);
    }
    let reload_count = host
        .sounds
        .iter()
        .filter(|(_, channel, _)| *channel == SoundChannel::Reload)
        .count();
    assert_eq!(
        reload_count, 1,
        "held event across pause looped: {:?}",
        host.sounds
    );
    host.events.push_back(0);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(
        host.sounds.len(),
        3,
        "shot after pause did not play: {:?}",
        host.sounds
    );
}

#[test]
fn very_short_and_empty_clips_stay_audible_or_fall_back_once() {
    let _guard = lock_settings();
    // A single-sample-frame WAV is valid and must be used, not rejected.
    let short = TempRoot::new("one-frame-clip");
    make_package(short.path());
    let clips = short.path().join("assets/attachment_sounds");
    fs::create_dir_all(&clips).unwrap();
    let mut data = Vec::new();
    data.extend_from_slice(b"RIFF");
    data.extend_from_slice(&(36u32 + 2).to_le_bytes());
    data.extend_from_slice(b"WAVEfmt ");
    data.extend_from_slice(&16u32.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&44100u32.to_le_bytes());
    data.extend_from_slice(&88200u32.to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&16u16.to_le_bytes());
    data.extend_from_slice(b"data");
    data.extend_from_slice(&2u32.to_le_bytes());
    data.extend_from_slice(&1000i16.to_le_bytes());
    fs::write(clips.join("Duke 556_suppressor.wav"), data).unwrap();
    fs::write(
        short.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut short_host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut short_runtime = runtime_for(short.path(), &mut short_host);
    short_runtime.tick(&mut short_host);
    short_host.events.push_back(EVENT_SHOT);
    short_runtime.tick(&mut short_host);
    assert_eq!(
        short_host.sounds.len(),
        1,
        "sounds: {:?}",
        short_host.sounds
    );
    assert_eq!(short_host.sound_play_count, 1);
    assert!(
        short_host.sounds[0].0.ends_with("Duke 556_suppressor.wav"),
        "{}",
        short_host.sounds[0].0.display()
    );
    assert!(
        !short_host.log_text().contains("sound clip invalid"),
        "{}",
        short_host.log_text()
    );

    // An empty clip file is invalid and falls back to the recipe once.
    let empty = TempRoot::new("empty-clip-fallback");
    make_package(empty.path());
    let empty_clips = empty.path().join("assets/attachment_sounds");
    fs::create_dir_all(&empty_clips).unwrap();
    fs::write(empty_clips.join("Duke 556_suppressor.wav"), b"").unwrap();
    fs::write(
        empty.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut empty_host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut empty_runtime = runtime_for(empty.path(), &mut empty_host);
    empty_runtime.tick(&mut empty_host);
    empty_host.events.push_back(EVENT_SHOT);
    empty_runtime.tick(&mut empty_host);
    assert_eq!(
        empty_host.sounds.len(),
        1,
        "sounds: {:?}",
        empty_host.sounds
    );
    assert_eq!(empty_host.sound_play_count, 1);
    assert!(
        empty_host.sounds[0]
            .0
            .ends_with("assets/sounds/generated/suppressed.wav"),
        "{}",
        empty_host.sounds[0].0.display()
    );
    assert!(
        empty_host.log_text().contains("sound clip invalid"),
        "{}",
        empty_host.log_text()
    );
}

#[test]
fn steady_ticks_do_not_call_audio_stop_or_reread_the_weapon() {
    let _guard = lock_settings();
    let temp = TempRoot::new("steady-sound-loop");
    make_package(temp.path());
    write_valid_wav(
        &temp
            .path()
            .join("assets/attachment_sounds/Duke 556_suppressor.wav"),
    );
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.gun_key = Some(model_key::model_key64("w_ar_duke_01"));
    host.silent_sounds = true;
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sound_play_count, 1);
    host.silent_sounds = false;
    host.events.clear();
    let stops = host.sound_stops;
    let reads = host.weapon_reads;
    let plays = host.sound_play_count;
    let polls = host.poll_events_calls;
    for _ in 0..50 {
        runtime.tick(&mut host);
    }
    assert_eq!(host.sound_stops, stops, "steady ticks called sound_stop");
    assert_eq!(host.sound_play_count, plays, "steady ticks replayed sound");
    assert_eq!(host.weapon_reads, reads, "steady ticks reread the weapon");
    assert_eq!(host.poll_events_calls, polls + 50);
    runtime.shutdown(&mut host);
    assert_eq!(
        host.sound_stops,
        stops + 1,
        "shutdown did not stop the one active clip"
    );
}

#[test]
fn all_59_guns_play_only_their_own_single_shot_and_reload_clips() {
    let _guard = lock_settings();
    let root = repo_root();
    let config = parse_config(&fs::read_to_string(root.join("config.toml")).unwrap()).unwrap();
    assert_eq!(config.guns.len(), 59);
    let mut host = FakeHost::normal(WeaponState::stock(1, 30));
    host.gun_name = None;
    host.gun_key = None;
    host.family = None;
    let mut runtime = runtime_for(&root, &mut host);
    runtime.tick(&mut host);
    let mut shot_guns = 0usize;
    let mut reload_guns = 0usize;
    let mut silent_guns = 0usize;
    for (index, gun) in config.guns.iter().enumerate() {
        host.equipped = Some(WeaponState::stock(0x1000 + index as u32, 30));
        host.gun_name = Some(gun.name.clone());
        host.gun_key = None;
        host.family = None;
        host.events.push_back(EVENT_WEAPON_CHANGED);
        runtime.tick(&mut host);
        host.events.push_back(0);
        runtime.tick(&mut host);
        let stem = gun_clip_file_stem(&gun.name);

        let before = host.sounds.len();
        host.events.push_back(EVENT_SHOT);
        runtime.tick(&mut host);
        host.events.push_back(0);
        runtime.tick(&mut host);
        let expects_shot = gun.slots.iter().any(|slot| slot == "muzzle");
        if expects_shot {
            assert_eq!(
                host.sounds.len(),
                before + 1,
                "{} shot did not play once: {:?}",
                gun.name,
                host.sounds
            );
            let (path, channel, volume) = &host.sounds[before];
            assert_eq!(*channel, SoundChannel::Shot, "{}", gun.name);
            assert_eq!(*volume, 1.0, "{}", gun.name);
            let expected = format!("attachment_sounds/{stem}_suppressor.wav");
            assert!(
                path.ends_with(&expected),
                "{} played {} instead of {expected}",
                gun.name,
                path.display()
            );
            shot_guns += 1;
        } else {
            assert_eq!(
                host.sounds.len(),
                before,
                "{} with no sound slot played {:?}",
                gun.name,
                host.sounds
            );
        }

        let after_shot = host.sounds.len();
        host.events.push_back(EVENT_RELOAD);
        runtime.tick(&mut host);
        host.events.push_back(0);
        runtime.tick(&mut host);
        let expects_reload = gun.slots.iter().any(|slot| slot == "magazine");
        if expects_reload {
            assert_eq!(
                host.sounds.len(),
                after_shot + 1,
                "{} reload did not play once: {:?}",
                gun.name,
                host.sounds
            );
            let (path, channel, volume) = &host.sounds[after_shot];
            assert_eq!(*channel, SoundChannel::Reload, "{}", gun.name);
            assert_eq!(*volume, 1.0, "{}", gun.name);
            let expected = format!("attachment_sounds/{stem}_extended-mag.wav");
            assert!(
                path.ends_with(&expected),
                "{} reloaded with {} instead of {expected}",
                gun.name,
                path.display()
            );
            reload_guns += 1;
        } else {
            assert_eq!(
                host.sounds.len(),
                after_shot,
                "{} without a magazine played reload {:?}",
                gun.name,
                host.sounds
            );
        }
        if !expects_shot && !expects_reload {
            silent_guns += 1;
        }
    }
    assert_eq!(shot_guns, 58);
    assert_eq!(reload_guns, 49);
    assert_eq!(silent_guns, 1);
    assert!(host.sounds.iter().all(|(path, _, volume)| {
        *volume == 1.0
            && !path.to_string_lossy().contains("SideArmSounds")
            && !path.to_string_lossy().contains("PistolReloads")
    }));
}

#[test]
fn old_sidearm_and_pistol_reload_folders_play_only_the_held_guns_single_clip_in_every_family() {
    let _guard = lock_settings();
    let temp = TempRoot::new("legacy-folders-every-family");
    make_package(temp.path());
    for folder in ["SideArmSounds", "PistolReloads"] {
        let dir = temp.path().join(folder);
        for name in [
            "sidearm.1.wav",
            "sidearm.2.wav",
            "reload.1.wav",
            "Duke 556.wav",
            "Duke 556_reload.wav",
        ] {
            write_valid_wav(&dir.join(name));
        }
    }
    let families = [
        ("pistol", "Girardi ES9"),
        ("smg", "Wortham W-10"),
        ("rifle", "Duke 556"),
        ("sniper", "Fortune & Son Laird 350"),
        ("lmg", "Goodwin LMG 6"),
        ("shotgun", "Girardi AZ1200"),
    ];
    for (family, gun) in families {
        let stem = gun.replace('*', "-star");
        write_valid_wav(
            &temp
                .path()
                .join(format!("assets/attachment_sounds/{stem}_suppressor.wav")),
        );
        // Every family, including shotgun, fits `magazine.extended` in the
        // legacy family fit table and plays its own single reload clip.
        let has_magazine = true;
        write_valid_wav(
            &temp
                .path()
                .join(format!("assets/attachment_sounds/{stem}_extended-mag.wav")),
        );
        let magazine_line = "magazine = \"magazine.extended\"\n";
        fs::write(
            temp.path().join("config.toml"),
            format!(
                "family = \"{family}\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n{magazine_line}"
            ),
        )
        .unwrap();
        let mut host = FakeHost::normal(WeaponState::stock(7, 30));
        host.gun_name = Some(gun.to_string());
        host.gun_key = None;
        host.family = Some(family.to_string());
        let mut runtime = runtime_for(temp.path(), &mut host);
        runtime.tick(&mut host);
        host.events.push_back(EVENT_SHOT);
        runtime.tick(&mut host);
        host.events.push_back(0);
        runtime.tick(&mut host);
        host.events.push_back(EVENT_RELOAD);
        runtime.tick(&mut host);
        host.events.push_back(0);
        runtime.tick(&mut host);
        host.events.push_back(EVENT_SHOT);
        runtime.tick(&mut host);

        let expected_shot = format!("attachment_sounds/{stem}_suppressor.wav");
        let expected_reload = format!("attachment_sounds/{stem}_extended-mag.wav");
        let expected_count = if has_magazine { 3 } else { 2 };
        assert_eq!(
            host.sounds.len(),
            expected_count,
            "{gun} ({family}) played {:?}; log:\n{}",
            host.sounds,
            host.log_text()
        );
        assert_eq!(host.sounds[0].1, SoundChannel::Shot, "{gun}");
        assert!(
            host.sounds[0].0.ends_with(&expected_shot),
            "{gun} shot: {}",
            host.sounds[0].0.display()
        );
        if has_magazine {
            assert_eq!(host.sounds[1].1, SoundChannel::Reload, "{gun}");
            assert!(
                host.sounds[1].0.ends_with(&expected_reload),
                "{gun} reload: {}",
                host.sounds[1].0.display()
            );
            assert_eq!(host.sounds[2].1, SoundChannel::Shot, "{gun}");
            assert!(
                host.sounds[2].0.ends_with(&expected_shot),
                "{gun} second shot: {}",
                host.sounds[2].0.display()
            );
        } else {
            assert_eq!(host.sounds[1].1, SoundChannel::Shot, "{gun}");
            assert!(
                host.sounds[1].0.ends_with(&expected_shot),
                "{gun} second shot: {}",
                host.sounds[1].0.display()
            );
        }
        assert_eq!(
            host.sounds
                .iter()
                .filter(|(_, channel, _)| *channel == SoundChannel::Shot)
                .count(),
            2,
            "{gun} did not play one clip per shot event"
        );
        assert_eq!(
            host.sounds
                .iter()
                .filter(|(_, channel, _)| *channel == SoundChannel::Reload)
                .count(),
            usize::from(has_magazine),
            "{gun} did not play one clip per reload event"
        );
        assert!(host.sound_stops > 0, "{gun} reload did not stop the shot clip");
        for (path, _, volume) in &host.sounds {
            assert_eq!(*volume, 1.0, "{gun} stacked volume on {}", path.display());
            let text = path.to_string_lossy();
            assert!(
                !text.contains("SideArmSounds") && !text.contains("PistolReloads"),
                "{gun} played legacy folder clip {text}"
            );
        }
    }
}

#[test]
fn two_fitted_shot_parts_play_one_clip_without_stacking_or_masking_the_shot() {
    let _guard = lock_settings();
    let temp = TempRoot::new("two-shot-parts");
    make_package(temp.path());
    for name in [
        "Duke 556_suppressor.wav",
        "Duke 556_long-barrel.wav",
        "Duke 556_extended-mag.wav",
    ] {
        write_valid_wav(&temp.path().join("assets/attachment_sounds").join(name));
    }
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\ngun = \"duke-556\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nbarrel = \"barrel.long\"\nmagazine = \"magazine.extended\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.gun_key = Some(model_key::model_key64("w_ar_duke_01"));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    host.events.push_back(0);
    runtime.tick(&mut host);
    host.events.push_back(EVENT_RELOAD);
    runtime.tick(&mut host);
    assert_eq!(host.sounds.len(), 2, "sounds: {:?}", host.sounds);
    assert_eq!(host.sounds[0].1, SoundChannel::Shot);
    assert!(
        host.sounds[0].0.ends_with("Duke 556_suppressor.wav"),
        "{}",
        host.sounds[0].0.display()
    );
    assert_eq!(host.sounds[1].1, SoundChannel::Reload);
    assert!(
        host.sounds[1].0.ends_with("Duke 556_extended-mag.wav"),
        "{}",
        host.sounds[1].0.display()
    );
    assert!(host
        .sounds
        .iter()
        .all(|(path, _, volume)| *volume == 1.0 && !path.to_string_lossy().contains("long-barrel")));
}

#[test]
fn f3_reload_and_f9_keep_fallback_editor_state_and_live_settings() {
    let _guard = lock_settings();
    let temp = TempRoot::new("f3-editor-live");
    make_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 1\nonly_listed = 0\n\n[extras]\nbadge = 1\nphoto_mode = 1\nloadout_card = 0\n\n[keys]\neditor_compare = X\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.gun_name = Some("Duke 556".to_string());
    host.gun_key = Some(model_key::model_key64("w_ar_duke_01"));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let mut session = runtime.build_editor_session(&mut host).unwrap();
    session.select_slot_name("barrel");
    assert!(session.move_part(1));
    session.open_compare();
    runtime.editor_fallback = Some(session);

    // Edit config.toml and settings.ini outside the editor, then press F3.
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nbarrel = \"barrel.long\"\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("settings.ini"),
        "mod_enabled = 1\nonly_listed = 0\n\n[extras]\nbadge = 1\nphoto_mode = 0\nloadout_card = 1\n\n[keys]\neditor_compare = X\neditor_photo = Q\n\n[part_effects]\nmuzzle.suppressor = damage=2\n",
    )
    .unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    let session = runtime
        .editor_fallback
        .as_ref()
        .expect("F3 closed the fallback editor session");
    assert_eq!(session.selected_slot(), "barrel");
    assert_eq!(session.focused_item_id(), Some("barrel.long"));
    assert!(session.compare_open, "F3 closed compare");
    assert_eq!(
        session.config.items.get("barrel").map(String::as_str),
        Some("barrel.long")
    );
    assert_eq!(session.keys.compare, b'X' as u32);
    assert_eq!(session.keys.photo, b'Q' as u32);
    assert_eq!(
        session
            .part_effects
            .get("muzzle.suppressor", bolt_on_mod::stats::EffectField::Damage),
        Some(2.0)
    );
    assert!(!session.extras.photo_mode);
    assert!(session.extras.loadout_card);

    // F9 saves a new config and the open session follows it without losing
    // the selected slot or compare view.
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[5]);
    let saved = parse_config(&fs::read_to_string(temp.path().join("config.toml")).unwrap())
        .expect("F9 wrote invalid config");
    let session = runtime
        .editor_fallback
        .as_ref()
        .expect("F9 closed the fallback editor session");
    assert_eq!(session.selected_slot(), "barrel");
    assert!(session.compare_open);
    assert_eq!(session.config.items, saved.items);
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let source = entry.path();
        let target = to.join(entry.file_name());
        if source.is_dir() {
            copy_tree(&source, &target);
        } else {
            fs::copy(&source, &target).unwrap();
        }
    }
}

fn expected_clip_for(root: &Path, gun_name: &str, spec: &SoundSpec) -> PathBuf {
    if let Some(variant) = spec.clip_variant {
        let name = format!("{}_{}.wav", gun_clip_file_stem(gun_name), variant);
        if root.join("assets/attachment_sounds").join(&name).is_file() {
            return PathBuf::from("assets/attachment_sounds").join(name);
        }
    }
    PathBuf::from("assets/sounds/generated").join(format!("{}.wav", spec.case_id))
}

fn assert_new_sound(
    host: &FakeHost,
    before: usize,
    channel: SoundChannel,
    expected: Option<&Path>,
    context: &str,
) {
    let new_sounds = &host.sounds[before..];
    match expected {
        Some(path) => {
            assert_eq!(
                new_sounds.len(),
                1,
                "{context}: expected one {channel:?} sound, got {new_sounds:?}"
            );
            assert_eq!(new_sounds[0].1, channel, "{context}: channel");
            assert_eq!(new_sounds[0].2, 1.0, "{context}: volume");
            assert!(
                new_sounds[0].0.ends_with(path),
                "{context}: played {} instead of {}",
                new_sounds[0].0.display(),
                path.display()
            );
        }
        None => assert!(
            new_sounds.is_empty(),
            "{context}: expected no sound, got {new_sounds:?}"
        ),
    }
}

fn full_baseline_for_gun(gun: &bolt_on_mod::config::GunEntry) -> BTreeMap<String, String> {
    let mut items = BTreeMap::new();
    for slot in SLOTS {
        if !gun.slots.iter().any(|supported| supported == slot) {
            continue;
        }
        let safe = match slot {
            "barrel" => "barrel.long",
            "underbarrel" => "underbarrel.angled",
            "magazine" => "magazine.extended",
            "stock" => "stock.heavy",
            _ => ITEMS
                .iter()
                .find(|item| item.slot == slot && !is_stock_item(item.id))
                .unwrap_or_else(|| panic!("no fitting part for {slot}"))
                .id,
        };
        assert!(item_by_id(safe).is_some(), "missing safe baseline {safe}");
        items.insert(slot.to_string(), safe.to_string());
    }
    items
}

#[test]
fn full_player_scenario_walks_all_guns_parts_tools_editor_and_settings() {
    let _guard = lock_settings();
    let temp = TempRoot::new("full-player-scenario");
    let root = temp.path();
    make_composite_package(root);
    fs::copy(
        repo_root().join("bolt-on-keys.ini"),
        root.join("bolt-on-keys.ini"),
    )
    .unwrap();
    copy_tree(
        &repo_root().join("sound-clips/attachment_sounds"),
        &root.join("assets/attachment_sounds"),
    );
    let settings_path = root.join("settings.ini");
    fs::write(
        &settings_path,
        "; Bolt-On settings\nmod_enabled = 1\nonly_listed = 0\n\n[guns]\n\"Duke 556\" = 1\n",
    )
    .unwrap();
    let config_path = root.join("config.toml");
    let shipped_config = fs::read_to_string(repo_root().join("config.toml")).unwrap();
    let parsed_shipped = parse_config(&shipped_config).unwrap();
    assert_eq!(parsed_shipped.guns.len(), 59, "shipped gun list");
    let shipped_items = parsed_shipped.items.clone();
    let write_items = |items: &BTreeMap<String, String>| {
        let text = render_config_items(&shipped_config, items).unwrap();
        fs::write(&config_path, text).unwrap();
    };

    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    seed_recipe_bounds(&mut host, root);
    host.equipped = None;
    host.gun_name = None;
    host.gun_key = None;
    host.family = None;
    let mut runtime = runtime_for(root, &mut host);
    runtime.tick(&mut host);

    let mut gun_switches = 0usize;
    let mut full_part_changes = 0usize;
    let mut isolated_sound_changes = 0usize;
    let mut shot_events = 0usize;
    let mut reload_events = 0usize;

    for (gun_index, gun) in parsed_shipped.guns.iter().enumerate() {
        let weapon_id = 0x2000 + gun_index as u32;
        host.equipped = Some(WeaponState::stock(weapon_id, 30));
        host.gun_name = Some(gun.name.clone());
        host.gun_key = None;
        host.family = None;
        host.events.push_back(EVENT_WEAPON_CHANGED);
        runtime.tick(&mut host);
        gun_switches += 1;
        assert!(
            host.log_text()
                .contains(&format!("sound clip: matched {} -> ", gun.name)),
            "gun switch did not resolve {}: {}",
            gun.name,
            host.log_text()
        );

        // Full loadout: every fitting slot is filled with a safe part, and
        // each slot takes every compatible non-stock part in turn. Shot and
        // reload follow every single change.
        let baseline = full_baseline_for_gun(gun);
        assert_eq!(baseline.len(), gun.slots.len(), "{} baseline slots", gun.name);
        for slot in SLOTS {
            if !gun.slots.iter().any(|supported| supported == slot) {
                continue;
            }
            let parts: Vec<&'static str> = ITEMS
                .iter()
                .filter(|item| item.slot == slot && !is_stock_item(item.id))
                .map(|item| item.id)
                .collect();
            assert!(!parts.is_empty(), "{} has no parts for {slot}", gun.name);
            for part in parts {
                let mut items = baseline.clone();
                items.insert(slot.to_string(), part.to_string());
                let fitted = filter_for_gun(&items, "rifle", Some(&gun.slots)).0;
                assert_eq!(
                    fitted.len(),
                    gun.slots.len(),
                    "{} {part}: full loadout lost a slot: {fitted:?}",
                    gun.name
                );
                assert_eq!(
                    fitted.get(slot).map(String::as_str),
                    Some(part),
                    "{} {part}: target part was dropped",
                    gun.name
                );
                write_items(&items);
                runtime.smoke_reload_loadout(&mut host);
                host.events.clear();
                runtime.tick(&mut host);
                let context = format!("{} {slot}={part}", gun.name);
                let slot_idx = bolt_on_mod::config::slot_index(slot).unwrap();
                let write = host.writes.last().expect("no weapon write after loadout change");
                assert_eq!(
                    write.slot_text(slot_idx), part,
                    "{context}: weapon write missed part"
                );
                let model = &host.models.last().expect("no model swap after loadout change").1;
                assert_eq!(
                    model.placements.len(), fitted.len(),
                    "{context}: model placements do not match fitted slots"
                );
                assert!(
                    model
                        .placements
                        .iter()
                        .any(|placement| placement.slot == slot && placement.item == part),
                    "{context}: model swap missed target part"
                );
                let expected_shot = shot_spec_for_items(&fitted)
                    .map(|spec| expected_clip_for(root, &gun.name, spec));
                let expected_reload = reload_spec_for_items(&fitted)
                    .map(|spec| expected_clip_for(root, &gun.name, spec));
                let before_shot = host.sounds.len();
                host.events.push_back(EVENT_SHOT);
                runtime.tick(&mut host);
                assert_new_sound(
                    &host,
                    before_shot,
                    SoundChannel::Shot,
                    expected_shot.as_deref(),
                    &format!("{context} shot"),
                );
                shot_events += 1;
                let before_reload = host.sounds.len();
                let stops_before = host.sound_stops;
                host.events.push_back(EVENT_RELOAD);
                runtime.tick(&mut host);
                assert_new_sound(
                    &host,
                    before_reload,
                    SoundChannel::Reload,
                    expected_reload.as_deref(),
                    &format!("{context} reload"),
                );
                if expected_shot.is_some() {
                    assert_eq!(
                        host.sound_stops,
                        stops_before + 1,
                        "{context}: reload did not stop the active shot"
                    );
                }
                reload_events += 1;
                host.models.clear();
                host.updated_parts.clear();
                full_part_changes += 1;
            }
        }

        // Isolated sound parts: each gun's own recorded clip for every
        // compatible sound-changing part, with both shot and reload events.
        for item in ITEMS.iter().filter(|item| {
            !is_stock_item(item.id)
                && part_changes_sound(item.id)
                && gun.slots.iter().any(|slot| slot == item.slot)
                && family_allows(item.slot, "rifle")
        }) {
            let mut items = BTreeMap::new();
            items.insert(item.slot.to_string(), item.id.to_string());
            let fitted = filter_for_gun(&items, "rifle", Some(&gun.slots)).0;
            assert_eq!(
                fitted.len(), 1,
                "{} {}: isolated part did not fit",
                gun.name, item.id
            );
            let shot_spec = shot_spec_for_items(&fitted);
            let reload_spec = reload_spec_for_items(&fitted);
            let spec = shot_spec.or(reload_spec).unwrap_or_else(|| {
                panic!("{} {}: sound part selected no sound spec", gun.name, item.id)
            });
            assert!(
                shot_spec.is_some() != reload_spec.is_some(),
                "{} {}: sound part selected both shot and reload",
                gun.name,
                item.id
            );
            if let Some(variant) = spec.clip_variant {
                let clip_name = format!(
                    "{}_{}.wav",
                    gun_clip_file_stem(&gun.name),
                    variant
                );
                assert!(
                    root.join("assets/attachment_sounds")
                        .join(&clip_name)
                        .is_file(),
                    "{} {}: missing recorded clip {clip_name}",
                    gun.name,
                    item.id
                );
            }
            write_items(&items);
            runtime.smoke_reload_loadout(&mut host);
            host.events.clear();
            runtime.tick(&mut host);
            let context = format!("{} isolated {}", gun.name, item.id);
            let write = host.writes.last().expect("no weapon write after isolated part");
            assert_eq!(
                write.slot_text(bolt_on_mod::config::slot_index(item.slot).unwrap()),
                item.id,
                "{context}: weapon write missed part"
            );
            assert_eq!(
                host.models.last().expect("no model swap").1.placements.len(),
                1,
                "{context}: isolated model has extra placements"
            );
            let expected_shot = shot_spec.map(|value| expected_clip_for(root, &gun.name, value));
            let expected_reload =
                reload_spec.map(|value| expected_clip_for(root, &gun.name, value));
            let before_shot = host.sounds.len();
            host.events.push_back(EVENT_SHOT);
            runtime.tick(&mut host);
            assert_new_sound(
                &host,
                before_shot,
                SoundChannel::Shot,
                expected_shot.as_deref(),
                &format!("{context} shot"),
            );
            shot_events += 1;
            let before_reload = host.sounds.len();
            let stops_before = host.sound_stops;
            host.events.push_back(EVENT_RELOAD);
            runtime.tick(&mut host);
            assert_new_sound(
                &host,
                before_reload,
                SoundChannel::Reload,
                expected_reload.as_deref(),
                &format!("{context} reload"),
            );
            if expected_shot.is_some() {
                assert_eq!(
                    host.sound_stops,
                    stops_before + 1,
                    "{context}: reload did not stop the active shot"
                );
            }
            reload_events += 1;
            host.models.clear();
            host.updated_parts.clear();
            isolated_sound_changes += 1;
        }

        assert!(
            !host.logs.iter().any(|(level, _)| *level == LogLevel::Error),
            "error logged while testing {}: {:?}",
            gun.name,
            host.logs
                .iter()
                .filter(|(level, _)| *level == LogLevel::Error)
                .collect::<Vec<_>>()
        );
        host.logs.clear();
    }
    assert_eq!(gun_switches, 59, "gun switches");
    assert_eq!(full_part_changes, 3169, "full loadout part changes");
    assert_eq!(isolated_sound_changes, 863, "isolated gun/part clip checks");
    assert_eq!(shot_events, 4032, "shot events");
    assert_eq!(reload_events, 4032, "reload events");

    // Stow the gun: all parts and beams are freed and the last gun is restored.
    host.logs.clear();
    host.equipped = None;
    host.gun_name = None;
    host.gun_key = None;
    host.family = None;
    host.events.push_back(EVENT_WEAPON_CHANGED);
    let restores_before = host.restores.len();
    let plays_before = host.sound_play_count;
    runtime.tick(&mut host);
    assert!(host.restores.len() > restores_before, "stow did not restore the gun");
    assert_eq!(host.sound_play_count, plays_before, "stow played a sound");
    assert!(
        active_objects(&host).is_empty(),
        "stow leaked objects: {:?}",
        active_objects(&host)
    );

    // Equip Duke 556 again for the single-gun tools and editor flow.
    let duke_name = "Duke 556";
    let duke_id = gun_id_for_game_name(duke_name).unwrap();
    assert_eq!(duke_id, "duke-556");
    let duke_weapon = 0x7001u32;
    write_items(&shipped_items);
    host.logs.clear();
    host.equipped = Some(WeaponState::stock(duke_weapon, 30));
    host.gun_name = Some(duke_name.to_string());
    host.gun_key = None;
    host.family = None;
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    runtime.smoke_reload_loadout(&mut host);
    host.events.clear();
    runtime.tick(&mut host);
    assert!(
        host.log_text()
            .contains("sound clip: matched Duke 556 -> duke-556"),
        "Duke 556 did not resolve: {}",
        host.log_text()
    );
    assert!(!active_objects(&host).is_empty(), "Duke 556 spawned no parts");
    let before_f8_sound = host.sounds.len();
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_new_sound(
        &host,
        before_f8_sound,
        SoundChannel::Shot,
        Some(Path::new(
            "assets/attachment_sounds/Duke 556_suppressor.wav",
        )),
        "pre-F8 shot",
    );
    host.events.push_back(0);
    runtime.tick(&mut host);

    // F8 off then on: stock restored, settings.ini written safely, parts back.
    host.logs.clear();
    let stops_before = host.sound_stops;
    press_key(&mut host, &mut runtime, 0x77);
    assert!(!runtime.mod_enabled, "F8 did not disable the mod");
    assert!(
        host.log_text().contains("mod disabled by F8"),
        "{}",
        host.log_text()
    );
    assert!(active_objects(&host).is_empty(), "F8 off leaked parts");
    assert!(host.restores.contains(&duke_weapon), "F8 off did not restore stock");
    assert_eq!(host.optic_zooms.last().copied(), Some(1.0));
    assert!(host.sound_stops > stops_before, "F8 off did not stop the sound");
    let saved = fs::read_to_string(&settings_path).unwrap();
    assert!(
        saved.contains("mod_enabled = 0")
            && saved.contains("; Bolt-On settings")
            && saved.contains("\"Duke 556\" = 1"),
        "F8 off damaged settings.ini: {saved}"
    );
    let plays_off = host.sound_play_count;
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_eq!(host.sound_play_count, plays_off, "sound played while mod off");
    host.events.clear();
    press_key(&mut host, &mut runtime, 0x77);
    assert!(runtime.mod_enabled, "F8 did not enable the mod");
    assert!(
        host.log_text().contains("mod enabled by F8"),
        "{}",
        host.log_text()
    );
    assert!(!active_objects(&host).is_empty(), "F8 on did not spawn parts");
    let saved = fs::read_to_string(&settings_path).unwrap();
    assert!(saved.contains("mod_enabled = 1"), "F8 on did not save 1: {saved}");

    // F9 quick-test on an empty loadout fits the first muzzle part and plays
    // Duke 556's recorded suppressor clip.
    let empty_items = BTreeMap::new();
    write_items(&empty_items);
    runtime.smoke_reload_loadout(&mut host);
    host.events.clear();
    runtime.tick(&mut host);
    assert!(active_objects(&host).is_empty(), "empty loadout kept parts");
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[5]);
    assert_eq!(
        host.toasts.last().map(String::as_str),
        Some("Muzzle: Suppressor"),
        "F9 toast: {:?}",
        host.toasts
    );
    let quick_config = parse_config(&fs::read_to_string(&config_path).unwrap()).unwrap();
    assert_eq!(
        quick_config.items.get("muzzle").map(String::as_str),
        Some("muzzle.suppressor"),
        "F9 did not save muzzle.suppressor"
    );
    assert_eq!(host.writes.last().unwrap().slot_text(0), "muzzle.suppressor");
    assert!(host
        .models
        .last()
        .unwrap()
        .1
        .placements
        .iter()
        .any(|part| part.slot == "muzzle" && part.item == "muzzle.suppressor"));
    let before_f9_shot = host.sounds.len();
    host.events.push_back(EVENT_SHOT);
    runtime.tick(&mut host);
    assert_new_sound(
        &host,
        before_f9_shot,
        SoundChannel::Shot,
        Some(Path::new("assets/attachment_sounds/Duke 556_suppressor.wav")),
        "F9 shot",
    );
    host.events.push_back(0);
    runtime.tick(&mut host);

    // F10 stats readout.
    host.logs.clear();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[6]);
    assert_eq!(
        host.toasts.last().map(String::as_str),
        Some("Stats: Duke 556 -> log"),
        "F10 toast: {:?}",
        host.toasts
    );
    let stats_log = host.log_text();
    assert!(stats_log.contains("stats readout: Duke 556"), "{stats_log}");
    assert!(
        stats_log.contains("build: Muzzle=Suppressor |"),
        "{stats_log}"
    );

    // F5 self-check walks all 58 parts and 101 recipe models and restores.
    let selfcheck_log_path = bolt_on_mod::selfcheck::log_path(Some(root));
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[3]);
    for _ in 0..400 {
        host.time_ms += bolt_on_mod::selfcheck::STEP_DELAY_MS;
        runtime.tick(&mut host);
        let text = fs::read_to_string(&selfcheck_log_path).unwrap_or_default();
        if text.contains("test objects left:") {
            break;
        }
    }
    let selfcheck_log = fs::read_to_string(&selfcheck_log_path).unwrap_or_default();
    assert!(
        selfcheck_log.contains(
            "summary: 58 of 58 parts spawned, 101 of 101 recipe models spawned, 0 errors"
        ),
        "{selfcheck_log}"
    );
    assert!(selfcheck_log.contains("failures: none"), "{selfcheck_log}");
    assert!(
        selfcheck_log.contains("test objects left: 0; loadout restored: yes"),
        "{selfcheck_log}"
    );
    assert_eq!(selfcheck_log.matches("result: PASS").count(), 4, "{selfcheck_log}");
    assert!(!selfcheck_log.contains("result: FAIL"), "{selfcheck_log}");
    assert_eq!(runtime.smoke_busy() & 1, 0, "self-check still running");
    runtime.tick(&mut host);
    assert!(
        !active_objects(&host).is_empty(),
        "self-check did not restore the normal parts"
    );

    // F7 box dump: all 121 model names looked up and written.
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[4]);
    let dump_json_path = root
        .join("logs")
        .join(bolt_on_mod::boxdump::DUMP_JSON_FILE);
    let dump_text_path = root
        .join("logs")
        .join(bolt_on_mod::boxdump::DUMP_TEXT_FILE);
    for _ in 0..300 {
        if runtime.smoke_busy() & 2 == 0 && dump_json_path.is_file() && dump_text_path.is_file() {
            break;
        }
        host.time_ms += bolt_on_mod::boxdump::STEP_DELAY_MS;
        runtime.tick(&mut host);
    }
    assert_eq!(runtime.smoke_busy() & 2, 0, "box dump did not finish");
    let dump_json = fs::read_to_string(&dump_json_path).unwrap();
    assert!(dump_json.contains("\"planned\": 121"), "{dump_json}");
    assert!(dump_json.contains("\"checked\": 121"), "{dump_json}");
    assert!(dump_json.contains("\"found\": 121"), "{dump_json}");
    assert!(dump_json.contains("\"missing\": 0"), "{dump_json}");
    assert!(dump_json.contains("\"stopped\": false"), "{dump_json}");
    let dump_text = fs::read_to_string(&dump_text_path).unwrap();
    assert_eq!(
        dump_text
            .lines()
            .filter(|line| line.starts_with("name "))
            .count(),
        121,
        "box dump row count"
    );
    assert!(
        host.log_text()
            .contains("model box dump: 121 of 121 names checked, 121 found, 0 missing"),
        "{}",
        host.log_text()
    );

    // Editor open/close, compare, stage and remove via the fallback controls.
    host.logs.clear();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[0]);
    let editor_log = host.log_text();
    assert!(
        editor_log.contains("editor: open requested from F1 key"),
        "{editor_log}"
    );
    assert!(editor_log.contains("editor: gun Duke 556"), "{editor_log}");
    if cfg!(windows) {
        assert!(bolt_on_mod::editor_win::is_open(), "editor window did not open");
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};
            let title: Vec<u16> =
                std::ffi::OsStr::new(bolt_on_mod::editor::WINDOW_TITLE)
                    .encode_wide()
                    .chain(Some(0))
                    .collect();
            let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
            assert!(!hwnd.is_null(), "editor window not found by title");
            assert_ne!(
                unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) },
                0,
                "WM_CLOSE post failed"
            );
        }
        runtime.tick(&mut host);
        assert!(!bolt_on_mod::editor_win::is_open(), "editor window stayed open");
        assert!(
            host.log_text().contains("editor: panel closed"),
            "{}",
            host.log_text()
        );
    } else {
        assert!(
            runtime.editor_fallback.is_some(),
            "editor fallback missing: {editor_log}"
        );
        assert!(!bolt_on_mod::editor_win::is_open());
    }
    if runtime.editor_fallback.is_none() {
        let session = runtime
            .build_editor_session(&mut host)
            .expect("editor session after window close");
        runtime.editor_fallback = Some(session);
        runtime.tick(&mut host);
    }
    {
        let session = runtime.editor_fallback.as_mut().unwrap();
        session.open_compare();
        assert!(session.compare_open, "compare did not open");
        assert!(
            session.compare_items(CompareSource::Stock).is_empty(),
            "stock compare side was not empty"
        );
        assert_eq!(
            session
                .compare_items(CompareSource::Current)
                .get("muzzle")
                .map(String::as_str),
            Some("muzzle.suppressor"),
            "current compare side lost the fitted part"
        );
        assert_eq!(
            session
                .compare_stat_rows(CompareSource::Stock, CompareSource::Current)
                .len(),
            5,
            "compare stat row count"
        );
        assert!(session
            .compare_preview_parts(CompareSource::Current)
            .iter()
            .any(|part| part.slot == "muzzle"));
        assert!(
            session
                .compare_preview_bounds(CompareSource::Stock, CompareSource::Current)
                .is_some(),
            "compare bounds missing"
        );
        session.close_compare();
        assert!(!session.compare_open, "compare did not close");
        assert!(session.last_compared.is_some(), "compare lost last build");
    }
    settings::request_editor_next_slot();
    runtime.tick(&mut host);
    assert_eq!(
        runtime.editor_fallback.as_ref().unwrap().selected_slot(),
        "barrel"
    );
    settings::request_editor_next_part();
    runtime.tick(&mut host);
    assert_eq!(
        runtime
            .editor_fallback
            .as_ref()
            .unwrap()
            .focused_item_id(),
        Some("barrel.long"),
        "fallback focus: {}",
        host.log_text()
    );
    settings::request_editor_stage_part();
    runtime.tick(&mut host);
    assert!(
        host.log_text()
            .contains("editor fallback: Saved barrel = barrel.long to config.toml"),
        "{}",
        host.log_text()
    );
    let staged = parse_config(&fs::read_to_string(&config_path).unwrap()).unwrap();
    assert_eq!(
        staged.items.get("barrel").map(String::as_str),
        Some("barrel.long")
    );
    let barrel_idx = bolt_on_mod::config::slot_index("barrel").unwrap();
    assert_eq!(
        host.writes.last().unwrap().slot_text(barrel_idx),
        "barrel.long"
    );
    settings::request_editor_remove_part();
    runtime.tick(&mut host);
    assert!(
        host.log_text()
            .contains("editor fallback: Removed barrel from config.toml"),
        "{}",
        host.log_text()
    );
    let removed = parse_config(&fs::read_to_string(&config_path).unwrap()).unwrap();
    assert!(!removed.items.contains_key("barrel"));
    assert_eq!(host.writes.last().unwrap().slot_text(barrel_idx), "");

    // Save tuned settings.ini and reload it with F3 while the fallback stays
    // open. F3 keeps the editor state, updates the live session and applies
    // the tuned part effect to the weapon.
    fs::write(
        &settings_path,
        "; keep header\nmod_enabled = 1\nonly_listed = 0\n\n[guns]\n\"Duke 556\" = 1\n\n[extras]\nbadge = 1\nphoto_mode = 1\nloadout_card = 1\n\n[keys]\neditor_compare = X\neditor_photo = Q\n\n[part_effects]\nmuzzle.suppressor = damage=2 accuracy=1 handling=0.5 range=1 plan_damage=20 plan_range=30\n",
    )
    .unwrap();
    host.logs.clear();
    let write_before_f3 = *host.writes.last().unwrap();
    press_key(&mut host, &mut runtime, DEFAULT_KEYS[2]);
    let reload_log = host.log_text();
    assert!(
        reload_log.contains("settings.ini: reload; mod enabled"),
        "{reload_log}"
    );
    assert!(
        reload_log.contains("reload: keys open_editor=0x70 toggle=0x71 reload=0x72 selfcheck=0x74 dump_boxes=0x76 quick_cycle=0x78 stats_readout=0x79"),
        "{reload_log}"
    );
    assert!(
        reload_log.contains("reload: sounds 1 base + 11 generated, 5 magazine reloads; clips"),
        "{reload_log}"
    );
    assert!(
        reload_log.contains("part effects tuned for "),
        "{reload_log}"
    );
    assert_eq!(runtime.keys.editor.compare, b'X' as u32);
    assert_eq!(runtime.keys.editor.photo, b'Q' as u32);
    let write_after_f3 = *host.writes.last().unwrap();
    assert!(
        write_after_f3.game.damage > write_before_f3.game.damage,
        "F3 did not apply the tuned suppressor damage"
    );
    {
        let session = runtime
            .editor_fallback
            .as_ref()
            .expect("fallback session stayed ready after F3");
        assert_eq!(
            session.extras,
            bolt_on_mod::user_settings::Extras::ALL_ON,
            "F3 did not apply extras"
        );
        assert_eq!(session.keys.compare, b'X' as u32);
        assert_eq!(
            session
                .part_effects
                .get("muzzle.suppressor", bolt_on_mod::stats::EffectField::Damage),
            Some(2.0),
            "F3 did not apply part effects"
        );
        assert_eq!(
            session.config.items.get("muzzle").map(String::as_str),
            Some("muzzle.suppressor")
        );
        assert!(!session.compare_open);
    }

    // Close the editor and shut down: no window, fallback or object handle stays.
    runtime.editor_fallback = None;
    runtime.tick(&mut host);
    bolt_on_mod::editor_win::close();
    runtime.tick(&mut host);
    assert!(runtime.editor_fallback.is_none(), "fallback editor left open");
    assert!(!bolt_on_mod::editor_win::is_open(), "editor window left open");
    runtime.shutdown(&mut host);
    assert!(!bolt_on_mod::editor_win::is_open(), "shutdown left window open");
    assert!(runtime.editor_fallback.is_none(), "shutdown left fallback");
    assert!(
        active_objects(&host).is_empty(),
        "shutdown leaked objects: {:?}",
        active_objects(&host)
    );
    let freed: BTreeSet<usize> = host.freed_parts.iter().copied().collect();
    assert_eq!(
        freed.len(),
        host.freed_parts.len(),
        "an object handle was freed more than once"
    );
    let spawned: BTreeSet<usize> = host
        .spawned_parts
        .iter()
        .map(|(_, _, object, _)| *object)
        .collect();
    assert_eq!(
        freed, spawned,
        "spawned object handles do not match freed handles"
    );
    let shutdown_log = host.log_text();
    let objects_line = shutdown_log
        .lines()
        .rev()
        .find(|line| line.starts_with("objects: spawned "))
        .expect("shutdown did not log object counts");
    assert!(
        objects_line.ends_with("live 0 at shutdown"),
        "{objects_line}"
    );
    assert!(
        !shutdown_log.contains("possible orphan"),
        "{shutdown_log}"
    );
    assert!(
        !shutdown_log.contains("could not be restored"),
        "{shutdown_log}"
    );
    assert_eq!(
        host.sound_play_count,
        host.sounds.len(),
        "silent sound calls were counted"
    );
    assert!(
        host.sound_stops <= host.sound_play_count,
        "more sound stops than starts: {} vs {}",
        host.sound_stops,
        host.sound_play_count
    );
    for (path, _, volume) in &host.sounds {
        assert_eq!(*volume, 1.0, "stacked volume on {}", path.display());
        assert!(
            path.is_file(),
            "played clip is missing from the package: {}",
            path.display()
        );
        let text = path.to_string_lossy();
        assert!(
            !text.contains("SideArmSounds") && !text.contains("PistolReloads"),
            "legacy folder clip played: {text}"
        );
    }
}
