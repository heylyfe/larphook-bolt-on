//! Tests without the game: keybinds, sounds, catalogue plan, the C ABI entry
//! checks and the runtime against a fake host.

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use bolt_on_mod::abi::{
    LarphookHostApi, WeaponState, EVENT_RELOAD, EVENT_SHOT, EVENT_WEAPON_CHANGED, UNSUPPORTED,
    WEAPON_EQUIPPED,
};
use bolt_on_mod::config::{
    build_write_state, parse_and_plan, parse_config, parse_keybinds, parse_vk, DEFAULT_KEYS,
};
use bolt_on_mod::host::{Host, LogLevel, SoundChannel};
use bolt_on_mod::make_runtime;
use bolt_on_mod::runtime::{game_version_supported, model_for_family, Runtime};
use bolt_on_mod::sound::{shot_case, validate_wav, SoundBank};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempRoot {
    path: PathBuf,
}

impl TempRoot {
    fn new(name: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "bolt-on-mod-test-{}-{}-{}",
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
    data.extend_from_slice(&1u16.to_le_bytes()); // PCM
    data.extend_from_slice(&1u16.to_le_bytes()); // mono
    data.extend_from_slice(&44100u32.to_le_bytes());
    data.extend_from_slice(&88200u32.to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&16u16.to_le_bytes());
    data.extend_from_slice(b"data");
    data.extend_from_slice(&data_bytes.to_le_bytes());
    data.extend_from_slice(&[0u8; 4]);
    fs::write(path, data).unwrap();
}

fn make_package(root: &Path) {
    fs::create_dir_all(root.join("assets/sounds")).unwrap();
    fs::create_dir_all(root.join("assets/models/guns")).unwrap();
    for case in ["plain", "suppressed", "compensated", "long-barrel"] {
        for take in 1..=3 {
            write_valid_wav(
                &root.join("assets/sounds").join(format!("shot.{case}.{take}.wav")),
            );
        }
    }
    for name in ["carbine", "rifle", "marksman"] {
        fs::write(root.join("assets/models/guns").join(format!("{name}.glb")), b"glTF").unwrap();
    }
    fs::copy(repo_root().join("config.toml"), root.join("config.toml")).unwrap();
}

#[derive(Default)]
struct FakeHost {
    version: Option<String>,
    equipped: Option<WeaponState>,
    logs: Vec<(LogLevel, String)>,
    writes: Vec<WeaponState>,
    restores: Vec<u32>,
    sounds: Vec<(PathBuf, SoundChannel, f32)>,
    models: Vec<(u32, PathBuf)>,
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
}

impl FakeHost {
    fn normal(version: &str, weapon: WeaponState) -> Self {
        Self {
            version: Some(version.to_string()),
            equipped: Some(weapon),
            has_weapon: true,
            has_sound: true,
            has_model: true,
            has_events: true,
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

    fn set_key(&mut self, vk: u32, down: bool) {
        self.keys.insert(vk, down);
    }
}

impl Host for FakeHost {
    fn log(&mut self, level: LogLevel, message: &str) {
        self.logs.push((level, message.to_string()));
    }

    fn game_version(&self) -> Option<String> {
        self.version.clone()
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

    fn weapon_read(&mut self) -> Result<Option<WeaponState>, i32> {
        if let Some(code) = self.read_error {
            return Err(code);
        }
        Ok(self.equipped)
    }

    fn weapon_write(&mut self, state: &WeaponState) -> Result<(), i32> {
        if let Some(code) = self.write_error {
            return Err(code);
        }
        self.writes.push(*state);
        Ok(())
    }

    fn weapon_restore(&mut self, weapon_id: u32) -> Result<(), i32> {
        if let Some(code) = self.restore_error {
            return Err(code);
        }
        self.restores.push(weapon_id);
        Ok(())
    }

    fn sound_play(&mut self, path: &Path, channel: SoundChannel, volume: f32) -> Result<(), i32> {
        if let Some(code) = self.sound_error {
            return Err(code);
        }
        self.sounds.push((path.to_path_buf(), channel, volume));
        Ok(())
    }

    fn model_swap(&mut self, weapon_id: u32, glb: &Path) -> Result<(), i32> {
        if let Some(code) = self.model_error {
            return Err(code);
        }
        self.models.push((weapon_id, glb.to_path_buf()));
        Ok(())
    }

    fn poll_events(&mut self) -> u32 {
        self.events.pop_front().unwrap_or(0)
    }

    fn key_down(&mut self, vk: u32) -> bool {
        *self.keys.get(&vk).unwrap_or(&false)
    }
}

fn runtime_for(root: &Path, host: &mut FakeHost) -> Runtime {
    make_runtime(Some(root.to_path_buf()), None, host)
}

#[test]
fn keybind_defaults_and_parsing() {
    let defaults = parse_keybinds("");
    assert_eq!(defaults.keys, DEFAULT_KEYS);
    assert!(defaults.warnings.is_empty());

    // The game defaults use these keys for play. Our defaults must avoid them.
    let game_keys = [
        "W", "A", "S", "D", "SHIFT", "ENTER", "SPACE", "R", "BACKSPACE", "F", "E", "TAB", "Q",
        "CTRL", "C", "V", "ESC", "P", "M", "Z", "X", "UP", "DOWN", "LEFT", "RIGHT", "1", "2",
        "3", "4", "F9", "F10",
    ];
    for name in game_keys {
        let vk = parse_vk(name).unwrap();
        assert!(
            !DEFAULT_KEYS.contains(&vk),
            "default key 0x{vk:02X} clashes with game key {name}"
        );
    }

    let custom = parse_keybinds(
        "# comment\n; another\nopen_editor = F1\ntoggle=G\nreload = 0x7B\nunknown = F2\nopen_editor = NOPE\n",
    );
    assert_eq!(custom.keys[0], 0x70);
    assert_eq!(custom.keys[1], b'G' as u32);
    assert_eq!(custom.keys[2], 0x7B);
    assert!(custom.warnings.iter().any(|w| w.contains("unknown action")));
    assert!(custom.warnings.iter().any(|w| w.contains("unknown key")));

    let clash = parse_keybinds("open_editor = F1\ntoggle = F1\n");
    assert!(clash.warnings.iter().any(|w| w.contains("both use key")));
    assert_eq!(parse_vk("f12"), Some(0x7B));
    assert_eq!(parse_vk("space"), Some(0x20));
    assert_eq!(parse_vk("nope"), None);
}

#[test]
fn catalogue_plan_matches_the_shipped_config() {
    let text = fs::read_to_string(repo_root().join("config.toml")).unwrap();
    let loaded = parse_and_plan(&text).unwrap();
    assert_eq!(loaded.config.family, "rifle");
    assert_eq!(loaded.plan.price, 3830);
    assert_eq!(loaded.plan.rounds, Some(48));
    let expected = [93.0, 100.0, 60.0, 92.0, 91.0, 117.0, 112.0, 28.0, 160.0, 79.0, 1.2, 1.0];
    for (index, value) in expected.iter().enumerate() {
        assert!(
            (loaded.plan.stats[index] - value).abs() < 0.001,
            "stat {index}: got {} expected {value}",
            loaded.plan.stats[index]
        );
    }

    // Bad configs are refused with a reason, not applied.
    assert!(parse_config("family = \"rifle\"\n[items]\nmuzzle = \"muzzle.nope\"\n").is_err());
    assert!(parse_config("family = \"rifle\"\n[items]\nbarrel = \"barrel.short\"\nunderbarrel = \"underbarrel.bipod\"\n").is_err());
    assert!(parse_config("family = \"nope\"\n[items]\n").is_err());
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
    let muzzle = write.slot_text(0);
    assert_eq!(muzzle, "muzzle.suppressor");
    assert_eq!(write.slot_text(1), "barrel.long");
    assert_eq!(write.slot_text(2), "optic.reddot");
    assert_eq!(write.slot_text(8), "");
    let again = build_write_state(&base, &loaded.plan, &loaded.config.items);
    assert_eq!(again.stats[0], write.stats[0]);
}

#[test]
fn wav_validation_and_existing_sounds_load() {
    let root = repo_root();
    let bank = SoundBank::load(&root, None);
    assert_eq!(bank.shot_file_count(), 12, "warnings: {:?}", bank.warnings);
    assert_eq!(bank.cases.len(), 4);
    assert_eq!(bank.sidearm.len(), 0);
    assert_eq!(bank.reloads.len(), 0);
    for files in bank.cases.values() {
        assert_eq!(files.len(), 3);
        for file in files {
            let info = validate_wav(file).unwrap();
            assert_eq!(info.bits, 16);
            assert_eq!(info.channels, 1);
            assert_eq!(info.sample_rate, 44100);
        }
    }
    assert!(bank.shot_path("plain", 1).unwrap().ends_with("shot.plain.1.wav"));
    assert!(bank.shot_path("suppressed", 4).unwrap().ends_with("shot.suppressed.1.wav"));
    assert!(bank.reload_path(1).is_none());

    let temp = TempRoot::new("badwav");
    fs::write(temp.path().join("bad.wav"), b"not a wav").unwrap();
    assert!(validate_wav(&temp.path().join("bad.wav")).is_err());
    fs::write(temp.path().join("short.wav"), b"RIFFxxxxWAVE").unwrap();
    assert!(validate_wav(&temp.path().join("short.wav")).is_err());
}

#[test]
fn sidearm_and_reload_assets_are_preferred_when_present() {
    let temp = TempRoot::new("extra-sounds");
    make_package(temp.path());
    let sidearm = temp.path().join("SideArmSounds");
    let reloads = temp.path().join("PistolReloads");
    write_valid_wav(&sidearm.join("sidearm.1.wav"));
    write_valid_wav(&sidearm.join("sidearm.2.wav"));
    write_valid_wav(&reloads.join("reload.1.wav"));
    fs::write(reloads.join("broken.wav"), b"broken").unwrap();

    let bank = SoundBank::load(temp.path(), None);
    assert_eq!(bank.sidearm.len(), 2);
    assert_eq!(bank.reloads.len(), 1);
    let first = bank.shot_path("plain", 1).unwrap();
    let second = bank.shot_path("plain", 2).unwrap();
    let third = bank.shot_path("plain", 3).unwrap();
    assert!(first.ends_with("SideArmSounds/sidearm.1.wav"));
    assert!(second.ends_with("SideArmSounds/sidearm.2.wav"));
    assert_eq!(first, third);
    assert!(bank.reload_path(1).unwrap().ends_with("PistolReloads/reload.1.wav"));

    let mut items = BTreeMap::new();
    items.insert("muzzle".to_string(), "muzzle.suppressor".to_string());
    assert_eq!(shot_case(&items), "suppressed");
    items.insert("muzzle".to_string(), "muzzle.compensator".to_string());
    assert_eq!(shot_case(&items), "compensated");
    items.insert("muzzle".to_string(), "muzzle.none".to_string());
    items.insert("barrel".to_string(), "barrel.long".to_string());
    assert_eq!(shot_case(&items), "long-barrel");
    items.clear();
    assert_eq!(shot_case(&items), "plain");
}

#[test]
fn runtime_applies_loadout_through_fake_host() {
    let temp = TempRoot::new("apply");
    make_package(temp.path());
    let mut host = FakeHost::normal("1.3.1", WeaponState::stock(7, 30));
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);

    let log = host.log_text();
    assert!(log.contains("Bolt-On native"), "{log}");
    assert!(log.contains("game version 1.3.1 supported"), "{log}");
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
    assert!(host.models[0].1.ends_with("assets/models/guns/rifle.glb"));
    assert!(host.models[0].1.is_absolute());

    // The toggle key restores the weapon, once per press.
    let toggle = DEFAULT_KEYS[1];
    host.set_key(toggle, true);
    runtime.tick(&mut host);
    assert_eq!(host.restores, vec![7]);
    assert!(host.log_text().contains("toggle: off"));
    runtime.tick(&mut host);
    assert_eq!(host.restores, vec![7]);
    // Release and press again applies the loadout again.
    host.set_key(toggle, false);
    runtime.tick(&mut host);
    host.set_key(toggle, true);
    runtime.tick(&mut host);
    assert_eq!(host.writes.len(), 2);
    assert!(host.log_text().contains("toggle: on"));
}

#[test]
fn shot_and_reload_events_play_sounds() {
    let temp = TempRoot::new("sounds");
    make_package(temp.path());
    let reloads = temp.path().join("PistolReloads");
    write_valid_wav(&reloads.join("reload.1.wav"));
    let mut host = FakeHost::normal("1.3.1", WeaponState::stock(7, 30));
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_SHOT);
    host.events.push_back(EVENT_RELOAD);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host); // shot 1
    runtime.tick(&mut host); // shot 2
    runtime.tick(&mut host); // reload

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
    // The shipped loadout has a suppressor, so the suppressed case plays.
    assert!(shots[0].0.ends_with("shot.suppressed.1.wav"));
    assert!(shots[1].0.ends_with("shot.suppressed.2.wav"));
    assert!(reload_plays[0].0.ends_with("PistolReloads/reload.1.wav"));
    assert_eq!(shots[0].2, 1.0);
    assert_eq!(reload_plays[0].2, 1.0);
}

#[test]
fn version_mismatch_logs_and_disables_hooks() {
    let temp = TempRoot::new("version");
    make_package(temp.path());
    let mut host = FakeHost::normal("9.9.9", WeaponState::stock(7, 30));
    host.events.push_back(EVENT_SHOT);
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(log.contains("game version 9.9.9 does not match 1.3.1"), "{log}");
    assert!(log.contains("hooks off, game keeps running"), "{log}");
    assert!(host.writes.is_empty());
    assert!(host.sounds.is_empty());
    assert!(host.models.is_empty());
    assert!(runtime.hooks_enabled == false);

    assert!(game_version_supported("1.3.1"));
    assert!(game_version_supported("1.3.1-amd-rc.3"));
    assert!(!game_version_supported("1.3.0"));
    assert!(!game_version_supported(""));
}

#[test]
fn missing_or_unsupported_hooks_degrade_safely() {
    let temp = TempRoot::new("degrade");
    make_package(temp.path());
    let mut host = FakeHost {
        version: Some("1.3.1".to_string()),
        equipped: Some(WeaponState::stock(7, 30)),
        has_weapon: false,
        has_sound: false,
        has_model: false,
        has_events: false,
        ..FakeHost::default()
    };
    let mut runtime = runtime_for(temp.path(), &mut host);
    runtime.tick(&mut host);
    let log = host.log_text();
    assert!(log.contains("weapon hook not provided"), "{log}");
    assert!(log.contains("sound hook not provided"), "{log}");
    assert!(log.contains("model hook not provided"), "{log}");
    assert!(log.contains("event hook not provided"), "{log}");
    assert!(host.writes.is_empty());

    // A hook that answers UNSUPPORTED logs once and the game keeps running.
    let mut host2 = FakeHost::normal("1.3.1", WeaponState::stock(7, 30));
    host2.read_error = Some(UNSUPPORTED);
    host2.sound_error = Some(UNSUPPORTED);
    host2.model_error = Some(UNSUPPORTED);
    let mut runtime2 = runtime_for(temp.path(), &mut host2);
    runtime2.tick(&mut host2);
    assert!(host2.log_text().contains("weapon hook unsupported"));
    assert!(host2.writes.is_empty());

    // No save or process stop: another tick still works without panicking.
    runtime2.tick(&mut host2);

    // Read returns NO_WEAPON: wait, do not write.
    let mut host3 = FakeHost::normal("1.3.1", WeaponState::stock(7, 30));
    host3.equipped = None;
    let mut runtime3 = runtime_for(temp.path(), &mut host3);
    runtime3.tick(&mut host3);
    assert!(host3.writes.is_empty());
    host3.equipped = Some(WeaponState::stock(11, 12));
    runtime3.tick(&mut host3);
    assert_eq!(host3.writes.len(), 1);
    assert_eq!(host3.writes[0].weapon_id, 11);
    assert!(host3.writes[0].rounds >= 12);

    // A failed restore logs and keeps the game going.
    let mut host4 = FakeHost::normal("1.3.1", WeaponState::stock(7, 30));
    let mut runtime4 = runtime_for(temp.path(), &mut host4);
    runtime4.tick(&mut host4);
    host4.restore_error = Some(5);
    host4.set_key(DEFAULT_KEYS[1], true);
    runtime4.tick(&mut host4);
    assert!(host4.log_text().contains("restore failed"));
}

#[test]
fn key_actions_open_editor_and_reload_config() {
    let temp = TempRoot::new("keys-actions");
    make_package(temp.path());
    let keys_path = temp.path().join("bolt-on-keys.ini");
    fs::write(
        &keys_path,
        "open_editor = F1\ntoggle = F2\nreload = F3\nbad = F4\n",
    )
    .unwrap();
    let mut host = FakeHost::normal("1.3.1", WeaponState::stock(7, 30));
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), Some(keys_path), &mut host);
    runtime.tick(&mut host);
    assert!(host.log_text().contains("keybind file"));
    assert!(host.log_text().contains("unknown action `bad`"));

    // Open editor key writes the loadout and plan to the log.
    host.set_key(0x70, true);
    runtime.tick(&mut host);
    assert!(host.log_text().contains("editor: loadout: family rifle"));
    host.set_key(0x70, false);

    // Rewrite config.toml: only the suppressor. Reload applies it.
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
        runtime.loadout.as_ref().unwrap().config.items.get("muzzle").unwrap(),
        "muzzle.suppressor"
    );
}

