// SPDX-License-Identifier: GPL-3.0-or-later
//! Fake-host tests for the runtime-derived `EntityRef16` handle path.
//! Covers handle round-trip through the game's packing, bad-handle refusal,
//! null/odd pointer path off and once-only handle/matrix log lines.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use bolt_on_mod::glb::{AttachmentNode, GunModel};
use bolt_on_mod::host::{AttachError, GunPose, Host, LogLevel, ModelSwap, SoundChannel};
use bolt_on_mod::ref16::{self, Memory, Ref16Error};
use bolt_on_mod::settings;
use bolt_on_mod::shape::GunBounds;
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
            "bolt-on-handle-test-{}-{}-{}",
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

fn test_gun_pose(position: [f32; 3]) -> GunPose {
    GunPose {
        right: [1.0, 0.0, 0.0],
        forward: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, 1.0],
        position,
        scale: [1.0, 1.0, 1.0],
    }
}

#[derive(Default)]
struct FakeHost {
    equipped: Option<WeaponState>,
    logs: Vec<(LogLevel, String)>,
    writes: Vec<WeaponState>,
    models: Vec<u32>,
    gun_model: Option<GunModel>,
    gun_key: Option<u64>,
    attach_pose: Option<GunPose>,
    attach_handle_off: bool,
    handle_message: Option<String>,
    spawned_parts: Vec<(String, u64, usize, GunPose)>,
    updated_parts: Vec<(usize, GunPose)>,
    freed_parts: Vec<usize>,
    next_part: usize,
}

