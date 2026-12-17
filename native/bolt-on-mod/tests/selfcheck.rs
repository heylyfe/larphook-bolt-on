// SPDX-License-Identifier: GPL-3.0-or-later
//! Self-check tests without the game: the 58-part walk, failed parts that do
//! not stop the run, summary counts, loadout restore, the stop switch, the
//! second-run guard, the time cap and a stock gun with no attachments.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use bolt_on_mod::config::DEFAULT_KEYS;
use bolt_on_mod::glb::GunModel;
use bolt_on_mod::host::{AttachError, GunPose, Host, LogLevel, ModelSwap, SoundChannel};
use bolt_on_mod::model_key::{self, NamedModel};
use bolt_on_mod::selfcheck;
use bolt_on_mod::settings;
use bolt_on_mod::shape::GunBounds;
use bolt_on_mod::weapon::WeaponState;
use bolt_on_mod::{make_runtime, runtime::Runtime};

static COUNTER: AtomicUsize = AtomicUsize::new(0);
static SETTINGS_LOCK: Mutex<()> = Mutex::new(());

fn lock_settings() -> std::sync::MutexGuard<'static, ()> {
    let guard = SETTINGS_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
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
            "bolt-on-selfcheck-test-{}-{}-{}",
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

fn make_package(root: &Path, config: &str) {
    fs::create_dir_all(root.join("assets/sounds/base")).unwrap();
    for name in ["shot.wav", "reload.wav"] {
        fs::copy(
            repo_root().join("assets/sounds/base").join(name),
            root.join("assets/sounds/base").join(name),
        )
        .unwrap();
    }
    fs::copy(
        repo_root().join("config-attachment-models.toml"),
        root.join("config-attachment-models.toml"),
    )
    .unwrap();
    fs::write(root.join("config.toml"), config).unwrap();
}

