// SPDX-License-Identifier: GPL-3.0-or-later
//! Fake-host tests for game-model attachments: startup catalog filtering,
//! name matching, editable model table, bone placement/scale and fallback.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use bolt_on_mod::attach;
use bolt_on_mod::glb::{AttachmentNode, GunModel};
use bolt_on_mod::host::{AttachError, GunPose, Host, LogLevel, ModelSwap, SoundChannel};
use bolt_on_mod::model_key::{self, NamedModel};
use bolt_on_mod::settings;
use bolt_on_mod::shape::{self, GunBounds};
use bolt_on_mod::weapon::WeaponState;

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
            "bolt-on-attach-test-{}-{}-{}",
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

fn make_package(root: &Path, table: bool) {
    fs::create_dir_all(root.join("assets/sounds/base")).unwrap();
    for name in ["shot.wav", "reload.wav"] {
        fs::copy(
            repo_root().join("assets/sounds/base").join(name),
            root.join("assets/sounds/base").join(name),
        )
        .unwrap();
    }
    fs::write(
        root.join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    if table {
        fs::copy(
            repo_root().join("config-attachment-models.toml"),
            root.join("config-attachment-models.toml"),
        )
        .unwrap();
    }
}

fn model(name: &str) -> NamedModel {
    NamedModel {
        name: name.to_string(),
        key: model_key::model_key64(name),
    }
}

fn test_gun_model(bounds: GunBounds) -> GunModel {
    let mut nodes = BTreeMap::new();
    for (slot, translation) in [
        ("muzzle", [bounds.max[0], 0.0, 0.0]),
        ("optic", [0.0, bounds.max[1], 0.0]),
        ("underbarrel", [0.0, bounds.min[1], 0.0]),
        ("magazine", [0.0, bounds.min[1], 0.0]),
        ("stock", [bounds.min[0], 0.0, 0.0]),
        ("laser", [bounds.max[0] - 0.06, bounds.min[1], 0.0]),
        ("bipod", [bounds.min[0] + (bounds.max[0] - bounds.min[0]) * 0.45, bounds.min[1], 0.0]),
        ("bayonet", [bounds.max[0] - 0.10, bounds.min[1], 0.0]),
        ("flashlight", [bounds.min[0] + (bounds.max[0] - bounds.min[0]) * 0.55, bounds.min[1], 0.0]),
        ("grenade_launcher", [bounds.min[0] + (bounds.max[0] - bounds.min[0]) * 0.65, bounds.min[1], 0.0]),
    ] {
        nodes.insert(
            slot.to_string(),
            AttachmentNode {
                translation,
                ..AttachmentNode::default()
            },
        );
    }
    GunModel { bounds, nodes }
}

fn identity_pose(position: [f32; 3]) -> GunPose {
    GunPose {
        right: [1.0, 0.0, 0.0],
        forward: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, 1.0],
        position,
        scale: [1.0, 1.0, 1.0],
    }
}

fn rotated_pose(position: [f32; 3]) -> GunPose {
    GunPose {
        right: [0.0, 1.0, 0.0],
        forward: [-1.0, 0.0, 0.0],
        up: [0.0, 0.0, 1.0],
        position,
        scale: [1.0, 1.0, 1.0],
    }
}

struct FakeHost {
    equipped: Option<WeaponState>,
    logs: Vec<(LogLevel, String)>,
    writes: Vec<WeaponState>,
    models: Vec<ModelSwap>,
    gun_model: Option<GunModel>,
    gun_key: Option<u64>,
    named_models: Vec<NamedModel>,
    part_bounds: BTreeMap<u64, GunBounds>,
    attach_pose: GunPose,
    keys_down: BTreeSet<u32>,
    spawned_parts: Vec<(String, u64, usize, GunPose)>,
    updated_parts: Vec<(usize, GunPose)>,
    freed_parts: Vec<usize>,
    next_part: usize,
}

