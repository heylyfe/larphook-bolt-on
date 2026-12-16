// SPDX-License-Identifier: GPL-3.0-or-later
//! Robustness tests against a deliberately bad fake game host: null handles,
//! zero return codes, bad boxes, models that never load, bad pointers, failed
//! world adds and failed frees. Also fuzz, soak, race and cache cap checks.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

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

use bolt_on_mod::config::{family_allows, is_stock_item, DEFAULT_KEYS};
use bolt_on_mod::detour::DetourPlan;
use bolt_on_mod::glb::{AttachmentNode, GunModel};
use bolt_on_mod::host::{
    AttachError, GunPose, Host, LogLevel, ModelBoxLookup, ModelSwap, SoundChannel, EVENT_RELOAD,
    EVENT_SHOT, EVENT_WEAPON_CHANGED, NO_WEAPON,
};
use bolt_on_mod::model_key::{self, NamedModel};
use bolt_on_mod::sdk::PluginApi;
use bolt_on_mod::shape::GunBounds;
use bolt_on_mod::weapon::WeaponState;
use bolt_on_mod::{make_runtime, settings};

const MAX_LOG_BYTES: usize = 2 * 1024 * 1024;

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
            "bolt-on-robustness-{}-{}-{}",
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

fn make_composite_package(root: &Path) {
    make_package(root);
    fs::copy(
        repo_root().join("config-attachment-models.toml"),
        root.join("config-attachment-models.toml"),
    )
    .unwrap();
}

