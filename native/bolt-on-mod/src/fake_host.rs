// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared fake game host. The robustness tests use it with fault injection;
//! the Windows DLL smoke test uses it with the same healthy engine behaviour.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

use crate::glb::{AttachmentNode, GunModel};
use crate::host::{
    AttachError, GunPose, Host, LogLevel, ModelBoxLookup, ModelSwap, SoundChannel, NO_WEAPON,
};
use crate::model_key::{self, NamedModel};
use crate::shape::GunBounds;
use crate::weapon::WeaponState;

pub const MAX_LOG_BYTES: usize = 2 * 1024 * 1024;

pub fn test_gun_model() -> GunModel {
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

pub fn test_pose(position: [f32; 3]) -> GunPose {
    GunPose {
        right: [1.0, 0.0, 0.0],
        forward: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, 1.0],
        position,
        scale: [1.0, 1.0, 1.0],
    }
}

pub fn seed_bounds(host: &mut FakeHost) {
    let bounds = GunBounds {
        min: [-0.10, -0.03, -0.03],
        max: [0.10, 0.03, 0.03],
    };
    for model in model_key::game_model_catalog() {
        host.part_bounds.insert(model.key, bounds);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpawnFault {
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
pub enum MidTickSpawn {
    RewriteConfig(String),
}

pub struct Chaos {
    state: u64,
}

impl Chaos {
    pub fn new(seed: u64) -> Self {
        Self { state: seed.max(1) }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 {
            0
        } else {
            self.next_u64() % n
        }
    }

    pub fn chance(&mut self, one_in: u64) -> bool {
        self.below(one_in) == 0
    }
}

pub struct FakeHost {
    pub equipped: Option<WeaponState>,
    pub logs: Vec<(LogLevel, String)>,
    pub log_bytes: usize,
    pub max_line_bytes: usize,
    pub dropped_logs: usize,
    pub time_ms: u64,
    pub events: VecDeque<u32>,
    pub keys: BTreeMap<u32, bool>,
    pub has_weapon: bool,
    pub has_sound: bool,
    pub has_model: bool,
    pub has_events: bool,
    pub weapon_read_err: Option<i32>,
    pub weapon_write_err: Option<i32>,
    pub weapon_restore_err: Option<i32>,
    pub sound_err: Option<i32>,
    pub model_err: Option<i32>,
    pub gun_model: Option<GunModel>,
    pub gun_key: Option<u64>,
    pub gun_name: Option<String>,
    pub gun_names: Option<Vec<String>>,
    pub family: Option<String>,
    pub part_bounds: BTreeMap<u64, GunBounds>,
    pub attach_pose: Option<GunPose>,
    /// Result returned by `laser_raycast`; `None` means no hit (fixed beam).
    pub laser_hit: Option<[f32; 3]>,
    /// Error returned by `laser_raycast`, for fallback tests.
    pub laser_err: Option<AttachError>,
    pub spawn_fault: SpawnFault,
    pub noisy_slot: Option<String>,
    pub no_free: bool,
    pub next_object: usize,
    pub next_code: i32,
    pub live_objects: BTreeSet<usize>,
    pub freed_counts: BTreeMap<usize, u32>,
    pub spawned: Vec<(String, u64, usize)>,
    pub freed: Vec<usize>,
    pub updated: usize,
    pub bad_events: Vec<String>,
    pub sounds: Vec<(PathBuf, SoundChannel, f32)>,
    pub seen_faults: BTreeSet<&'static str>,
    pub paused: bool,
    pub chaos: Option<Chaos>,
    pub config_path: Option<PathBuf>,
    pub mid_tick_spawn: Option<MidTickSpawn>,
    pub mid_reload_rewrite: Option<String>,
    pub lookup_box: Option<ModelBoxLookup>,
    /// Current world pose of each live fake object.
    pub object_poses: BTreeMap<usize, GunPose>,
    /// When set, every host log line is also appended to this file.
    pub log_path: Option<PathBuf>,
}

impl FakeHost {
    pub fn normal(weapon: WeaponState) -> Self {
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
            laser_hit: None,
            laser_err: None,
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
            sounds: Vec::new(),
            seen_faults: BTreeSet::new(),
            paused: false,
            chaos: None,
            config_path: None,
            mid_tick_spawn: None,
            mid_reload_rewrite: None,
            lookup_box: None,
            object_poses: BTreeMap::new(),
            log_path: None,
        }
    }

    pub fn set_key(&mut self, vk: u32, down: bool) {
        self.keys.insert(vk, down);
    }

    pub fn log_text(&self) -> String {
        self.logs
            .iter()
            .map(|(_, message)| message.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn logs_after(&self, mark: usize) -> String {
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
        if let Some(path) = &self.log_path {
            let line = match level {
                LogLevel::Error => format!("[error] {message}"),
                LogLevel::Warn => format!("[warn] {message}"),
                _ => message.to_string(),
            };
            let _ = crate::log::append_line(path, "Bolt-On: ", &line);
        }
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
        pose: &GunPose,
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
                self.object_poses.insert(object, *pose);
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

impl Host for FakeHost {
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
        path: &Path,
        channel: SoundChannel,
        volume: f32,
    ) -> Result<(), i32> {
        if let Some(code) = self.sound_err {
            return Err(code);
        }
        if let Some(roll) = self.chaos_roll(12) {
            if roll == 0 {
                return Err(0);
            }
        }
        self.sounds.push((path.to_path_buf(), channel, volume));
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

    fn reset_input_state(&mut self) {
        self.events.clear();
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

    fn attach_update(&mut self, object: usize, pose: &GunPose) -> Result<(), AttachError> {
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
        self.object_poses.insert(object, *pose);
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
        self.object_poses.remove(&object);
        self.freed.push(object);
        Ok(())
    }

    fn attach_pose(&mut self, object: usize) -> Option<GunPose> {
        self.live_objects.contains(&object).then(|| {
            self.object_poses
                .get(&object)
                .copied()
                .unwrap_or_else(|| self.attach_pose.unwrap_or_else(|| test_pose([0.0; 3])))
        })
    }

    fn now_ms(&mut self) -> u64 {
        self.time_ms
    }

    fn game_build(&mut self) -> String {
        "robustness-fake".to_string()
    }
}