impl FakeHost {
    fn normal(gun_bounds: GunBounds) -> Self {
        let models = vec![
            model("w_at_pi_suppressor_01"),
            model("w_at_pi_suppressor_02"),
            model("w_at_pi_muzzle_01"),
            model("w_at_optic_scope_01"),
            model("w_at_vertgrip_01"),
            model("w_at_angledgrip_01"),
            model("w_at_ar_mag_01a"),
        ];
        let mut part_bounds = BTreeMap::new();
        for name in [
            "w_at_pi_suppressor_01",
            "w_at_pi_suppressor_02",
            "w_at_pi_muzzle_01",
            "w_at_optic_scope_01",
            "w_at_vertgrip_01",
            "w_at_angledgrip_01",
            "w_at_ar_mag_01a",
        ] {
            part_bounds.insert(
                model_key::model_key64(name),
                GunBounds {
                    min: [-0.12, -0.03, -0.03],
                    max: [0.13, 0.03, 0.03],
                },
            );
        }
        Self {
            equipped: Some(WeaponState::stock(7, 30)),
            logs: Vec::new(),
            writes: Vec::new(),
            models: Vec::new(),
            gun_model: Some(test_gun_model(gun_bounds)),
            gun_key: Some(0x1234_5678_9ABC_DEF0),
            named_models: models,
            part_bounds,
            attach_pose: identity_pose([0.5, 0.0, 0.0]),
            keys_down: BTreeSet::new(),
            spawned_parts: Vec::new(),
            updated_parts: Vec::new(),
            freed_parts: Vec::new(),
            next_part: 0x50_0000,
        }
    }