const LOADOUT_CONFIG: &str = "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\noptic = \"optic.reddot\"\n";
const STOCK_CONFIG: &str = "family = \"rifle\"\nrounds = 30\n[items]\n";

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
        ("bipod", [0.17, -0.062, 0.0]),
        ("bayonet", [0.38, -0.062, 0.0]),
        ("flashlight", [0.25, -0.062, 0.0]),
        ("grenade_launcher", [0.28, -0.062, 0.0]),
    ] {
        nodes.insert(
            slot.to_string(),
            bolt_on_mod::glb::AttachmentNode {
                translation,
                ..Default::default()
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

fn test_gun_pose() -> GunPose {
    GunPose {
        right: [1.0, 0.0, 0.0],
        forward: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, 1.0],
        position: [0.5, 0.0, 0.0],
        scale: [1.0, 1.0, 1.0],
    }
}

struct FakeHost {
    equipped: Option<WeaponState>,
    family: Option<String>,
    gun_name: Option<String>,
    gun_key: Option<u64>,
    gun_model: Option<GunModel>,
    named_models: Vec<NamedModel>,
    part_bounds: BTreeMap<u64, GunBounds>,
    logs: Vec<(LogLevel, String)>,
    writes: Vec<WeaponState>,
    restores: Vec<u32>,
    models: Vec<(u32, ModelSwap)>,
    sounds: Vec<(PathBuf, SoundChannel, f32)>,
    spawned: Vec<(String, u64, usize, GunPose)>,
    updated: Vec<(usize, GunPose)>,
    freed: Vec<usize>,
    poses: BTreeMap<usize, GunPose>,
    next_part: usize,
    now_ms: u64,
    fail_spawn_key: Option<u64>,
    keys: BTreeMap<u32, bool>,
}

impl FakeHost {
    fn normal(root: &Path) -> Self {
        let catalog = model_key::game_model_catalog();
        let bounds = GunBounds {
            min: [-0.05, -0.02, -0.02],
            max: [0.05, 0.02, 0.02],
        };
        let mut part_bounds = BTreeMap::new();
        for model in &catalog {
            part_bounds.insert(model.key, bounds);
        }
        let (table, _) = model_key::load_attachment_model_table(Some(root));
        for raw in table.values() {
            let specs = model_key::parse_recipe_row(raw)
                .unwrap_or_else(|why| panic!("shipped table row {raw}: {why}"));
            for spec in specs {
                let model = catalog
                    .iter()
                    .find(|model| model.name.eq_ignore_ascii_case(spec.model.trim()))
                    .unwrap_or_else(|| panic!("shipped table model {} not in catalog", spec.model));
                part_bounds.insert(model.key, bounds);
            }
        }
        Self {
            equipped: Some(WeaponState::stock(7, 30)),
            family: Some("rifle".to_string()),
            gun_name: Some("Duke 556".to_string()),
            gun_key: Some(0x1234_5678_9ABC_DEF0),
            gun_model: Some(test_gun_model()),
            named_models: catalog,
            part_bounds,
            logs: Vec::new(),
            writes: Vec::new(),
            restores: Vec::new(),
            models: Vec::new(),
            sounds: Vec::new(),
            spawned: Vec::new(),
            updated: Vec::new(),
            freed: Vec::new(),
            poses: BTreeMap::new(),
            next_part: 0x1_0000,
            now_ms: 1_000,
            fail_spawn_key: None,
            keys: BTreeMap::new(),
        }
    }

    fn log_text(&self) -> String {
        self.logs
            .iter()
            .map(|(_, message)| message.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl Host for FakeHost {
    fn log(&mut self, level: LogLevel, message: &str) {
        self.logs.push((level, message.to_string()));
    }

    fn has_weapon_hook(&self) -> bool {
        true
    }

    fn has_sound_hook(&self) -> bool {
        true
    }

    fn has_model_hook(&self) -> bool {
        true
    }

    fn has_event_hook(&self) -> bool {
        true
    }

    fn weapon_read(&mut self) -> Result<Option<WeaponState>, i32> {
        Ok(self.equipped)
    }

    fn weapon_write(&mut self, state: &WeaponState) -> Result<(), i32> {
        self.writes.push(*state);
        Ok(())
    }

    fn weapon_restore(&mut self, weapon_id: u32) -> Result<(), i32> {
        self.restores.push(weapon_id);
        Ok(())
    }

    fn sound_play(&mut self, path: &Path, channel: SoundChannel, volume: f32) -> Result<(), i32> {
        self.sounds.push((path.to_path_buf(), channel, volume));
        Ok(())
    }

    fn gun_model(&mut self, _weapon_id: u32) -> Option<GunModel> {
        self.gun_model.clone()
    }

    fn model_swap(&mut self, weapon_id: u32, model: &ModelSwap) -> Result<(), i32> {
        self.models.push((weapon_id, model.clone()));
        Ok(())
    }

    fn poll_events(&mut self) -> u32 {
        0
    }

    fn key_down(&mut self, vk: u32) -> bool {
        *self.keys.get(&vk).unwrap_or(&false)
    }

    fn weapon_family(&mut self) -> Option<String> {
        self.family.clone()
    }

    fn gun_name(&mut self, _weapon_id: u32) -> Option<String> {
        self.gun_name.clone()
    }

    fn gun_pose(&mut self, _slot: &str) -> Result<GunPose, AttachError> {
        Ok(test_gun_pose())
    }

    fn gun_model_key(&mut self, _weapon_id: u32) -> Option<u64> {
        self.gun_key
    }

    fn named_models(&mut self) -> Vec<NamedModel> {
        self.named_models.clone()
    }

    fn part_model_bounds(&mut self, model_key: u64) -> Option<GunBounds> {
        self.part_bounds.get(&model_key).copied()
    }

    fn lookup_model_box(
        &mut self,
        model_key: u64,
    ) -> Option<bolt_on_mod::host::ModelBoxLookup> {
        let bounds = self.part_bounds.get(&model_key).copied()?;
        Some(bolt_on_mod::host::ModelBoxLookup {
            model_index: (model_key & 0xFFFF) as u32,
            handle: 0x7FF6_0000_0000 | (model_key & 0xFFF),
            bounds: Some(bounds),
        })
    }

    fn attach_spawn(
        &mut self,
        slot: &str,
        model_key: u64,
        pose: &GunPose,
    ) -> Result<usize, AttachError> {
        if self.fail_spawn_key == Some(model_key) {
            return Err(AttachError::Code(42));
        }
        let object = self.next_part;
        self.next_part += 1;
        self.spawned
            .push((slot.to_string(), model_key, object, *pose));
        self.poses.insert(object, *pose);
        Ok(object)
    }

    fn attach_update(&mut self, object: usize, pose: &GunPose) -> Result<(), AttachError> {
        self.updated.push((object, *pose));
        self.poses.insert(object, *pose);
        Ok(())
    }

    fn attach_free(&mut self, object: usize) -> Result<(), AttachError> {
        self.poses.remove(&object);
        self.freed.push(object);
        Ok(())
    }

    fn attach_pose(&mut self, object: usize) -> Option<GunPose> {
        self.poses.get(&object).copied()
    }

    fn now_ms(&mut self) -> u64 {
        self.now_ms
    }

    fn game_build(&mut self) -> String {
        "LarpCity selfcheck test build 9.9.9".to_string()
    }
}

fn log_file(root: &Path) -> PathBuf {
    root.join("logs").join("bolt-on-selfcheck.log")
}

fn read_log(root: &Path) -> String {
    fs::read_to_string(log_file(root)).unwrap_or_default()
}

fn start_and_finish(runtime: &mut Runtime, host: &mut FakeHost, root: &Path) {
    settings::request_selfcheck();
    runtime.tick(host);
    for _ in 0..200 {
        host.now_ms += 250;
        runtime.tick(host);
        let log = read_log(root);
        if log.contains("test objects left:") {
            break;
        }
    }
    let log = read_log(root);
    assert!(
        log.contains("test objects left:"),
        "self-check did not finish:\n{log}"
    );
}

fn part_result_lines(log: &str) -> Vec<&str> {
    log.lines()
        .filter(|line| {
            line.starts_with("part ") && (line.contains(": PASS") || line.contains(": FAIL"))
        })
        .collect()
}

#[test]
fn selfcheck_list_covers_all_57_non_stock_parts() {
    let parts = selfcheck::parts();
    assert_eq!(parts.len(), 58);
    assert_eq!(selfcheck::MAX_PARTS, 58);
    let mut ids: Vec<&str> = parts.iter().map(|part| part.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 58);
    for part in &parts {
        assert!(!part.id.ends_with(".none"));
        assert!(!part.id.ends_with(".standard"));
        assert!(!part.id.ends_with(".irons"));
        assert!(!part.slot.is_empty());
    }
}

#[test]
fn selfcheck_log_path_for_installed_layout_is_larp_logs() {
    let temp = TempRoot::new("path");
    let root = temp.path().join("mods").join("BoltOn");
    let path = selfcheck::log_path(Some(&root));
    assert_eq!(path, temp.path().join("logs").join("bolt-on-selfcheck.log"));
}

#[test]
fn selfcheck_walks_all_57_parts_and_restores_loadout() {
    let _guard = lock_settings();
    let temp = TempRoot::new("walk");
    make_package(temp.path(), LOADOUT_CONFIG);
    let mut host = FakeHost::normal(temp.path());
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.writes.len(), 1);
    let initial_write = host.writes[0];
    assert_eq!(host.models.len(), 1);
    let initial_spawned = host.spawned.len();
    assert_eq!(initial_spawned, 2);
    let initial_objects: Vec<usize> = host
        .spawned
        .iter()
        .map(|(_, _, object, _)| *object)
        .collect();

    start_and_finish(&mut runtime, &mut host, temp.path());

    let log = read_log(temp.path());
    assert!(log.contains("Bolt-On self-check"), "{log}");
    assert!(
        log.contains("game build: LarpCity selfcheck test build 9.9.9"),
        "{log}"
    );
    assert!(
        log.contains(&format!("mod version: {}", env!("CARGO_PKG_VERSION"))),
        "{log}"
    );
    assert!(
        log.contains("held gun: Duke 556 (weapon id 7) family rifle model key 0x123456789ABCDEF0"),
        "{log}"
    );
    assert!(log.contains("box from LookupModelByKey:"), "{log}");
    assert!(log.contains("fit: scale ["), "{log}");
    assert!(log.contains("rotation ["), "{log}");
    assert!(log.contains("position ["), "{log}");
    assert!(log.contains("spawn: object 0x"), "{log}");
    assert!(log.contains("exists=yes in_world=yes"), "{log}");
    assert!(log.contains("final world position:"), "{log}");
    assert!(
        log.contains("recipe model 1/3: PASS name w_at_sr_suppressor_02 key 0x"),
        "{log}"
    );
    assert!(
        log.contains("recipe model 3/3: PASS") && log.contains("local offset ["),
        "{log}"
    );
    assert!(
        log.contains("gun with no attachments: 0 extra attachment object(s)"),
        "{log}"
    );
    assert!(
        log.contains("sound: attached-gun shot call made case="),
        "{log}"
    );
    assert!(log.contains("stock sound path unchanged"), "{log}");
    assert!(log.contains("relative offset:"), "{log}");
    assert!(log.contains("shot coordinate check:"), "{log}");
    assert!(log.contains("held gun model: untouched"), "{log}");
    assert!(
        log.contains("summary: 58 of 58 parts spawned, 101 of 101 recipe models spawned, 0 errors"),
        "{log}"
    );
    assert!(log.contains("failures: none"), "{log}");
    assert!(
        log.contains("test objects left: 0; loadout restored: yes"),
        "{log}"
    );

    let part_lines = part_result_lines(&log);
    assert_eq!(part_lines.len(), 58, "{log}");
    for part in selfcheck::parts() {
        let expected = format!("{} {}: PASS model ", part.slot, part.id);
        let matches: Vec<&&str> = part_lines
            .iter()
            .filter(|line| line.contains(&expected))
            .collect();
        assert_eq!(matches.len(), 1, "missing result for {} {}:\n{log}", part.slot, part.id);
        assert!(
            matches[0].contains(" final scale ["),
            "result line has no final scale for {} {}: {}",
            part.slot,
            part.id,
            matches[0]
        );
    }
    assert_eq!(log.matches("result: PASS").count(), 4);
    assert!(!log.contains("result: FAIL"), "{log}");

    // The probe shot call is the only mod sound call; it uses an existing file.
    assert_eq!(host.sounds.len(), 1);
    assert_eq!(host.sounds[0].1, SoundChannel::Shot);
    assert!(host.sounds[0].0.is_file(), "{:?}", host.sounds[0].0);

    // Held gun's own model was not swapped during the walk: one model swap for
    // the normal start loadout, one when the saved loadout is restored.
    assert_eq!(host.models.len(), 2);
    assert_eq!(host.models[0], host.models[1]);

    // The saved loadout is back exactly, with two normal part objects.
    assert_eq!(host.writes.len(), 2);
    assert_eq!(host.writes[1], initial_write);
    assert_eq!(host.writes[1].slot_text(0), "muzzle.suppressor");
    assert_eq!(host.writes[1].slot_text(2), "optic.reddot");
    assert_eq!(host.spawned.len(), initial_spawned + 1 + 101 + 2);
    let restored: Vec<&(String, u64, usize, GunPose)> = host.spawned.iter().rev().take(2).collect();
    assert_eq!(restored[0].0, "optic");
    assert_eq!(restored[1].0, "muzzle");
    for (_, _, object, _) in &restored {
        assert!(!host.freed.contains(object), "restored part was freed");
        assert!(host.poses.contains_key(object), "restored part has no pose");
    }
    assert_eq!(host.poses.len(), 2, "only restored normal parts remain");
    for object in initial_objects {
        assert!(host.freed.contains(&object));
    }
    assert!(host.restores.contains(&7));
    // Self-check detail blocks stay in their own file, not in bolt-on.log.
    assert!(!host.log_text().contains("summary: 58 of 58"));
    assert!(!host.log_text().contains("part 1/58"));
}

#[test]
fn selfcheck_records_failed_part_and_continues() {
    let _guard = lock_settings();
    let temp = TempRoot::new("failure");
    make_package(temp.path(), LOADOUT_CONFIG);
    let mut host = FakeHost::normal(temp.path());
    // barrel.long uses w_at_sr_suppressor_02 only; its spawn fails.
    let failed_key = model_key::model_key64("w_at_sr_suppressor_02");
    host.fail_spawn_key = Some(failed_key);
    // optic.micro uses w_at_optic_dot_03 only; remove its model box.
    let missing_key = model_key::model_key64("w_at_optic_dot_03");
    host.part_bounds.remove(&missing_key);
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    let initial_write = host.writes[0];

    start_and_finish(&mut runtime, &mut host, temp.path());

    let log = read_log(temp.path());
    assert!(
        log.contains("summary: 56 of 58 parts spawned, 97 of 101 recipe models spawned, 2 errors"),
        "{log}"
    );
    assert!(
        log.contains("barrel barrel.long: spawn failed: code 42"),
        "{log}"
    );
    assert!(
        log.contains("optic optic.micro: LookupModelByKey 0x")
            || log.contains("optic optic.micro: LookupModelByKey "),
        "{log}"
    );
    assert!(
        log.contains("recipe model 1/3: FAIL: spawn failed: code 42 name w_at_sr_suppressor_02"),
        "{log}"
    );
    assert!(
        log.contains("recipe model 3/3: FAIL: not spawned: earlier recipe model failed"),
        "{log}"
    );
    assert!(
        log.contains("recipe model 1/1: FAIL: LookupModelByKey 0x") ,
        "{log}"
    );
    assert!(
        log.contains("part 7/58 barrel barrel.long: FAIL: spawn failed: code 42"),
        "{log}"
    );
    assert!(
        log.contains("part 20/58 optic optic.micro: FAIL: LookupModelByKey"),
        "{log}"
    );
    let part_lines = part_result_lines(&log);
    assert_eq!(part_lines.len(), 58, "{log}");
    assert_eq!(
        part_lines
            .iter()
            .filter(|line| line.contains(": PASS model "))
            .count(),
        56
    );
    assert_eq!(
        part_lines
            .iter()
            .filter(|line| line.contains(": FAIL"))
            .count(),
        2
    );
    // A failure in the middle did not stop later parts.
    assert!(
        part_lines
            .last()
            .unwrap()
            .contains("grenade_launcher grenade_launcher.m203: PASS model "),
        "{log}"
    );
    assert!(log.contains("failures:"), "{log}");
    assert!(
        log.contains("test objects left: 0; loadout restored: yes"),
        "{log}"
    );
    assert_eq!(host.writes.len(), 2);
    assert_eq!(host.writes[1], initial_write);
    assert_eq!(host.poses.len(), 2);
}

#[test]
fn selfcheck_guard_stop_switch_and_stock_restore() {
    let _guard = lock_settings();
    let temp = TempRoot::new("guard");
    make_package(temp.path(), LOADOUT_CONFIG);
    let mut host = FakeHost::normal(temp.path());
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    let initial_write = host.writes[0];

    // Start with the F5 keybind, not the Mod Settings switch.
    let key = DEFAULT_KEYS[3];
    host.keys.insert(key, true);
    runtime.tick(&mut host);
    assert!(read_log(temp.path()).contains("Bolt-On self-check"));
    host.keys.insert(key, false);
    runtime.tick(&mut host);

    // Let a few steps run, then try to start a second run.
    for _ in 0..6 {
        host.now_ms += 250;
        runtime.tick(&mut host);
    }
    settings::request_selfcheck();
    host.now_ms += 250;
    runtime.tick(&mut host);
    let running_log = read_log(temp.path());
    assert!(
        running_log.contains("start request ignored: self-check already running"),
        "{running_log}"
    );
    assert_eq!(running_log.matches("Bolt-On self-check").count(), 1);
    assert!(!running_log.contains("test objects left:"));

    // The stop switch ends the run safely and restores the loadout.
    settings::request_selfcheck_stop();
    host.now_ms += 250;
    runtime.tick(&mut host);
    let stopped = read_log(temp.path());
    assert!(
        stopped.contains("self-check ended early: stop switch"),
        "{stopped}"
    );
    assert!(
        stopped.contains("summary: stopped (stop switch):"),
        "{stopped}"
    );
    assert!(
        stopped.contains("test objects left: 0; loadout restored: yes"),
        "{stopped}"
    );
    assert!(part_result_lines(&stopped).len() < 58, "{stopped}");
    assert_eq!(host.writes.len(), 2);
    assert_eq!(host.writes[1], initial_write);
    assert_eq!(host.poses.len(), 2, "only the restored normal parts remain");
    let freed_count = host.freed.len();
    assert!(freed_count >= 3, "probe and normal parts were freed");
}

#[test]
fn selfcheck_f8_toggle_cancels_run_and_frees_objects() {
    let _guard = lock_settings();
    let temp = TempRoot::new("f8-stop");
    make_package(temp.path(), LOADOUT_CONFIG);
    let mut host = FakeHost::normal(temp.path());
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    settings::request_selfcheck();
    runtime.tick(&mut host);
    for _ in 0..6 {
        host.now_ms += 250;
        runtime.tick(&mut host);
    }
    let before = read_log(temp.path());
    assert!(!before.contains("test objects left:"), "{before}");

    host.keys.insert(0x77, true);
    runtime.tick(&mut host);
    host.keys.insert(0x77, false);
    runtime.tick(&mut host);
    let stopped = read_log(temp.path());
    assert!(
        stopped.contains("self-check ended early: F8 mod toggle"),
        "{stopped}"
    );
    assert!(
        stopped.contains("summary: stopped (F8 mod toggle):"),
        "{stopped}"
    );
    assert!(
        stopped.contains("test objects left: 0; loadout restored: yes"),
        "{stopped}"
    );
    assert!(
        host.spawned
            .iter()
            .all(|(_, _, object, _)| host.freed.contains(object)),
        "active objects remain after F8 stopped self-check"
    );
    assert!(host.log_text().contains("mod disabled by F8"));

    // Turning the mod back on must not resume the cancelled self-check.
    host.keys.insert(0x77, true);
    runtime.tick(&mut host);
    host.keys.insert(0x77, false);
    runtime.tick(&mut host);
    for _ in 0..4 {
        host.now_ms += 250;
        runtime.tick(&mut host);
    }
    assert_eq!(read_log(temp.path()), stopped);
}

#[test]
fn selfcheck_time_cap_ends_safely() {
    let _guard = lock_settings();
    let temp = TempRoot::new("timecap");
    make_package(temp.path(), LOADOUT_CONFIG);
    let mut host = FakeHost::normal(temp.path());
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    let initial_write = host.writes[0];
    settings::request_selfcheck();
    runtime.tick(&mut host);
    host.now_ms += selfcheck::MAX_TIME_MS + 1;
    runtime.tick(&mut host);
    let log = read_log(temp.path());
    assert!(
        log.contains("self-check ended early: time cap 120000 ms reached"),
        "{log}"
    );
    assert!(log.contains("- time cap 120000 ms reached"), "{log}");
    assert!(
        log.contains("summary: stopped (time cap 120000 ms reached): 0 of 58 parts spawned, 0 of 101 recipe models spawned"),
        "{log}"
    );
    assert!(
        log.contains("test objects left: 0; loadout restored: yes"),
        "{log}"
    );
    assert_eq!(host.writes.len(), 2);
    assert_eq!(host.writes[1], initial_write);
    assert_eq!(host.poses.len(), 2);
}

#[test]
fn selfcheck_stock_gun_has_no_extra_parts_and_keeps_stock_state() {
    let _guard = lock_settings();
    let temp = TempRoot::new("stock");
    make_package(temp.path(), STOCK_CONFIG);
    let mut host = FakeHost::normal(temp.path());
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    assert_eq!(host.writes.len(), 1);
    assert_eq!(host.spawned.len(), 0, "stock gun spawns no parts");
    assert_eq!(host.models.len(), 1);
    let stock_write = host.writes[0];
    assert_eq!(stock_write.slot_text(0), "");
    assert!((stock_write.stats[0] - 100.0).abs() < 0.001);

    start_and_finish(&mut runtime, &mut host, temp.path());

    let log = read_log(temp.path());
    assert!(
        log.contains("summary: 58 of 58 parts spawned, 101 of 101 recipe models spawned, 0 errors"),
        "{log}"
    );
    assert!(
        log.contains("gun with no attachments: 0 extra attachment object(s)"),
        "{log}"
    );
    assert_eq!(
        host.spawned.len(),
        102,
        "only the basic probe and 101 walk recipe models were spawned"
    );
    assert!(
        host.poses.is_empty(),
        "no test object remains after restore"
    );
    assert_eq!(host.writes.len(), 2);
    assert_eq!(host.writes[1], stock_write);
    assert_eq!(host.models.len(), 2);
    // The only sound call is the self-check's one attached-gun probe call.
    assert_eq!(host.sounds.len(), 1);
}

#[test]
fn selfcheck_blocked_log_path_warns_and_keeps_running() {
    let _guard = lock_settings();
    let temp = TempRoot::new("blocked-log");
    make_package(temp.path(), LOADOUT_CONFIG);
    let blocked = log_file(temp.path());
    fs::create_dir_all(&blocked).unwrap();
    let mut host = FakeHost::normal(temp.path());
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    settings::request_selfcheck();
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(
        log.contains("self-check: cannot open log file"),
        "{log}"
    );
    assert!(
        !host.log_text().contains("self-check: ok"),
        "blocked self-check log reported ok: {log}"
    );
    host.now_ms += 250;
    runtime.tick(&mut host);
    runtime.shutdown(&mut host);
}

#[test]
fn selfcheck_skips_non_fitting_parts_and_handles_unsupported_family() {
    let _guard = lock_settings();
    let temp = TempRoot::new("fit-pistol");
    make_package(temp.path(), STOCK_CONFIG);
    let mut host = FakeHost::normal(temp.path());
    host.family = Some("pistol".to_string());
    host.gun_name = Some("Test pistol".to_string());
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);
    start_and_finish(&mut runtime, &mut host, temp.path());
    let log = read_log(temp.path());
    assert!(
        log.contains("summary: 38 of 38 parts spawned, 0 of 0 recipe models spawned") || log.contains("38 of 38 parts"),
        "{log}"
    );
    let lines = part_result_lines(&log);
    assert_eq!(lines.len(), 38, "{log}");
    for part in lines {
        assert!(
            !part.contains(" barrel ") && !part.contains(" stock ") && !part.contains(" bipod "),
            "non-fitting part walked: {part}"
        );
        assert!(
            !part.contains(" bayonet ") && !part.contains(" laser "),
            "non-fitting part walked: {part}"
        );
        assert!(
            !part.contains(" underbarrel ") && !part.contains(" grenade_launcher "),
            "non-fitting part walked: {part}"
        );
    }
    assert!(log.contains("test objects left: 0; loadout restored: yes"), "{log}");
    runtime.shutdown(&mut host);

    // An unknown or unsupported family has no fitting parts; the run ends
    // cleanly with zero parts and does not panic.
    let temp2 = TempRoot::new("fit-unsupported");
    make_package(temp2.path(), STOCK_CONFIG);
    let mut host2 = FakeHost::normal(temp2.path());
    host2.family = Some("unknown-family".to_string());
    host2.gun_name = Some("Test odd gun".to_string());
    let mut runtime2 = make_runtime(Some(temp2.path().to_path_buf()), None, &mut host2);
    runtime2.tick(&mut host2);
    start_and_finish(&mut runtime2, &mut host2, temp2.path());
    let log2 = read_log(temp2.path());
    assert!(log2.contains("0 of 0 parts"), "{log2}");
    assert_eq!(part_result_lines(&log2).len(), 0, "{log2}");
    assert!(!log2.contains("result: FAIL"), "{log2}");
    runtime2.shutdown(&mut host2);
}