fn test_gun_model() -> GunModel {
    let mut nodes = BTreeMap::new();
    for (slot, translation) in [
        ("muzzle", [0.608, 0.006, 0.0]),
        ("barrel", [0.42, 0.006, 0.0]),
        ("optic", [0.01, 0.0305, 0.0]),
        ("underbarrel", [0.22, -0.062, 0.0]),
        ("magazine", [0.0, -0.062, 0.0]),
        ("stock", [-0.15, 0.0, 0.0]),
        ("ammo", [-0.05, -0.062, 0.023]),
        ("charm", [-0.2, -0.062, 0.023]),
        ("paint", [0.0, 0.045, 0.0]),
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

fn test_pose(position: [f32; 3]) -> GunPose {
    GunPose {
        right: [1.0, 0.0, 0.0],
        forward: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, 1.0],
        position,
        scale: [1.0, 1.0, 1.0],
    }
}

fn seed_bounds(host: &mut TestHost) {
    let bounds = GunBounds {
        min: [-0.10, -0.03, -0.03],
        max: [0.10, 0.03, 0.03],
    };
    for model in model_key::game_model_catalog() {
        host.part_bounds.insert(model.key, bounds);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpawnFault {
    Healthy,
    NullHandle,
    BadPointer,
    ZeroCode,
    NeverLoads,
    WorldAddFails,
    RandomCode,
    NoisyCode,
}

#[derive(Clone, Debug)]
enum MidTickSpawn {
    RewriteConfig(String),
}

struct Chaos {
    state: u64,
}

impl Chaos {
    fn new(seed: u64) -> Self {
        Self { state: seed.max(1) }
    }

    fn next(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        if n == 0 {
            0
        } else {
            self.next() % n
        }
    }

    fn chance(&mut self, one_in: u64) -> bool {
        self.below(one_in) == 0
    }
}

struct TestHost {
    equipped: Option<WeaponState>,
    logs: Vec<(LogLevel, String)>,
    log_bytes: usize,
    max_line_bytes: usize,
    dropped_logs: usize,
    time_ms: u64,
    events: VecDeque<u32>,
    keys: BTreeMap<u32, bool>,
    has_weapon: bool,
    has_sound: bool,
    has_model: bool,
    has_events: bool,
    weapon_read_err: Option<i32>,
    weapon_write_err: Option<i32>,
    weapon_restore_err: Option<i32>,
    sound_err: Option<i32>,
    model_err: Option<i32>,
    gun_model: Option<GunModel>,
    gun_key: Option<u64>,
    gun_name: Option<String>,
    gun_names: Option<Vec<String>>,
    family: Option<String>,
    part_bounds: BTreeMap<u64, GunBounds>,
    attach_pose: Option<GunPose>,
    spawn_fault: SpawnFault,
    noisy_slot: Option<String>,
    no_free: bool,
    next_object: usize,
    next_code: i32,
    live_objects: BTreeSet<usize>,
    freed_counts: BTreeMap<usize, u32>,
    spawned: Vec<(String, u64, usize)>,
    freed: Vec<usize>,
    updated: usize,
    bad_events: Vec<String>,
    seen_faults: BTreeSet<&'static str>,
    paused: bool,
    chaos: Option<Chaos>,
    config_path: Option<PathBuf>,
    mid_tick_spawn: Option<MidTickSpawn>,
    mid_reload_rewrite: Option<String>,
    lookup_box: Option<ModelBoxLookup>,
}

impl TestHost {
    fn normal(weapon: WeaponState) -> Self {
        Self {
            equipped: Some(weapon),
            logs: Vec::new(),
            log_bytes: 0,
            max_line_bytes: 0,
            dropped_logs: 0,
            time_ms: 0,
            events: VecDeque::new(),
            keys: BTreeMap::new(),
            has_weapon: true,
            has_sound: true,
            has_model: true,
            has_events: true,
            weapon_read_err: None,
            weapon_write_err: None,
            weapon_restore_err: None,
            sound_err: None,
            model_err: None,
            gun_model: Some(test_gun_model()),
            gun_key: Some(0x1234_5678_9ABC_DEF0),
            gun_name: None,
            gun_names: None,
            family: Some("rifle".to_string()),
            part_bounds: BTreeMap::new(),
            attach_pose: Some(test_pose([0.5, 0.0, 0.0])),
            spawn_fault: SpawnFault::Healthy,
            noisy_slot: None,
            no_free: false,
            next_object: 0x20_0000,
            next_code: 0,
            live_objects: BTreeSet::new(),
            freed_counts: BTreeMap::new(),
            spawned: Vec::new(),
            freed: Vec::new(),
            updated: 0,
            bad_events: Vec::new(),
            seen_faults: BTreeSet::new(),
            paused: false,
            chaos: None,
            config_path: None,
            mid_tick_spawn: None,
            mid_reload_rewrite: None,
            lookup_box: None,
        }
    }

    fn set_key(&mut self, vk: u32, down: bool) {
        self.keys.insert(vk, down);
    }

    fn log_text(&self) -> String {
        self.logs
            .iter()
            .map(|(_, message)| message.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn logs_after(&self, mark: usize) -> String {
        self.logs[mark..]
            .iter()
            .map(|(_, message)| message.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn chaos_roll(&mut self, n: u64) -> Option<u64> {
        self.chaos.as_mut().map(|chaos| chaos.below(n))
    }

    fn record_fault(&mut self, name: &'static str) {
        self.seen_faults.insert(name);
    }

    fn log_line(&mut self, level: LogLevel, message: &str) {
        if self.config_path.is_some() && message.starts_with("reload: keys") {
            if let Some(text) = self.mid_reload_rewrite.take() {
                if let Some(path) = self.config_path.clone() {
                    let _ = fs::write(path, text);
                }
            }
        }
        let bytes = message.len();
        self.max_line_bytes = self.max_line_bytes.max(bytes);
        if self.log_bytes + bytes <= MAX_LOG_BYTES {
            self.log_bytes += bytes;
            self.logs.push((level, message.to_string()));
        } else {
            self.dropped_logs += 1;
        }
    }

    fn attach_spawn_impl(
        &mut self,
        slot: &str,
        model_key: u64,
        _pose: &GunPose,
    ) -> Result<usize, AttachError> {
        if let Some(action) = self.mid_tick_spawn.take() {
            match action {
                MidTickSpawn::RewriteConfig(text) => {
                    if let Some(path) = self.config_path.clone() {
                        let _ = fs::write(path, text);
                    }
                }
            }
        }
        let mut fault = self.spawn_fault;
        if self.chaos.is_some() {
            let roll = self.chaos_roll(12).unwrap_or(0);
            fault = match roll {
                0 => SpawnFault::NullHandle,
                1 => SpawnFault::BadPointer,
                2 => SpawnFault::ZeroCode,
                3 => SpawnFault::NeverLoads,
                4 => SpawnFault::WorldAddFails,
                5 => SpawnFault::RandomCode,
                _ => SpawnFault::Healthy,
            };
        }
        match fault {
            SpawnFault::Healthy => {
                let object = self.next_object;
                self.next_object += 1;
                self.live_objects.insert(object);
                self.spawned.push((slot.to_string(), model_key, object));
                Ok(object)
            }
            SpawnFault::NullHandle => {
                self.record_fault("null handle");
                Ok(0)
            }
            SpawnFault::BadPointer => {
                self.record_fault("bad pointer");
                Ok(0x10)
            }
            SpawnFault::ZeroCode => {
                self.record_fault("zero return code");
                Err(AttachError::Code(0))
            }
            SpawnFault::NeverLoads => {
                self.record_fault("model never loads");
                Err(AttachError::Code(4))
            }
            SpawnFault::WorldAddFails => {
                self.record_fault("world add fails");
                Err(AttachError::Code(9))
            }
            SpawnFault::RandomCode => {
                self.next_code = self.next_code.wrapping_add(1).max(100);
                Err(AttachError::Code(self.next_code))
            }
            SpawnFault::NoisyCode => {
                if self.noisy_slot.as_deref() == Some(slot) {
                    self.next_code = self.next_code.wrapping_add(1).max(1);
                    Err(AttachError::Code(self.next_code))
                } else {
                    Err(AttachError::Code(77))
                }
            }
        }
    }
}

impl Host for TestHost {
    fn log(&mut self, level: LogLevel, message: &str) {
        self.log_line(level, message);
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

    fn gun_names(&mut self) -> Option<Vec<String>> {
        self.gun_names.clone()
    }

    fn weapon_read(&mut self) -> Result<Option<WeaponState>, i32> {
        if self.paused {
            return Err(NO_WEAPON);
        }
        if let Some(code) = self.weapon_read_err {
            return Err(code);
        }
        if let Some(roll) = self.chaos_roll(20) {
            return match roll {
                0 => Err(0),
                1 => Err(NO_WEAPON),
                2 => Ok(None),
                _ => Ok(self.equipped),
            };
        }
        Ok(self.equipped)
    }

    fn weapon_write(&mut self, _state: &WeaponState) -> Result<(), i32> {
        if let Some(code) = self.weapon_write_err {
            return Err(code);
        }
        if let Some(roll) = self.chaos_roll(12) {
            if roll == 0 {
                return Err(0);
            }
        }
        Ok(())
    }

    fn weapon_restore(&mut self, _weapon_id: u32) -> Result<(), i32> {
        if let Some(code) = self.weapon_restore_err {
            return Err(code);
        }
        if let Some(roll) = self.chaos_roll(12) {
            if roll == 0 {
                return Err(0);
            }
        }
        Ok(())
    }

    fn sound_play(
        &mut self,
        _path: &Path,
        _channel: SoundChannel,
        _volume: f32,
    ) -> Result<(), i32> {
        if let Some(code) = self.sound_err {
            return Err(code);
        }
        if let Some(roll) = self.chaos_roll(12) {
            if roll == 0 {
                return Err(0);
            }
        }
        Ok(())
    }

    fn gun_model(&mut self, _weapon_id: u32) -> Option<GunModel> {
        if let Some(roll) = self.chaos_roll(12) {
            match roll {
                0 => {
                    self.seen_faults.insert("zero gun box");
                    return Some(GunModel {
                        bounds: GunBounds {
                            min: [0.0, 0.0, 0.0],
                            max: [0.0, 0.0, 0.0],
                        },
                        nodes: BTreeMap::new(),
                    });
                }
                1 => {
                    self.seen_faults.insert("negative gun box");
                    return Some(GunModel {
                        bounds: GunBounds {
                            min: [0.0, 0.0, 0.0],
                            max: [-0.1, -0.1, -0.1],
                        },
                        nodes: BTreeMap::new(),
                    });
                }
                2 => return None,
                _ => {}
            }
        }
        self.gun_model.clone()
    }

    fn model_swap(&mut self, _weapon_id: u32, _model: &ModelSwap) -> Result<(), i32> {
        if let Some(code) = self.model_err {
            return Err(code);
        }
        if let Some(roll) = self.chaos_roll(12) {
            if roll == 0 {
                return Err(0);
            }
        }
        Ok(())
    }

    fn poll_events(&mut self) -> u32 {
        if self.paused {
            return 0;
        }
        self.events.pop_front().unwrap_or(0)
    }

    fn key_down(&mut self, vk: u32) -> bool {
        *self.keys.get(&vk).unwrap_or(&false)
    }

    fn weapon_family(&mut self) -> Option<String> {
        self.family.clone()
    }

    fn gun_pose(&mut self, _slot: &str) -> Result<GunPose, AttachError> {
        if self.paused {
            self.record_fault("paused pose");
            return Err(AttachError::Code(0));
        }
        if let Some(roll) = self.chaos_roll(24) {
            match roll {
                0 => {
                    self.record_fault("pose error");
                    return Err(AttachError::Code(0));
                }
                1 => {
                    self.record_fault("pose invalid");
                    let mut pose = self.attach_pose.unwrap_or_else(|| test_pose([0.0; 3]));
                    pose.right = [f32::NAN, 0.0, 0.0];
                    return Ok(pose);
                }
                _ => {}
            }
        }
        Ok(self
            .attach_pose
            .unwrap_or_else(|| test_pose([0.0, 0.0, 0.0])))
    }

    fn gun_name(&mut self, _weapon_id: u32) -> Option<String> {
        self.gun_name.clone()
    }

    fn gun_model_key(&mut self, _weapon_id: u32) -> Option<u64> {
        self.gun_key
    }

    fn named_models(&mut self) -> Vec<NamedModel> {
        model_key::game_model_catalog()
    }

    fn part_model_bounds(&mut self, model_key: u64) -> Option<GunBounds> {
        if let Some(roll) = self.chaos_roll(16) {
            match roll {
                0 => {
                    self.seen_faults.insert("zero part box");
                    return Some(GunBounds {
                        min: [0.0, 0.0, 0.0],
                        max: [0.0, 0.0, 0.0],
                    });
                }
                1 => {
                    self.seen_faults.insert("negative part box");
                    return Some(GunBounds {
                        min: [0.0, 0.0, 0.0],
                        max: [-0.1, -0.1, -0.1],
                    });
                }
                2 => return None,
                _ => {}
            }
        }
        self.part_bounds.get(&model_key).copied()
    }

    fn lookup_model_box(&mut self, _model_key: u64) -> Option<ModelBoxLookup> {
        self.lookup_box
    }

    fn attach_spawn(
        &mut self,
        slot: &str,
        model_key: u64,
        pose: &GunPose,
    ) -> Result<usize, AttachError> {
        self.attach_spawn_impl(slot, model_key, pose)
    }

    fn attach_update(&mut self, object: usize, _pose: &GunPose) -> Result<(), AttachError> {
        if object < 0x1_0000 {
            self.bad_events
                .push(format!("attach_update bad object 0x{object:X}"));
            return Err(AttachError::Code(1));
        }
        if !self.live_objects.contains(&object) {
            self.bad_events
                .push(format!("attach_update unknown object 0x{object:X}"));
            return Err(AttachError::Code(1));
        }
        if self.chaos.is_some() {
            self.record_fault("update reply");
            if let Some(roll) = self.chaos_roll(16) {
                if roll == 0 {
                    return Err(AttachError::Code(0));
                }
            }
        }
        self.updated += 1;
        Ok(())
    }

    fn attach_free(&mut self, object: usize) -> Result<(), AttachError> {
        if self.chaos.is_some() {
            if let Some(roll) = self.chaos_roll(20) {
                if roll == 0 {
                    self.record_fault("free fails");
                    return Err(AttachError::Code(7));
                }
            }
        }
        if self.no_free {
            self.record_fault("free fails");
            return Err(AttachError::Code(7));
        }
        if object < 0x1_0000 {
            self.bad_events
                .push(format!("attach_free bad object 0x{object:X}"));
            return Err(AttachError::Code(1));
        }
        if !self.live_objects.remove(&object) {
            self.bad_events
                .push(format!("double free or unknown object 0x{object:X}"));
            return Err(AttachError::Code(1));
        }
        *self.freed_counts.entry(object).or_insert(0) += 1;
        self.freed.push(object);
        Ok(())
    }

    fn attach_pose(&mut self, object: usize) -> Option<GunPose> {
        self.live_objects
            .contains(&object)
            .then(|| self.attach_pose.unwrap_or_else(|| test_pose([0.0; 3])))
    }

    fn now_ms(&mut self) -> u64 {
        self.time_ms
    }

    fn game_build(&mut self) -> String {
        "robustness-fake".to_string()
    }
}

fn assert_clean_frees(host: &TestHost, context: &str) {
    assert!(
        host.bad_events.is_empty(),
        "{context}: host saw bad calls: {:?}",
        host.bad_events
    );
    for (object, count) in &host.freed_counts {
        assert_eq!(
            *count, 1,
            "{context}: object 0x{object:X} freed {count} times"
        );
    }
}

fn config_with(items: &[(&str, &str)]) -> String {
    let mut text = String::from("family = \"rifle\"\nrounds = 30\n[items]\n");
    for (slot, item) in items {
        text.push_str(&format!("{slot} = \"{item}\"\n"));
    }
    text
}

fn random_config(rng: &mut Chaos) -> String {
    let mut chosen: BTreeMap<&str, &str> = BTreeMap::new();
    for slot in bolt_on_mod::catalogue::SLOTS {
        let options: Vec<&str> = bolt_on_mod::catalogue::ITEMS
            .iter()
            .filter(|item| {
                item.slot == slot && !is_stock_item(item.id) && family_allows(slot, "rifle")
            })
            .map(|item| item.id)
            .collect();
        if options.is_empty() {
            continue;
        }
        let pick = options[(rng.below(options.len() as u64) as usize).min(options.len() - 1)];
        chosen.insert(slot, pick);
    }
    if chosen.get("barrel") == Some(&"barrel.short")
        && chosen.get("underbarrel") == Some(&"underbarrel.bipod")
    {
        chosen.insert("barrel", "barrel.long");
    }
    if chosen.get("magazine") == Some(&"magazine.drum")
        && chosen.get("stock") == Some(&"stock.folding")
    {
        chosen.insert("stock", "stock.heavy");
    }
    let items: Vec<(&str, &str)> = chosen.into_iter().collect();
    config_with(&items)
}

struct SwitchRec {
    key: String,
    set: extern "C" fn(bool),
}

#[derive(Default)]
struct FakeApi {
    switches: Vec<SwitchRec>,
}

impl PluginApi for FakeApi {
    fn log(&mut self, _level: LogLevel, _message: &str) {}
    fn register_switch(
        &mut self,
        _group: &str,
        key: &str,
        _label: &str,
        _help: &str,
        _get: extern "C" fn() -> bool,
        set: extern "C" fn(bool),
    ) {
        self.switches.push(SwitchRec {
            key: key.to_string(),
            set,
        });
    }
    fn detour(
        &mut self,
        _target: usize,
        _plan: &DetourPlan,
        _hook: usize,
        _original_out: &mut usize,
    ) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn bad_host_null_handles_and_bad_pointers_are_rejected_and_keep_running() {
    let _guard = lock_settings();
    for fault in [SpawnFault::NullHandle, SpawnFault::BadPointer] {
        let temp = TempRoot::new("bad-pointer");
        make_composite_package(temp.path());
        let mut host = TestHost::normal(WeaponState::stock(7, 30));
        seed_bounds(&mut host);
        host.spawn_fault = fault;
        let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
        runtime.tick(&mut host);
        let logs = host.log_text();
        assert!(
            logs.contains("failed (code 5); game keeps running"),
            "{fault:?}: {logs}"
        );
        assert!(
            host.live_objects.is_empty(),
            "{fault:?}: a bad handle was tracked"
        );
        assert_clean_frees(&host, &format!("{fault:?} bad spawn"));

        host.spawn_fault = SpawnFault::Healthy;
        host.time_ms += 501;
        runtime.tick(&mut host);
        assert!(
            !host.live_objects.is_empty(),
            "{fault:?}: runtime did not recover"
        );
        runtime.shutdown(&mut host);
        assert!(host.live_objects.is_empty());
        assert_clean_frees(&host, &format!("{fault:?} recovery"));
        assert!(host.log_text().contains("live 0 at shutdown"));
    }
}

#[test]
fn bad_host_zero_return_codes_are_logged_and_skipped() {
    let _guard = lock_settings();
    let temp = TempRoot::new("zero-codes");
    make_composite_package(temp.path());
    let mut host = TestHost::normal(WeaponState::stock(7, 30));
    seed_bounds(&mut host);
    host.model_err = Some(0);
    host.weapon_write_err = Some(0);
    host.sound_err = Some(0);
    host.events.push_back(EVENT_SHOT);
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    let logs = host.log_text();
    assert!(
        logs.contains("model swap failed (code 0); game keeps running"),
        "{logs}"
    );
    assert!(
        logs.contains("weapon write failed (code 0); game keeps running"),
        "{logs}"
    );
    assert!(
        logs.contains("shot sound failed (code 0); game keeps running"),
        "{logs}"
    );

    // Clear the write/model errors so attachments apply, then fail restore.
    host.model_err = None;
    host.weapon_write_err = None;
    host.sound_err = None;
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(!host.live_objects.is_empty());
    let mark = host.logs.len();
    host.weapon_restore_err = Some(0);
    settings::set_attachments(false);
    runtime.tick(&mut host);
    let logs = host.logs_after(mark);
    assert!(
        logs.contains("restore failed for weapon 7 (code 0); game keeps running"),
        "{logs}"
    );

    // A zero return code from the attach call is logged and the loop retries.
    host.weapon_restore_err = None;
    settings::set_attachments(true);
    host.spawn_fault = SpawnFault::ZeroCode;
    host.events.push_back(EVENT_WEAPON_CHANGED);
    host.time_ms += 501;
    runtime.tick(&mut host);
    assert!(
        host.log_text()
            .contains("failed (code 0); game keeps running"),
        "{}",
        host.log_text()
    );
    let mark = host.logs.len();
    host.weapon_read_err = Some(0);
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    let logs = host.logs_after(mark);
    assert!(
        logs.contains("weapon read failed (code 0); skipping this change"),
        "{logs}"
    );

    host.weapon_read_err = None;
    host.spawn_fault = SpawnFault::Healthy;
    host.time_ms += 501;
    runtime.tick(&mut host);
    runtime.shutdown(&mut host);
    assert!(host.live_objects.is_empty());
    assert_clean_frees(&host, "zero return codes");
}

#[test]
fn bad_host_boxes_and_load_failures_are_logged_and_keep_running() {
    let _guard = lock_settings();
    // Zero and negative gun boxes are refused before placement.
    for zero in [true, false] {
        let temp = TempRoot::new("bad-gun-box");
        make_composite_package(temp.path());
        let mut host = TestHost::normal(WeaponState::stock(7, 30));
        seed_bounds(&mut host);
        let bounds = if zero {
            GunBounds {
                min: [0.0, 0.0, 0.0],
                max: [0.0, 0.0, 0.0],
            }
        } else {
            GunBounds {
                min: [0.0, 0.0, 0.0],
                max: [-0.5, -0.5, -0.5],
            }
        };
        host.gun_model = Some(GunModel {
            bounds,
            nodes: BTreeMap::new(),
        });
        let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
        runtime.tick(&mut host);
        assert!(
            host.log_text()
                .contains("gun bounding box has zero, negative or invalid size"),
            "{}",
            host.log_text()
        );
        assert!(host.live_objects.is_empty());
        host.gun_model = Some(test_gun_model());
        host.events.push_back(EVENT_WEAPON_CHANGED);
        runtime.tick(&mut host);
        assert!(!host.live_objects.is_empty());
        for model in host.part_bounds.values_mut() {
            *model = bounds;
        }
        let mark = host.logs.len();
        host.events.push_back(EVENT_WEAPON_CHANGED);
        runtime.tick(&mut host);
        let logs = host.logs_after(mark);
        assert!(
            logs.contains("no model size") || logs.contains("using code shape fallback"),
            "{logs}"
        );
        runtime.shutdown(&mut host);
        assert!(host.live_objects.is_empty());
        assert_clean_frees(&host, "bad boxes");
    }

    // Models that never load and a failed world add stay logged and retry.
    for fault in [SpawnFault::NeverLoads, SpawnFault::WorldAddFails] {
        let temp = TempRoot::new("bad-load");
        make_composite_package(temp.path());
        let mut host = TestHost::normal(WeaponState::stock(7, 30));
        seed_bounds(&mut host);
        host.spawn_fault = fault;
        let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
        runtime.tick(&mut host);
        let code = if fault == SpawnFault::NeverLoads {
            4
        } else {
            9
        };
        assert!(
            host.log_text()
                .contains(&format!("failed (code {code}); game keeps running")),
            "{fault:?}: {}",
            host.log_text()
        );
        assert!(host.live_objects.is_empty());
        host.spawn_fault = SpawnFault::Healthy;
        host.time_ms += 501;
        runtime.tick(&mut host);
        assert!(!host.live_objects.is_empty(), "{fault:?} did not recover");
        runtime.shutdown(&mut host);
        assert!(host.live_objects.is_empty());
        assert_clean_frees(&host, &format!("{fault:?}"));
    }
}

#[test]
fn bad_host_free_failure_logs_keeps_running_and_shutdown_retries() {
    let _guard = lock_settings();
    let temp = TempRoot::new("bad-free");
    make_composite_package(temp.path());
    let mut host = TestHost::normal(WeaponState::stock(7, 30));
    seed_bounds(&mut host);
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    let spawned = host.live_objects.len();
    assert!(spawned > 0);
    host.no_free = true;
    host.equipped = None;
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert_eq!(
        host.live_objects.len(),
        spawned,
        "a failed free must not drop the tracked object"
    );
    assert!(
        host.log_text()
            .contains("failed (code 7); game keeps running"),
        "{}",
        host.log_text()
    );
    runtime.tick(&mut host);
    host.no_free = false;
    runtime.shutdown(&mut host);
    assert!(host.live_objects.is_empty());
    assert_clean_frees(&host, "failed free shutdown");
    assert!(host.log_text().contains("live 0 at shutdown"));
}

#[test]
fn noise_from_one_slot_cannot_starve_other_slot_errors() {
    let _guard = lock_settings();
    let temp = TempRoot::new("noisy-slot");
    make_composite_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        config_with(&[("muzzle", "muzzle.compensator"), ("barrel", "barrel.long")]),
    )
    .unwrap();
    let mut host = TestHost::normal(WeaponState::stock(7, 30));
    seed_bounds(&mut host);
    host.spawn_fault = SpawnFault::NoisyCode;
    host.noisy_slot = Some("barrel".to_string());
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    host.time_ms = 0;
    for _ in 0..400u64 {
        host.time_ms += 501;
        runtime.tick(&mut host);
    }
    let logs = host.log_text();
    assert!(
        logs.contains("attach: muzzle failed (code 77); game keeps running"),
        "other slot was starved: {logs}"
    );
    let noisy_lines = host
        .logs
        .iter()
        .filter(|(_, message)| message.starts_with("attach: barrel failed"))
        .count();
    assert!(
        noisy_lines > 0 && noisy_lines <= 8,
        "noisy slot logged {noisy_lines} times"
    );
    host.spawn_fault = SpawnFault::Healthy;
    host.time_ms += 501;
    runtime.tick(&mut host);
    assert!(
        !host.live_objects.is_empty(),
        "runtime stalled after noisy slot"
    );
    runtime.shutdown(&mut host);
    assert_clean_frees(&host, "noisy slot");
}

#[test]
fn fuzz_attach_loop_millions_of_ticks_fixed_seed() {
    let _guard = lock_settings();
    let seed: u64 = 0x5EED_0B01_7A11_0001;
    println!("robustness fuzz seed: 0x{seed:016X}");
    let temp = TempRoot::new("fuzz");
    make_composite_package(temp.path());
    let mut host = TestHost::normal(WeaponState::stock(7, 30));
    seed_bounds(&mut host);
    host.config_path = Some(temp.path().join("config.toml"));
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    host.chaos = Some(Chaos::new(seed));
    let mut rng = Chaos::new(seed ^ 0xA5A5_5A5A_1234_5678);
    let started = Instant::now();
    let ticks: u64 = 2_000_000;
    for step in 0..ticks {
        host.time_ms = host.time_ms.wrapping_add(16);
        let reload = rng.chance(50_000);
        host.set_key(DEFAULT_KEYS[2], reload);
        if reload {
            let text = random_config(&mut rng);
            fs::write(temp.path().join("config.toml"), text).unwrap();
        }
        if rng.chance(2_000) {
            let weapon_id = [7u32, 12, 42, 99][rng.below(4) as usize];
            if rng.chance(4) {
                host.equipped = None;
            } else {
                host.equipped = Some(WeaponState::stock(weapon_id, 30));
                host.gun_key = Some(
                    model_key::GAME_MODEL_NAMES[rng.below(76) as usize].len() as u64 * 0x10001,
                );
                host.attach_pose = Some(test_pose([0.5 + (rng.below(10) as f32) * 0.01, 0.0, 0.0]));
            }
            host.events.push_back(EVENT_WEAPON_CHANGED);
        }
        if rng.chance(4_000) {
            host.events.push_back(EVENT_SHOT);
        }
        if rng.chance(6_000) {
            host.events.push_back(EVENT_RELOAD);
        }
        if rng.chance(25_000) {
            settings::set_spawn_parts(rng.chance(2));
        }
        if rng.chance(31_337) {
            settings::set_attachments(rng.chance(2));
        }
        if rng.chance(41_111) {
            settings::set_sounds(rng.chance(2));
        }
        runtime.tick(&mut host);
        if !host.bad_events.is_empty() {
            panic!(
                "fuzz seed 0x{seed:016X} step {step}: bad host call: {:?}",
                host.bad_events
            );
        }
        if host.log_bytes > MAX_LOG_BYTES || host.max_line_bytes > MAX_LOG_BYTES {
            panic!("fuzz seed 0x{seed:016X} step {step}: log cap exceeded");
        }
    }
    let elapsed = started.elapsed();
    assert!(
        elapsed.as_secs() < 60,
        "fuzz seed 0x{seed:016X} took {:?}",
        elapsed
    );
    for needed in [
        "null handle",
        "zero return code",
        "zero gun box",
        "negative gun box",
        "zero part box",
        "negative part box",
        "model never loads",
        "bad pointer",
        "world add fails",
        "free fails",
    ] {
        assert!(
            host.seen_faults.contains(needed),
            "fuzz seed 0x{seed:016X} did not reach fault {needed}"
        );
    }
    // Heal the host, unequip once, then shut down: every tracked object must
    // be freed exactly once.
    host.chaos = None;
    host.no_free = false;
    host.spawn_fault = SpawnFault::Healthy;
    settings::set_spawn_parts(true);
    settings::set_attachments(true);
    settings::set_sounds(true);
    host.equipped = None;
    host.events.push_back(EVENT_WEAPON_CHANGED);
    host.time_ms = host.time_ms.wrapping_add(1000);
    runtime.tick(&mut host);
    assert!(
        host.live_objects.is_empty(),
        "fuzz seed 0x{seed:016X} leaked tracked objects after unequip: {:?}",
        host.live_objects
    );
    runtime.shutdown(&mut host);
    assert!(
        host.live_objects.is_empty(),
        "fuzz seed 0x{seed:016X} leaked tracked objects after shutdown: {:?}",
        host.live_objects
    );
    assert_clean_frees(&host, &format!("fuzz seed 0x{seed:016X}"));
    println!(
        "robustness fuzz seed: 0x{seed:016X} ticks: {ticks} elapsed: {:.2}s log bytes: {} dropped: {}",
        elapsed.as_secs_f64(),
        host.log_bytes,
        host.dropped_logs
    );
}

fn make_soak_package(root: &Path) {
    make_package(root);
    let layout = [
        ("muzzle", "muzzle.suppressor", 6usize),
        ("barrel", "barrel.long", 6),
        ("optic", "optic.scope4x", 6),
        ("underbarrel", "underbarrel.laser", 6),
        ("magazine", "magazine.extended", 6),
        ("stock", "stock.heavy", 6),
        ("ammo", "ammo.ap", 6),
        ("charm", "charm.dogtag", 6),
        ("paint", "paint.olive", 5),
    ];
    let mut config = String::from("family = \"rifle\"\nrounds = 30\n[items]\n");
    let mut table = String::from("[models]\n");
    let names = &model_key::GAME_MODEL_NAMES;
    let mut name_index = 0usize;
    for (slot, item, count) in layout {
        config.push_str(&format!("{slot} = \"{item}\"\n"));
        let mut pieces = Vec::new();
        for _ in 0..count {
            let name = names[name_index % names.len()];
            name_index += 1;
            pieces.push(format!("{{ model = \"{name}\" }}"));
        }
        table.push_str(&format!("\"{item}\" = [{}]\n", pieces.join(", ")));
    }
    fs::write(root.join("config.toml"), config).unwrap();
    fs::write(root.join("config-attachment-models.toml"), table).unwrap();
}

#[test]
fn soak_53_parts_spawn_free_cycles_are_zero_tracked_and_allocation_free() {
    let _guard = lock_settings();
    let temp = TempRoot::new("soak");
    make_soak_package(temp.path());
    let mut host = TestHost::normal(WeaponState::stock(7, 30));
    seed_bounds(&mut host);
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    assert_eq!(
        host.live_objects.len(),
        53,
        "soak setup spawned {} models: {}",
        host.live_objects.len(),
        host.log_text()
    );
    runtime.tick(&mut host); // warm the one-time sync/log state

    let cycles = 100usize;
    let mut steady_allocations = 0usize;
    for cycle in 0..cycles {
        start_alloc_count();
        runtime.tick(&mut host);
        steady_allocations += stop_alloc_count();
        assert_eq!(
            host.live_objects.len(),
            53,
            "cycle {cycle}: steady state lost tracked objects"
        );

        // Unequip: every one of the 53 objects is freed.
        host.equipped = None;
        host.events.push_back(EVENT_WEAPON_CHANGED);
        runtime.tick(&mut host);
        assert!(
            host.live_objects.is_empty(),
            "cycle {cycle}: unequip left {} tracked objects",
            host.live_objects.len()
        );
        assert_clean_frees(&host, &format!("soak cycle {cycle} unequip"));

        // Re-equip: exactly 53 new objects spawn.
        host.equipped = Some(WeaponState::stock(7, 30));
        host.events.push_back(EVENT_WEAPON_CHANGED);
        runtime.tick(&mut host);
        runtime.tick(&mut host); // warm the per-swap sync state
        assert_eq!(host.live_objects.len(), 53, "cycle {cycle}: re-equip count");
    }
    assert_eq!(
        steady_allocations, 0,
        "steady-state soak ticks allocated {steady_allocations} time(s) over {cycles} cycles"
    );

    runtime.shutdown(&mut host);
    assert!(
        host.live_objects.is_empty(),
        "shutdown left tracked objects"
    );
    assert_clean_frees(&host, "soak shutdown");
    let logs = host.log_text();
    let total = 53 * (cycles + 1);
    assert!(
        logs.contains(&format!(
            "objects: spawned {total}, freed {total}, live 0 at shutdown"
        )),
        "{logs}"
    );
}

#[test]
fn parts_changed_while_tick_runs_are_reloaded_without_double_free() {
    let _guard = lock_settings();
    let temp = TempRoot::new("parts-mid-tick");
    make_composite_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        config_with(&[("muzzle", "muzzle.suppressor")]),
    )
    .unwrap();
    let mut host = TestHost::normal(WeaponState::stock(7, 30));
    seed_bounds(&mut host);
    host.config_path = Some(temp.path().join("config.toml"));
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    let old_objects: BTreeSet<usize> = host.live_objects.iter().copied().collect();
    assert!(!old_objects.is_empty());

    // A host callback rewrites config.toml while the next tick is spawning.
    let new_config = config_with(&[("muzzle", "muzzle.compensator")]);
    host.mid_tick_spawn = Some(MidTickSpawn::RewriteConfig(new_config));
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    for object in &old_objects {
        assert!(host.freed_counts.contains_key(object));
    }
    let mark = host.logs.len();
    host.set_key(DEFAULT_KEYS[2], true);
    runtime.tick(&mut host);
    host.set_key(DEFAULT_KEYS[2], false);
    runtime.tick(&mut host);
    let logs = host.logs_after(mark);
    assert!(
        logs.contains("attachment set") || logs.contains("reload: loadout"),
        "{logs}"
    );
    assert!(!host.live_objects.is_empty());
    assert_clean_frees(&host, "parts changed mid-tick");
    let new_key = model_key::model_key64("w_at_pi_muzzle_01");
    assert!(
        host.spawned.iter().any(|(_, key, _)| *key == new_key),
        "new part model was not spawned after reload"
    );
    runtime.shutdown(&mut host);
    assert!(host.live_objects.is_empty());
    assert_clean_frees(&host, "parts changed mid-tick shutdown");
}

#[test]
fn config_reloaded_mid_tick_applies_new_parts_without_double_free() {
    let _guard = lock_settings();
    let temp = TempRoot::new("reload-mid-tick");
    make_composite_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        config_with(&[("muzzle", "muzzle.suppressor")]),
    )
    .unwrap();
    let mut host = TestHost::normal(WeaponState::stock(7, 30));
    seed_bounds(&mut host);
    host.config_path = Some(temp.path().join("config.toml"));
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    assert!(!host.live_objects.is_empty());

    // The reload logs its key line, the host writes a new config at that exact
    // point, and the same reload finishes by reading the new loadout.
    host.mid_reload_rewrite = Some(config_with(&[("muzzle", "muzzle.oilcan")]));
    host.set_key(DEFAULT_KEYS[2], true);
    runtime.tick(&mut host);
    host.set_key(DEFAULT_KEYS[2], false);
    runtime.tick(&mut host);
    let new_key = model_key::model_key64("w_at_pi_suppressor_02");
    assert!(
        host.spawned.iter().any(|(_, key, _)| *key == new_key),
        "mid-tick reload did not apply the new config: {}",
        host.log_text()
    );
    assert!(!host.live_objects.is_empty());
    assert_clean_frees(&host, "reload mid-tick");
    runtime.shutdown(&mut host);
    assert!(host.live_objects.is_empty());
    assert_clean_frees(&host, "reload mid-tick shutdown");
}

#[test]
fn editor_stage_and_remove_between_ticks_do_not_double_free() {
    let _guard = lock_settings();
    let temp = TempRoot::new("editor-between-ticks");
    make_composite_package(temp.path());
    fs::write(
        temp.path().join("config.toml"),
        config_with(&[("muzzle", "muzzle.suppressor")]),
    )
    .unwrap();
    let mut host = TestHost::normal(WeaponState::stock(7, 30));
    seed_bounds(&mut host);
    let mut api = FakeApi::default();
    settings::register(&mut api);
    let switch = |key: &str| {
        api.switches
            .iter()
            .find(|entry| entry.key == key)
            .unwrap()
            .set
    };
    let next_slot = switch(settings::KEY_EDITOR_NEXT_SLOT);
    let next_part = switch(settings::KEY_EDITOR_NEXT_PART);
    let stage = switch(settings::KEY_EDITOR_STAGE_PART);
    let remove = switch(settings::KEY_EDITOR_REMOVE_PART);
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    let session = runtime.build_editor_session(&mut host).unwrap();
    runtime.editor_fallback = Some(session);

    // Between ticks, select barrel and stage barrel.long.
    next_slot(true);
    runtime.tick(&mut host);
    next_part(true);
    runtime.tick(&mut host);
    stage(true);
    runtime.tick(&mut host);
    assert!(host.log_text().contains("Saved barrel = barrel.long"));
    let spawned_with_barrel = host.live_objects.len();
    assert!(spawned_with_barrel > 0);
    assert_clean_frees(&host, "editor staged");

    // Next tick removes barrel from config and frees only its objects.
    remove(true);
    runtime.tick(&mut host);
    assert!(host.log_text().contains("Removed barrel from config.toml"));
    assert!(host.live_objects.len() < spawned_with_barrel);
    assert_clean_frees(&host, "editor removed");
    runtime.shutdown(&mut host);
    assert!(host.live_objects.is_empty());
    assert_clean_frees(&host, "editor shutdown");
}

#[test]
fn game_pause_and_unpause_keeps_objects_and_does_not_double_free() {
    let _guard = lock_settings();
    let temp = TempRoot::new("pause");
    make_composite_package(temp.path());
    let mut host = TestHost::normal(WeaponState::stock(7, 30));
    seed_bounds(&mut host);
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    let paused_objects = host.live_objects.len();
    assert!(paused_objects > 0);

    host.paused = true;
    for _ in 0..100 {
        host.time_ms += 16;
        runtime.tick(&mut host);
    }
    assert_eq!(
        host.live_objects.len(),
        paused_objects,
        "pause changed tracked object count"
    );
    assert!(
        host.log_text()
            .contains("failed (code 0); game keeps running"),
        "{}",
        host.log_text()
    );
    assert_clean_frees(&host, "paused");

    host.paused = false;
    host.attach_pose = Some(test_pose([0.5, 0.0, 0.0]));
    host.events.push_back(EVENT_WEAPON_CHANGED);
    host.time_ms += 16;
    runtime.tick(&mut host);
    assert_eq!(
        host.live_objects.len(),
        paused_objects,
        "unpause duplicated or lost objects"
    );
    assert_clean_frees(&host, "unpaused");
    host.equipped = None;
    host.events.push_back(EVENT_WEAPON_CHANGED);
    runtime.tick(&mut host);
    assert!(host.live_objects.is_empty());
    runtime.shutdown(&mut host);
    assert_clean_frees(&host, "pause shutdown");
}