    fn log_text(&self) -> String {
        self.logs
            .iter()
            .map(|(_, message)| message.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn spawn(&self, slot: &str) -> &(String, u64, usize, GunPose) {
        self.spawned_parts
            .iter()
            .find(|part| part.0 == slot)
            .unwrap_or_else(|| panic!("no spawned part for {slot}"))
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

    fn weapon_restore(&mut self, _weapon_id: u32) -> Result<(), i32> {
        Ok(())
    }

    fn sound_play(
        &mut self,
        _path: &Path,
        _channel: SoundChannel,
        _volume: f32,
    ) -> Result<(), i32> {
        Ok(())
    }

    fn gun_model(&mut self, _weapon_id: u32) -> Option<GunModel> {
        self.gun_model.clone()
    }

    fn model_swap(&mut self, _weapon_id: u32, model: &ModelSwap) -> Result<(), i32> {
        self.models.push(model.clone());
        Ok(())
    }

    fn poll_events(&mut self) -> u32 {
        0
    }

    fn key_down(&mut self, vk: u32) -> bool {
        self.keys_down.contains(&vk)
    }

    fn gun_pose(&mut self, _slot: &str) -> Result<GunPose, AttachError> {
        Ok(self.attach_pose)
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

    fn attach_spawn(
        &mut self,
        slot: &str,
        model_key: u64,
        pose: &GunPose,
    ) -> Result<usize, AttachError> {
        let object = self.next_part;
        self.next_part += 1;
        self.spawned_parts
            .push((slot.to_string(), model_key, object, *pose));
        Ok(object)
    }

    fn attach_update(&mut self, object: usize, pose: &GunPose) -> Result<(), AttachError> {
        self.updated_parts.push((object, *pose));
        Ok(())
    }

    fn attach_free(&mut self, object: usize) -> Result<(), AttachError> {
        self.freed_parts.push(object);
        Ok(())
    }
}

fn runtime_for(root: &Path, host: &mut FakeHost) -> bolt_on_mod::runtime::Runtime {
    bolt_on_mod::make_runtime(Some(root.to_path_buf()), None, host)
}

fn small_gun_box() -> GunBounds {
    GunBounds {
        min: [-0.15, -0.062, -0.023],
        max: [0.462, 0.045, 0.023],
    }
}

fn large_gun_box() -> GunBounds {
    GunBounds {
        min: [-0.60, -0.15, -0.05],
        max: [0.80, 0.15, 0.05],
    }
}

#[test]
fn startup_logs_attachment_model_count_and_names_once() {
    let _guard = lock_settings();
    let temp = TempRoot::new("catalog");
    make_package(temp.path(), false);
    let mut host = FakeHost::normal(small_gun_box());
    host.named_models = vec![
        model("w_at_pi_suppressor_01"),
        model("w_at_pi_muzzle_01"),
        model("w_at_rail"),
        model("w_at_pi"),
    ];
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(
        log.contains("attachment models: 2 of 4 named game models"),
        "{log}"
    );
    assert_eq!(
        log.matches("model key: w_at_pi_suppressor_01 0x").count(),
        1,
        "{log}"
    );
    assert_eq!(
        log.matches("model key: w_at_pi_muzzle_01 0x").count(),
        1,
        "{log}"
    );
    assert!(!log.contains("model key: w_at_rail "), "{log}");
    assert!(!log.contains("model key: w_at_pi "), "{log}");
}

#[test]
fn fake_host_name_matching_picks_right_key_for_suppressor_brake_scope_grip_and_mag() {
    let _guard = lock_settings();
    let cases = [
        ("muzzle", "muzzle.suppressor", "w_at_pi_suppressor_01"),
        ("muzzle", "muzzle.brake", "w_at_pi_muzzle_01"),
        ("optic", "optic.scope4x", "w_at_optic_scope_01"),
        ("underbarrel", "underbarrel.vertical", "w_at_vertgrip_01"),
        ("magazine", "magazine.extended", "w_at_ar_mag_01a"),
    ];
    for (index, (slot, item, expected)) in cases.iter().enumerate() {
        let temp = TempRoot::new(&format!("match-{index}"));
        make_package(temp.path(), false);
        fs::write(
            temp.path().join("config.toml"),
            format!(
                "family = \"rifle\"\nrounds = 30\n[items]\n{slot} = \"{item}\"\n"
            ),
        )
        .unwrap();
        let mut host = FakeHost::normal(small_gun_box());
        let mut runtime = runtime_for(temp.path(), &mut host);
        runtime.tick(&mut host);
        let spawned = host.spawn(slot);
        assert_eq!(spawned.1, model_key::model_key64(expected), "{item}");
        assert!(
            host.log_text().contains(&format!(
                "attach: spawned {slot} model 0x{:016X} ({expected})",
                model_key::model_key64(expected)
            )),
            "{}",
            host.log_text()
        );
    }
}

#[test]
fn startup_logs_every_part_model_or_missing_part_once() {
    let _guard = lock_settings();
    let temp = TempRoot::new("coverage");
    make_package(temp.path(), true);
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nbarrel = \"barrel.long\"\nunderbarrel = \"underbarrel.laser\"\nammo = \"ammo.subsonic\"\ncharm = \"charm.paracord\"\npaint = \"paint.olive\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(small_gun_box());
    host.named_models = model_key::game_model_catalog();
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(
        log.contains("part model: muzzle muzzle.suppressor -> w_at_pi_suppressor_01 0x70E99EEAABEE0EC2"),
        "{log}"
    );
    assert!(
        log.contains("part model: ammo ammo.subsonic -> w_ammo_762mm_01 0x"),
        "{log}"
    );
    assert!(
        log.contains("attachment coverage: 58 of 58 parts have a game model; 0 use code shape fallback"),
        "{log}"
    );
    for (slot, item, model_name) in [
        ("barrel", "barrel.long", "w_at_sr_suppressor_02"),
        ("underbarrel", "underbarrel.laser", "w_at_pi_flashlight_01"),
        ("charm", "charm.paracord", "w_at_rail_side_01"),
        ("paint", "paint.olive", "w_at_railcover_01"),
    ] {
        assert!(
            log.contains(&format!(
                "part model: {slot} {item} -> {model_name} 0x{:016X}",
                model_key::model_key64(model_name)
            )),
            "{log}"
        );
    }
    assert!(!log.contains(": no game model"), "{log}");
    assert_eq!(
        host.spawn("ammo").1,
        model_key::model_key64("w_ammo_762mm_01")
    );
    assert_eq!(
        host.spawn("barrel").1,
        model_key::model_key64("w_at_sr_suppressor_02")
    );
    assert_eq!(
        host.spawn("underbarrel").1,
        model_key::model_key64("w_at_pi_flashlight_01")
    );
    assert_eq!(
        host.spawn("charm").1,
        model_key::model_key64("w_at_rail_side_01")
    );
    assert_eq!(
        host.spawn("paint").1,
        model_key::model_key64("w_at_railcover_01")
    );
}

#[test]
fn stock_gun_with_no_attachments_spawns_nothing_and_keeps_its_state() {
    let _guard = lock_settings();
    let temp = TempRoot::new("stock-gun");
    make_package(temp.path(), true);
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(small_gun_box());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    assert_eq!(host.models.len(), 1);
    assert!(host.models[0].placements.is_empty());
    assert!(host.spawned_parts.is_empty());
    let stock = WeaponState::stock(7, 30);
    assert_eq!(host.writes.last().copied(), Some(stock));
}

#[test]
fn unknown_part_logs_no_game_model_once_and_falls_back_to_code_shape() {
    let _guard = lock_settings();
    let temp = TempRoot::new("fallback");
    make_package(temp.path(), true);
    fs::write(
        temp.path().join("config.toml"),
        "family = \"rifle\"\nrounds = 30\n[items]\ncharm = \"charm.paracord\"\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let mut host = FakeHost::normal(small_gun_box());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert_eq!(
        log.matches("part charm.paracord: no game model").count(),
        1,
        "{log}"
    );
    assert_eq!(
        log.matches("attach: fallback charm uses code shape ring for charm.paracord")
            .count(),
        1,
        "{log}"
    );
    assert_eq!(host.spawn("muzzle").1, model_key::model_key64("w_at_pi_suppressor_01"));
    assert_eq!(host.spawn("charm").1, host.gun_key.unwrap());
}

#[test]
fn placement_meets_the_gun_on_two_different_gun_boxes() {
    let _guard = lock_settings();
    let mut scales = Vec::new();
    let part_bounds = GunBounds {
        min: [-0.12, -0.03, -0.03],
        max: [0.13, 0.03, 0.03],
    };
    for (name, bounds) in [
        ("small", small_gun_box()),
        ("large", large_gun_box()),
    ] {
        let temp = TempRoot::new(name);
        make_package(temp.path(), false);
        let mut host = FakeHost::normal(bounds);
        host.attach_pose = identity_pose([2.0, -1.0, 0.5]);
        let mut runtime = runtime_for(temp.path(), &mut host);
        runtime.tick(&mut host);
        let placement = host.models[0]
            .placements
            .iter()
            .find(|part| part.slot == "muzzle")
            .unwrap()
            .clone();
        let contact = shape::model_contact_local(&placement, &part_bounds);
        assert!(contact.iter().all(|v| v.abs() < 1e-4), "{name}: gap {contact:?}");
        let pose = host.spawn("muzzle").3;
        let bone = host.attach_pose;
        let origin = placement.local_origin;
        let world_origin = [
            pose.position[0] - (pose.right[0] * origin[0] + pose.forward[0] * origin[1] + pose.up[0] * origin[2]),
            pose.position[1] - (pose.right[1] * origin[0] + pose.forward[1] * origin[1] + pose.up[1] * origin[2]),
            pose.position[2] - (pose.right[2] * origin[0] + pose.forward[2] * origin[1] + pose.up[2] * origin[2]),
        ];
        for axis in 0..3 {
            assert!(
                (world_origin[axis] - bone.position[axis]).abs() < 1e-4,
                "{name}: part does not meet bone at {axis}: {world_origin:?}"
            );
        }
        assert_eq!(pose.scale, placement.scale);
        scales.push(pose.scale[0]);
    }
    assert!(scales[1] > scales[0], "large gun did not scale part more");
}

#[test]
fn rotation_follows_the_slot_bone_not_the_world() {
    let _guard = lock_settings();
    let temp = TempRoot::new("rotation");
    make_package(temp.path(), false);
    let mut host = FakeHost::normal(small_gun_box());
    let bone = rotated_pose([10.0, 20.0, 30.0]);
    host.attach_pose = bone;
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let placement = host.models[0]
        .placements
        .iter()
        .find(|part| part.slot == "muzzle")
        .unwrap()
        .clone();
    let spawned = host.spawn("muzzle").clone();
    let pose = spawned.3;
    assert_eq!(pose.right, bone.right);
    assert_eq!(pose.forward, bone.forward);
    assert_eq!(pose.up, bone.up);
    assert_ne!(pose.right, [1.0, 0.0, 0.0], "part used world basis");
    let local = placement.local_origin;
    let expected = [
        bone.position[0] + bone.right[0] * local[0] + bone.forward[0] * local[1] + bone.up[0] * local[2],
        bone.position[1] + bone.right[1] * local[0] + bone.forward[1] * local[1] + bone.up[1] * local[2],
        bone.position[2] + bone.right[2] * local[0] + bone.forward[2] * local[1] + bone.up[2] * local[2],
    ];
    for (axis, value) in pose.position.iter().enumerate() {
        assert!((*value - expected[axis]).abs() < 1e-5);
    }

    host.updated_parts.clear();
    let moved_bone = rotated_pose([11.0, 21.0, 31.0]);
    host.attach_pose = moved_bone;
    runtime.tick(&mut host);
    let updated = host
        .updated_parts
        .iter()
        .find(|(object, _)| *object == spawned.2)
        .unwrap()
        .1;
    assert_eq!(updated.right, moved_bone.right);
    let expected_moved = attach::place_on_bone(&moved_bone, &placement);
    for axis in 0..3 {
        assert!((updated.position[axis] - expected_moved.position[axis]).abs() < 1e-5);
    }
}

#[test]
fn editing_one_table_line_changes_the_game_model_after_reload() {
    let _guard = lock_settings();
    let temp = TempRoot::new("table-edit");
    make_package(temp.path(), true);
    let table_path = temp.path().join("config-attachment-models.toml");
    let text = fs::read_to_string(&table_path).unwrap();
    let edited = text.replace(
        "\"muzzle.suppressor\" = \"w_at_pi_suppressor_01\"",
        "\"muzzle.suppressor\" = \"w_at_pi_suppressor_02\"",
    );
    assert_ne!(edited, text);
    fs::write(&table_path, edited).unwrap();
    let mut host = FakeHost::normal(small_gun_box());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    assert_eq!(
        host.spawn("muzzle").1,
        model_key::model_key64("w_at_pi_suppressor_02")
    );

    // Change the one line back and reload with F3 in the same runtime.
    fs::write(&table_path, &text).unwrap();
    let keys_path = temp.path().join("bolt-on-keys.ini");
    fs::write(&keys_path, "open_editor = F1\ntoggle = F2\nreload = F3\n").unwrap();
    let mut runtime = bolt_on_mod::make_runtime(
        Some(temp.path().to_path_buf()),
        Some(keys_path),
        &mut host,
    );
    host.spawned_parts.clear();
    host.freed_parts.clear();
    host.keys_down.insert(0x72);
    runtime.tick(&mut host);
    host.keys_down.remove(&0x72);
    runtime.tick(&mut host);
    assert!(
        host.log_text()
            .contains("reload: attachment models 58 line(s) from"),
        "{}",
        host.log_text()
    );
    assert_eq!(
        host.spawn("muzzle").1,
        model_key::model_key64("w_at_pi_suppressor_01")
    );
}
