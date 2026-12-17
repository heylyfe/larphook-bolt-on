// SPDX-License-Identifier: GPL-3.0-or-later
//! Scripted fresh-install checklist with a stub loader host.
//!
//! Each case builds an empty `<Larp>` shaped folder, puts the plugin build at
//! `bin\mods\BoltOn.dll`, resolves the data folder exactly like the DLL does,
//! and starts the runtime without the game. Cases run in order:
//! 1. no config, no key file, no assets
//! 2. an old config.toml (version 2)
//! 3. the full shipped files at `mods\BoltOn\`
//!
//! The shipped case also checks both BBC-mods drop paths.

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use bolt_on_mod::config::parse_config;
use bolt_on_mod::glb::{AttachmentNode, GunModel};
use bolt_on_mod::host::{
    AttachError, GunPose, Host, LogLevel, ModelSwap, SoundChannel, EVENT_RELOAD, EVENT_SHOT,
};
use bolt_on_mod::model_key::NamedModel;
use bolt_on_mod::shape::GunBounds;
use bolt_on_mod::weapon::WeaponState;
use bolt_on_mod::{larp_root_from_dir, make_runtime, resolve_asset_root_from, resolve_keys_path};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "bolt-on-fresh-install-{}-{}-{}",
            std::process::id(),
            name,
            id
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Drop for TempDir {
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

fn copy_file(source: &Path, target: &Path) {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::copy(source, target).unwrap();
}

fn copy_wavs(source: &Path, target: &Path, only_wav: bool) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if only_wav && path.extension().and_then(|ext| ext.to_str()) != Some("wav") {
            continue;
        }
        fs::copy(&path, target.join(entry.file_name())).unwrap();
    }
}

fn copy_tree(source: &Path, target: &Path) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            copy_tree(&path, &target.join(entry.file_name()));
        } else {
            fs::copy(&path, target.join(entry.file_name())).unwrap();
        }
    }
}

fn stage_empty_larp(temp: &TempDir) -> PathBuf {
    let larp = temp.path.join("Larp");
    fs::create_dir_all(larp.join("bin").join("mods")).unwrap();
    fs::write(larp.join("bin").join("larp.exe"), b"game placeholder").unwrap();
    fs::write(larp.join("bin").join("bbc_mods.dll"), b"bbc placeholder").unwrap();
    fs::write(
        larp.join("bin").join("mods").join("BoltOn.dll"),
        b"stub BoltOn build",
    )
    .unwrap();
    larp
}

fn stage_shipped_data(larp: &Path) {
    let repo = repo_root();
    let data = larp.join("mods").join("BoltOn");
    fs::create_dir_all(&data).unwrap();
    for name in [
        "config.toml",
        "config-attachment-models.toml",
        "bolt-on-keys.ini",
        "settings.ini",
    ] {
        copy_file(&repo.join(name), &data.join(name));
    }
    copy_tree(
        &repo.join("assets/sounds/base"),
        &data.join("assets/sounds/base"),
    );
    copy_tree(&repo.join("assets/models"), &data.join("assets/models"));
    copy_wavs(&repo.join("sound-clips"), &data.join("assets"), true);
    copy_wavs(
        &repo.join("sound-clips/reloads"),
        &data.join("assets/reloads"),
        true,
    );
    copy_wavs(
        &repo.join("sound-clips/attachment_sounds"),
        &data.join("assets/attachment_sounds"),
        true,
    );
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

fn test_pose() -> GunPose {
    GunPose {
        right: [1.0, 0.0, 0.0],
        forward: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, 1.0],
        position: [0.5, 0.0, 0.0],
        scale: [1.0, 1.0, 1.0],
    }
}

fn test_part_bounds() -> GunBounds {
    GunBounds {
        min: [-0.12, -0.03, -0.03],
        max: [0.13, 0.03, 0.03],
    }
}