impl FakeHost {
    fn normal(weapon: WeaponState) -> Self {
        Self {
            equipped: Some(weapon),
            gun_model: Some(test_gun_model()),
            gun_key: Some(0x1234_5678_9ABC_DEF0),
            attach_pose: Some(test_gun_pose([0.5, 0.0, 0.0])),
            next_part: 0x50_0000,
            ..Self::default()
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

    fn model_swap(&mut self, weapon_id: u32, _model: &ModelSwap) -> Result<(), i32> {
        self.models.push(weapon_id);
        Ok(())
    }

    fn poll_events(&mut self) -> u32 {
        0
    }

    fn key_down(&mut self, _vk: u32) -> bool {
        false
    }

    fn gun_pose(&mut self, _slot: &str) -> Result<GunPose, AttachError> {
        if self.attach_handle_off {
            return Err(AttachError::HandleOff);
        }
        Ok(self
            .attach_pose
            .unwrap_or_else(|| test_gun_pose([0.0, 0.0, 0.0])))
    }

    fn gun_model_key(&mut self, _weapon_id: u32) -> Option<u64> {
        self.gun_key
    }

    fn take_handle_message(&mut self) -> Option<String> {
        self.handle_message.take()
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

const CODE: usize = 0x1_4000_0000;
const GLOBAL: usize = 0x1_4000_1000;
const DESC: usize = 0x1_5000_0000;
const POOL: usize = 0x1_6000_0000;
const STRIDE: u32 = 0x100;
const MASK: u64 = 0x1_FFFF;
const VTABLE: usize = 0x1_4000_5000;

struct FakeMemory {
    bytes: BTreeMap<usize, u8>,
}

impl FakeMemory {
    fn new() -> Self {
        Self {
            bytes: BTreeMap::new(),
        }
    }

    fn write(&mut self, address: usize, data: &[u8]) {
        for (offset, byte) in data.iter().enumerate() {
            self.bytes.insert(address + offset, *byte);
        }
    }

    fn write_u32(&mut self, address: usize, value: u32) {
        self.write(address, &value.to_le_bytes());
    }

    fn write_u64(&mut self, address: usize, value: u64) {
        self.write(address, &value.to_le_bytes());
    }
}

impl Memory for FakeMemory {
    fn read(&self, address: usize, out: &mut [u8]) -> bool {
        for (offset, slot) in out.iter_mut().enumerate() {
            let Some(byte) = self.bytes.get(&(address + offset)) else {
                return false;
            };
            *slot = *byte;
        }
        true
    }
}

fn synthetic_code() -> Vec<u8> {
    let mut code = vec![0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x38];
    code.extend([0x48, 0x89, 0xD6]);
    let disp_at = code.len() + 3;
    code.extend([0x48, 0x8B, 0x05, 0, 0, 0, 0]);
    let next = CODE + code.len();
    let disp = (GLOBAL as isize - next as isize) as i32;
    code[disp_at..disp_at + 4].copy_from_slice(&disp.to_le_bytes());
    code.extend([0x4C, 0x8B, 0x08]);
    code.extend([0x44, 0x8B, 0x50, 0x08]);
    code.extend([0x48, 0x89, 0xC8]);
    code.extend([0x4C, 0x29, 0xC8]);
    code.extend([0x31, 0xD2]);
    code.extend([0x49, 0xF7, 0xF2]);
    code.extend([0x25, 0xFF, 0xFF, 0x01, 0x00]);
    code.extend([0x89, 0x06]);
    code.extend([0x48, 0xC7, 0x46, 0x08, 0, 0, 0, 0]);
    code.push(0xC3);
    code
}

fn synthetic_memory() -> FakeMemory {
    let mut memory = FakeMemory::new();
    memory.write(CODE, &synthetic_code());
    memory.write_u64(GLOBAL, DESC as u64);
    memory.write_u64(DESC, POOL as u64);
    memory.write_u32(DESC + 8, STRIDE);
    memory.write_u32(DESC + 0x30, MASK as u32);
    for slot in 0..16usize {
        let entity = POOL + slot * STRIDE as usize;
        memory.write_u64(entity, VTABLE as u64);
        memory.write(entity + 0x30, &[4]);
    }
    memory
}

#[test]
fn fake_host_handle_round_trips_and_rejects_bad_or_null_odd_pointers() {
    let memory = synthetic_memory();
    let code = synthetic_code();
    let layout = ref16::analyze(&code, CODE, &memory).unwrap();
    assert_eq!(
        layout.pool_line(),
        "handle: pool 0x160000000 stride 256 mask 131071"
    );
    for index in [0usize, 1, 7, 15] {
        let entity = POOL + index * STRIDE as usize;
        let tag = if index == 0 { 0x5A5A_0001u64 << 17 } else { 0 };
        let ref16 = layout.pack_with_tag(entity, tag).unwrap();
        assert_eq!(ref16[0] & MASK, index as u64);
        assert_eq!(layout.resolve(ref16, &memory), Ok(entity));
        let tagged = layout.pack_with_tag(entity, 0xB4B4_0000).unwrap();
        assert_eq!(layout.resolve(tagged, &memory), Ok(entity));
    }
    assert_eq!(layout.resolve([0, 0], &memory), Err(Ref16Error::BadHandle));
    assert_eq!(
        layout.resolve([0x1_FFFF, 0], &memory),
        Err(Ref16Error::BadHandle)
    );
    let mut null_pool = FakeMemory {
        bytes: memory.bytes.clone(),
    };
    null_pool.write_u64(DESC, 0);
    assert_eq!(
        ref16::analyze(&code, CODE, &null_pool),
        Err(Ref16Error::BadPool)
    );
    let mut odd_pool = FakeMemory {
        bytes: memory.bytes.clone(),
    };
    odd_pool.write_u64(DESC, (POOL + 1) as u64);
    assert_eq!(
        ref16::analyze(&code, CODE, &odd_pool),
        Err(Ref16Error::BadPool)
    );
    let mut odd_slot = FakeMemory {
        bytes: memory.bytes.clone(),
    };
    odd_slot.write_u32(DESC + 8, 1);
    let odd_layout = ref16::analyze(&code, CODE, &odd_slot).unwrap();
    assert_eq!(
        odd_layout.resolve([1, 0], &odd_slot),
        Err(Ref16Error::BadPointer)
    );
}

#[test]
fn fake_host_logs_pool_then_matrix_once_with_numbers() {
    let _guard = lock_settings();
    let temp = TempRoot::new("handle-log");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.handle_message = Some("handle: pool 0x160000000 stride 256 mask 131071".to_string());
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert_eq!(
        log.matches("handle: pool 0x160000000 stride 256 mask 131071")
            .count(),
        1,
        "{log}"
    );
    assert_eq!(log.matches("attach: matrix ok").count(), 1, "{log}");
    assert!(
        log.contains("attach: matrix ok right [1.000, 0.000, 0.000] forward [0.000, 1.000, 0.000] up [0.000, 0.000, 1.000] position [0.500, 0.000, 0.000]"),
        "{log}"
    );
    let pool_pos = log.find("handle: pool").unwrap();
    let matrix_pos = log.find("attach: matrix ok").unwrap();
    assert!(pool_pos < matrix_pos, "{log}");
    assert!(!host.spawned_parts.is_empty());
}

#[test]
fn fake_host_handle_path_off_logs_once_and_game_keeps_running() {
    let _guard = lock_settings();
    let temp = TempRoot::new("handle-off");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    host.attach_handle_off = true;
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert_eq!(log.matches("handle: path off").count(), 1, "{log}");
    assert!(host.spawned_parts.is_empty());
    assert_eq!(host.writes.len(), 1, "weapon path kept running");
    assert_eq!(host.models.len(), 1, "model path kept running");
}

#[test]
fn fake_host_odd_matrix_logs_once_with_numbers() {
    let _guard = lock_settings();
    let temp = TempRoot::new("matrix-odd");
    make_package(temp.path());
    let mut host = FakeHost::normal(WeaponState::stock(7, 30));
    let mut bad = test_gun_pose([1.25, 2.5, -3.75]);
    bad.right = [0.0, 0.0, 0.0];
    host.attach_pose = Some(bad);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert_eq!(log.matches("attach: matrix odd").count(), 1, "{log}");
    assert!(log.contains("position [1.250, 2.500, -3.750]"), "{log}");
    assert!(host.spawned_parts.is_empty());
}