#[test]
fn weapon_switch_restores_old_and_applies_new() {
    let temp = TempRoot::new("weapon-switch");
    make_package(temp.path());
    let mut host = FakeHost::normal("1.3.1", WeaponState::stock(7, 30));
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
fn model_family_mapping_matches_the_editor() {
    assert_eq!(model_for_family("pistol"), Some("carbine"));
    assert_eq!(model_for_family("smg"), Some("carbine"));
    assert_eq!(model_for_family("rifle"), Some("rifle"));
    assert_eq!(model_for_family("sniper"), Some("marksman"));
    assert_eq!(model_for_family("lmg"), Some("marksman"));
    assert_eq!(model_for_family("shotgun"), Some("marksman"));
    assert_eq!(model_for_family("unknown"), None);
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
    let keys = bolt_on_mod::config::load_keybinds(Some(&path));
    assert!(keys.from_file);
    assert_eq!(keys.keys, [0x70, b'G' as u32, 0x72]);
    let missing = bolt_on_mod::config::load_keybinds(Some(&temp.path().join("none.ini")));
    assert_eq!(missing.keys, DEFAULT_KEYS);
    assert!(!missing.from_file);
}

#[test]
fn entry_rejects_null_or_wrong_abi_without_crashing() {
    assert_eq!(bolt_on_mod::larphook_mod_entry(std::ptr::null()), 0);
    let mut api = LarphookHostApi {
        abi_version: 2,
        struct_size: 88,
        user: std::ptr::null_mut(),
        game_version: std::ptr::null(),
        log: None,
        weapon_read: None,
        weapon_write: None,
        weapon_restore: None,
        sound_play: None,
        model_swap: None,
        poll_events: None,
        key_down: None,
    };
    assert_eq!(bolt_on_mod::larphook_mod_entry(&api), 0);
    api.abi_version = 1;
    api.struct_size = 16;
    assert_eq!(bolt_on_mod::larphook_mod_entry(&api), 0);
}