/// A stub loader host. It records what the mod asks the game to do and returns
/// safe fake results, so the real runtime code runs without LarpCity.
struct StubLoader {
    logs: Vec<(LogLevel, String)>,
    events: VecDeque<u32>,
    sounds: Vec<(PathBuf, SoundChannel)>,
    models: Vec<ModelSwap>,
    writes: Vec<WeaponState>,
    spawns: Vec<(String, u64, usize)>,
    freed: Vec<usize>,
    gun_names: Option<Vec<String>>,
    next_object: usize,
}

impl Default for StubLoader {
    fn default() -> Self {
        Self {
            logs: Vec::new(),
            events: VecDeque::new(),
            sounds: Vec::new(),
            models: Vec::new(),
            writes: Vec::new(),
            spawns: Vec::new(),
            freed: Vec::new(),
            gun_names: None,
            next_object: 0x50_0000,
        }
    }
}

impl StubLoader {
    fn log_text(&self) -> String {
        self.logs
            .iter()
            .map(|(_, line)| line.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl Host for StubLoader {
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
        Ok(Some(WeaponState::stock(7, 30)))
    }

    fn weapon_write(&mut self, state: &WeaponState) -> Result<(), i32> {
        self.writes.push(*state);
        Ok(())
    }

    fn weapon_restore(&mut self, _weapon_id: u32) -> Result<(), i32> {
        Ok(())
    }

    fn sound_play(&mut self, path: &Path, channel: SoundChannel, _volume: f32) -> Result<(), i32> {
        self.sounds.push((path.to_path_buf(), channel));
        Ok(())
    }

    fn gun_model(&mut self, _weapon_id: u32) -> Option<GunModel> {
        Some(test_gun_model())
    }

    fn model_swap(&mut self, _weapon_id: u32, model: &ModelSwap) -> Result<(), i32> {
        self.models.push(model.clone());
        Ok(())
    }

    fn poll_events(&mut self) -> u32 {
        self.events.pop_front().unwrap_or(0)
    }

    fn key_down(&mut self, _vk: u32) -> bool {
        false
    }

    fn gun_names(&mut self) -> Option<Vec<String>> {
        self.gun_names.clone()
    }

    fn gun_name(&mut self, _weapon_id: u32) -> Option<String> {
        Some("Duke 556".to_string())
    }

    fn gun_model_key(&mut self, _weapon_id: u32) -> Option<u64> {
        Some(0x1234_5678_9ABC_DEF0)
    }

    fn named_models(&mut self) -> Vec<NamedModel> {
        bolt_on_mod::model_key::game_model_catalog()
    }

    fn part_model_bounds(&mut self, _model_key: u64) -> Option<GunBounds> {
        Some(test_part_bounds())
    }

    fn gun_pose(&mut self, _slot: &str) -> Result<GunPose, AttachError> {
        Ok(test_pose())
    }

    fn attach_spawn(
        &mut self,
        slot: &str,
        model_key: u64,
        _pose: &GunPose,
    ) -> Result<usize, AttachError> {
        let object = self.next_object;
        self.next_object += 1;
        self.spawns.push((slot.to_string(), model_key, object));
        Ok(object)
    }

    fn attach_update(&mut self, _object: usize, _pose: &GunPose) -> Result<(), AttachError> {
        Ok(())
    }

    fn attach_free(&mut self, object: usize) -> Result<(), AttachError> {
        self.freed.push(object);
        Ok(())
    }

    fn attach_pose(&mut self, _object: usize) -> Option<GunPose> {
        Some(test_pose())
    }
}

fn start_stub(larp: &Path, host: &mut StubLoader) -> bolt_on_mod::runtime::Runtime {
    let dll_dir = larp.join("bin").join("mods");
    assert!(dll_dir.join("BoltOn.dll").is_file(), "missing stub build");
    assert_eq!(larp_root_from_dir(&dll_dir), larp);
    let exe_dir = larp.join("bin");
    let root = resolve_asset_root_from(Some(&dll_dir), Some(&exe_dir));
    let keys = match root.as_deref() {
        Some(root) => resolve_keys_path(Some(root)),
        None => dll_dir.join("bolt-on-keys.ini"),
    };
    make_runtime(root, Some(keys), host)
}

fn stock_write(host: &StubLoader, label: &str) {
    let last = host
        .writes
        .last()
        .unwrap_or_else(|| panic!("{label}: no weapon write"));
    assert_eq!(last.slot_text(0), "", "{label}: stock slot changed");
    assert!(
        (last.stats[0] - 100.0).abs() < 0.001,
        "{label}: stock damage changed"
    );
}

#[test]
fn fresh_install_walk_with_stub_loader() {
    bolt_on_mod::settings::reset();

    // Case 1: empty Larp shape. No config, no key file, no assets.
    {
        let temp = TempDir::new("empty");
        let larp = stage_empty_larp(&temp);
        let mut host = StubLoader::default();
        let mut runtime = start_stub(&larp, &mut host);
        host.events.push_back(EVENT_SHOT);
        host.events.push_back(EVENT_RELOAD);
        runtime.tick(&mut host);
        runtime.tick(&mut host);
        let log = host.log_text();
        assert!(
            log.contains("asset root not found; loadout, sounds and models are off"),
            "{log}"
        );
        assert!(
            log.contains("config fallback: using the Stock set"),
            "{log}"
        );
        assert!(log.contains("using defaults"), "{log}");
        assert!(
            host.sounds.is_empty(),
            "empty case played {:?}",
            host.sounds
        );
        assert!(host.spawns.is_empty(), "empty case spawned parts");
        assert!(host.models.iter().all(|model| model.placements.is_empty()));
        stock_write(&host, "empty");
        println!(
            "fresh install case 1 (no config, no key file, no assets): PASS; config fallback: using the Stock set; sounds 0; parts 0"
        );
    }

    // Case 2: an old config.toml. No key file and no assets.
    {
        let temp = TempDir::new("old-config");
        let larp = stage_empty_larp(&temp);
        let data = larp.join("mods").join("BoltOn");
        fs::create_dir_all(&data).unwrap();
        fs::write(
            data.join("config.toml"),
            "version = 2\nfamily = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
        )
        .unwrap();
        let mut host = StubLoader::default();
        let mut runtime = start_stub(&larp, &mut host);
        host.events.push_back(EVENT_SHOT);
        host.events.push_back(EVENT_RELOAD);
        runtime.tick(&mut host);
        runtime.tick(&mut host);
        let log = host.log_text();
        assert!(
            log.contains("config version 2 is not supported"),
            "old config was not rejected: {log}"
        );
        assert!(
            log.contains("config fallback: using the Stock set"),
            "{log}"
        );
        assert!(log.contains("using defaults"), "{log}");
        assert!(
            host.sounds.is_empty(),
            "old config case played {:?}",
            host.sounds
        );
        assert!(host.spawns.is_empty(), "old config case spawned parts");
        assert!(host.models.iter().all(|model| model.placements.is_empty()));
        stock_write(&host, "old config");
        println!(
            "fresh install case 2 (old config version 2): PASS; rejected with stock fallback; sounds 0; parts 0"
        );
    }

    // Case 3: the full shipped files.
    {
        let temp = TempDir::new("shipped");
        let larp = stage_empty_larp(&temp);
        stage_shipped_data(&larp);
        let data = larp.join("mods").join("BoltOn");
        let dll_dir = larp.join("bin").join("mods");
        let exe_dir = larp.join("bin");

        // Both BBC-mods drop paths find the same data folder.
        assert_eq!(
            resolve_asset_root_from(Some(&dll_dir), Some(&exe_dir)),
            Some(data.clone()),
            "bin\\mods\\BoltOn.dll did not find mods\\BoltOn"
        );
        assert_eq!(
            resolve_asset_root_from(Some(&larp.join("mods")), Some(&exe_dir)),
            Some(data.clone()),
            "mods\\BoltOn.dll did not find mods\\BoltOn"
        );
        assert_eq!(
            resolve_keys_path(Some(&data)),
            data.join("bolt-on-keys.ini")
        );

        let config_text = fs::read_to_string(data.join("config.toml")).unwrap();
        let config = parse_config(&config_text).unwrap();
        assert_eq!(config.guns.len(), 59);
        let settings_path = data.join("settings.ini");
        assert!(
            settings_path.is_file(),
            "settings.ini missing after staged install"
        );
        let settings_text = fs::read_to_string(&settings_path).unwrap();
        let ini = bolt_on_mod::user_settings::parse_settings(&settings_text);
        assert!(ini.mod_enabled);
        assert!(!ini.only_listed);
        assert!(ini.guns.is_empty(), "shipped [guns] should be exceptions only");
        assert!(
            ini.part_effects.is_empty(),
            "shipped [part_effects] should be empty"
        );
        assert_eq!(ini.extras, bolt_on_mod::user_settings::Extras::default());
        assert!(ini.warnings.is_empty(), "{:?}", ini.warnings);
        let shipped_keys = bolt_on_mod::config::load_keybinds_from_settings(
            Some(&settings_path),
            Some(&data.join("bolt-on-keys.ini")),
        );
        assert!(shipped_keys.warnings.is_empty(), "{:?}", shipped_keys.warnings);
        assert_eq!(shipped_keys.keys, bolt_on_mod::config::DEFAULT_KEYS);
        assert!(shipped_keys.from_file);
        let gun_names = config.guns.iter().map(|gun| gun.name.clone()).collect();

        let mut host = StubLoader {
            gun_names: Some(gun_names),
            ..StubLoader::default()
        };
        let mut runtime = start_stub(&larp, &mut host);
        runtime.tick(&mut host);
        let log = host.log_text();
        let version_line = format!("Bolt-On plugin {}", env!("CARGO_PKG_VERSION"));
        assert!(log.contains(&version_line), "{log}");
        assert!(log.contains("keys: keybind file"), "{log}");
        assert!(
            log.contains("settings.ini: extras enabled: badge"),
            "{log}"
        );
        assert!(!log.contains("part effects tuned"), "{log}");
        for extra in ["photo_mode", "reticle_choice", "loadout_card", "reticle:"] {
            assert!(!log.contains(extra), "off extra string `{extra}` in fresh log: {log}");
        }
        assert!(!larp.join("screenshots").exists(), "fresh install wrote screenshots");
        assert!(log.contains("settings.ini: mod enabled"), "{log}");
        assert!(log.contains("loadout: family rifle"), "{log}");
        assert!(log.contains("guns: 59 of 59 matched"), "{log}");
        assert!(
            log.contains(
                "attachment coverage: 58 of 58 parts have a game model; 0 use code shape fallback"
            ),
            "{log}"
        );
        assert!(
            log.contains("sound clip: matched Duke 556 -> duke-556"),
            "{log}"
        );
        assert!(log.contains("model swap: weapon 7 fitted"), "{log}");
        assert!(!host.spawns.is_empty(), "shipped files spawned no parts");
        assert!(!host.writes.is_empty(), "shipped files wrote no state");

        host.events.push_back(EVENT_SHOT);
        host.events.push_back(EVENT_RELOAD);
        runtime.tick(&mut host);
        runtime.tick(&mut host);
        assert_eq!(host.sounds.len(), 2, "sounds: {:?}", host.sounds);
        let shot = host
            .sounds
            .iter()
            .find(|(_, channel)| *channel == SoundChannel::Shot)
            .map(|(path, _)| path)
            .unwrap();
        let reload = host
            .sounds
            .iter()
            .find(|(_, channel)| *channel == SoundChannel::Reload)
            .map(|(path, _)| path)
            .unwrap();
        assert!(
            shot.ends_with("assets/attachment_sounds/Duke 556_suppressor.wav"),
            "{}",
            shot.display()
        );
        assert!(
            reload.ends_with("assets/attachment_sounds/Duke 556_extended-mag.wav"),
            "{}",
            reload.display()
        );
        assert!(log.contains("sound clips: 58 guns have a clip"), "{log}");
        println!(
            "fresh install case 3 (shipped files, both drop paths): PASS; keys keybind file; guns 59 of 59; coverage 58 of 58; spawned {} part model(s); shot+reload clips played",
            host.spawns.len()
        );
    }
}
