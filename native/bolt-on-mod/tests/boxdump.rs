// SPDX-License-Identifier: GPL-3.0-or-later
//! Model box dump tests without the game: fake LookupModelByKey results,
//! missing and panicking models, JSON and text shape, the stop switch, the
//! second-run guard, the keybind and a normal session with the dump off.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use bolt_on_mod::boxdump;
use bolt_on_mod::config::DEFAULT_KEYS;
use bolt_on_mod::host::{Host, LogLevel, ModelBoxLookup};
use bolt_on_mod::model_key;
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
            "bolt-on-boxdump-test-{}-{}-{}",
            std::process::id(),
            name,
            id
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        fs::write(
            path.join("config.toml"),
            "family = \"rifle\"\nrounds = 30\n[items]\n",
        )
        .unwrap();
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

struct FakeHost {
    logs: Vec<(LogLevel, String)>,
    now_ms: u64,
    lookups: Vec<u64>,
    missing: BTreeSet<u64>,
    panic_key: Option<u64>,
    next_index: u32,
    keys: BTreeSet<u32>,
}

impl FakeHost {
    fn new() -> Self {
        Self {
            logs: Vec::new(),
            now_ms: 1_000,
            lookups: Vec::new(),
            missing: BTreeSet::new(),
            panic_key: None,
            next_index: 1,
            keys: BTreeSet::new(),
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
        false
    }

    fn has_sound_hook(&self) -> bool {
        false
    }

    fn has_model_hook(&self) -> bool {
        false
    }

    fn has_event_hook(&self) -> bool {
        true
    }

    fn weapon_read(&mut self) -> Result<Option<WeaponState>, i32> {
        Ok(None)
    }

    fn weapon_write(&mut self, _state: &WeaponState) -> Result<(), i32> {
        Ok(())
    }

    fn weapon_restore(&mut self, _weapon_id: u32) -> Result<(), i32> {
        Ok(())
    }

    fn sound_play(
        &mut self,
        _path: &Path,
        _channel: bolt_on_mod::host::SoundChannel,
        _volume: f32,
    ) -> Result<(), i32> {
        Ok(())
    }

    fn model_swap(
        &mut self,
        _weapon_id: u32,
        _model: &bolt_on_mod::host::ModelSwap,
    ) -> Result<(), i32> {
        Ok(())
    }

    fn poll_events(&mut self) -> u32 {
        0
    }

    fn key_down(&mut self, vk: u32) -> bool {
        self.keys.contains(&vk)
    }

    fn named_models(&mut self) -> Vec<model_key::NamedModel> {
        model_key::game_model_catalog()
    }

    fn lookup_model_box(&mut self, model_key: u64) -> Option<ModelBoxLookup> {
        self.lookups.push(model_key);
        if self.panic_key == Some(model_key) {
            panic!("fake LookupModelByKey panic");
        }
        if self.missing.contains(&model_key) {
            return None;
        }
        let index = self.next_index;
        self.next_index += 1;
        Some(ModelBoxLookup {
            model_index: index,
            handle: 0x7FF6_0000_0000 + index as u64,
            bounds: Some(GunBounds {
                min: [-0.05, -0.02, -0.02],
                max: [0.05, 0.02, 0.02],
            }),
        })
    }

    fn now_ms(&mut self) -> u64 {
        self.now_ms
    }

    fn game_build(&mut self) -> String {
        "LarpCity boxdump test build".to_string()
    }
}

fn json_path(root: &Path) -> PathBuf {
    root.join("logs").join(boxdump::DUMP_JSON_FILE)
}

fn text_path(root: &Path) -> PathBuf {
    root.join("logs").join(boxdump::DUMP_TEXT_FILE)
}

fn run_until_files(runtime: &mut Runtime, host: &mut FakeHost, root: &Path) {
    for _ in 0..500 {
        if json_path(root).is_file() && text_path(root).is_file() {
            return;
        }
        host.now_ms += boxdump::STEP_DELAY_MS;
        runtime.tick(host);
    }
    panic!(
        "dump did not finish; lookups {}; log:\n{}",
        host.lookups.len(),
        host.log_text()
    );
}

fn row_chunk<'a>(json: &'a str, name: &str) -> &'a str {
    let needle = format!("\"name\": \"{name}\"");
    let start = json
        .find(&needle)
        .unwrap_or_else(|| panic!("row {name} not found"));
    let end = json[start..]
        .find("\n    }")
        .map(|offset| start + offset + 6)
        .unwrap_or(json.len());
    &json[start..end]
}

#[test]
fn dump_names_are_capped_at_the_full_catalog_and_sound_models() {
    const _: () = assert!(boxdump::STEP_DELAY_MS > 0);
    const _: () = assert!(boxdump::MAX_TIME_MS > 0);
    let names = boxdump::dump_names();
    assert_eq!(names.len(), 121);
    assert_eq!(names.len(), boxdump::MAX_MODELS);
}

#[test]
fn dump_writes_json_and_text_and_keeps_going_on_missing_models() {
    let _guard = lock_settings();
    let temp = TempRoot::new("missing");
    let mut host = FakeHost::new();
    let missing = [
        "w_at_pi_suppressor_01",
        "w_at_ar_mag_01a",
        "w_pi_klose_01",
    ];
    for name in missing {
        host.missing.insert(model_key::model_key64(name));
    }
    host.panic_key = Some(model_key::model_key64("w_at_suppressor_02"));
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);

    settings::request_box_dump();
    runtime.tick(&mut host);
    run_until_files(&mut runtime, &mut host, temp.path());

    assert_eq!(host.lookups.len(), 121, "not every name was looked up");
    let json = fs::read_to_string(json_path(temp.path())).unwrap();
    let text = fs::read_to_string(text_path(temp.path())).unwrap();
    assert!(json.starts_with('{'));
    assert!(json.contains("\"schema_version\": 1"));
    assert!(json.contains("\"planned\": 121"));
    assert!(json.contains("\"checked\": 121"));
    assert!(json.contains("\"found\": 117"));
    assert!(json.contains("\"missing\": 4"));
    assert!(json.contains("\"stopped\": false"));
    assert!(json.contains("\"stop_reason\": null"));
    assert_eq!(json.matches("\"name\":").count(), 121, "JSON row count differs");

    let found = row_chunk(&json, "w_at_pi_suppressor_02");
    assert!(found.contains("\"found\": true"), "{found}");
    assert!(found.contains("\"min\": [-0.05, -0.02, -0.02]"), "{found}");
    assert!(found.contains("\"max\": [0.05, 0.02, 0.02]"), "{found}");
    assert!(found.contains("\"model_index\":"), "{found}");
    assert!(found.contains("\"handle\": \"0x"), "{found}");
    assert!(found.contains("\"timestamp\": \"20"), "{found}");
    let missing_row = row_chunk(&json, "w_at_pi_suppressor_01");
    assert!(missing_row.contains("\"found\": false"), "{missing_row}");
    assert!(missing_row.contains("\"min\": null"), "{missing_row}");
    assert!(missing_row.contains("\"max\": null"), "{missing_row}");
    assert!(missing_row.contains("\"model_index\": null"), "{missing_row}");
    assert!(missing_row.contains("\"handle\": null"), "{missing_row}");
    let panicked = row_chunk(&json, "w_at_suppressor_02");
    assert!(panicked.contains("\"found\": false"), "{panicked}");

    assert!(text.contains("Bolt-On model box dump"));
    assert!(text.contains("planned: 121  checked: 121  found: 117  missing: 4  stopped: no"));
    assert_eq!(
        text.lines().filter(|line| line.starts_with("name ")).count(),
        121,
        "text row count differs"
    );
    assert!(text.contains("name w_at_pi_suppressor_02  key 0x"));
    assert!(text.contains("found  box min [-0.0500, -0.0200, -0.0200]"));
    assert!(text.contains("model_index "));
    assert!(text.contains("handle 0x"));
    assert!(text.contains("timestamp 20"));
    assert!(text.contains("name w_at_pi_suppressor_01  key 0x"));
    assert!(text.contains("not found  timestamp 20"));

    let dump_logs: Vec<&str> = host
        .logs
        .iter()
        .filter(|(_, message)| message.starts_with("model box dump:"))
        .map(|(_, message)| message.as_str())
        .collect();
    assert_eq!(dump_logs.len(), 1, "expected one dump log line: {dump_logs:?}");
    assert!(dump_logs[0].contains("121 of 121 names checked, 117 found, 4 missing"));
    assert!(dump_logs[0].contains(boxdump::DUMP_JSON_FILE));
    assert!(dump_logs[0].contains(boxdump::DUMP_TEXT_FILE));
    assert!(!host.log_text().contains("name w_at_pi_suppressor_01"));
}

#[test]
fn dump_off_does_not_look_up_models_or_write_files() {
    let _guard = lock_settings();
    let temp = TempRoot::new("off");
    let mut host = FakeHost::new();
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    for _ in 0..10 {
        host.now_ms += 100;
        runtime.tick(&mut host);
    }
    assert!(host.lookups.is_empty(), "dump off still looked up models");
    assert!(!host.log_text().contains("model box dump:"));
    assert!(!json_path(temp.path()).exists());
    assert!(!text_path(temp.path()).exists());
}

#[test]
fn dump_second_run_is_guarded_and_the_stop_switch_writes_partial_rows() {
    let _guard = lock_settings();
    let temp = TempRoot::new("guard");
    let mut host = FakeHost::new();
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);

    settings::request_box_dump();
    runtime.tick(&mut host);
    for _ in 0..5 {
        host.now_ms += boxdump::STEP_DELAY_MS;
        runtime.tick(&mut host);
    }
    let before = host.lookups.len();
    settings::request_box_dump();
    host.now_ms += boxdump::STEP_DELAY_MS;
    runtime.tick(&mut host);
    assert_eq!(host.lookups.len(), before + 1, "second request restarted the dump");
    assert!(host
        .log_text()
        .contains("model box dump: already running; start request ignored"));

    settings::request_box_dump_stop();
    host.now_ms += boxdump::STEP_DELAY_MS;
    runtime.tick(&mut host);
    let json = fs::read_to_string(json_path(temp.path())).unwrap();
    let text = fs::read_to_string(text_path(temp.path())).unwrap();
    assert!(json.contains("\"stopped\": true"), "{json}");
    assert!(json.contains("\"stop_reason\": \"stop switch\""), "{json}");
    assert!(json.contains("\"checked\": "), "{json}");
    assert!(text.contains("stopped: yes"), "{text}");
    assert!(text.contains("stop reason: stop switch"), "{text}");
    assert!(host
        .log_text()
        .contains("model box dump:") && host.log_text().contains("stopped (stop switch)"));
    let stopped_at = host.lookups.len();
    for _ in 0..5 {
        host.now_ms += boxdump::STEP_DELAY_MS;
        runtime.tick(&mut host);
    }
    assert_eq!(host.lookups.len(), stopped_at, "dump continued after stop");
}

#[test]
fn dump_write_failure_logs_error_and_keeps_running() {
    let _guard = lock_settings();
    let temp = TempRoot::new("write-fail");
    fs::create_dir_all(text_path(temp.path())).unwrap();
    let mut host = FakeHost::new();
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);

    settings::request_box_dump();
    runtime.tick(&mut host);
    for _ in 0..500 {
        if host.log_text().contains("write failed") {
            break;
        }
        host.now_ms += boxdump::STEP_DELAY_MS;
        runtime.tick(&mut host);
    }
    let log = host.log_text();
    assert!(log.contains("model box dump:"), "{log}");
    assert!(log.contains("write failed:"), "{log}");
    assert!(log.contains(boxdump::DUMP_TEXT_FILE), "{log}");
    assert!(json_path(temp.path()).is_file(), "JSON was not written");
    assert!(text_path(temp.path()).is_dir(), "blocked text path was replaced");
    assert!(host.log_text().contains("write failed"));
}

#[test]
fn dump_keybind_starts_and_stops_the_dump() {
    let _guard = lock_settings();
    let temp = TempRoot::new("key");
    let mut host = FakeHost::new();
    let mut runtime = make_runtime(Some(temp.path().to_path_buf()), None, &mut host);
    runtime.tick(&mut host);

    let key = DEFAULT_KEYS[4];
    host.keys.insert(key);
    runtime.tick(&mut host);
    assert!(!host.lookups.is_empty(), "F7 did not start the dump");
    host.keys.remove(&key);
    runtime.tick(&mut host);
    host.keys.insert(key);
    runtime.tick(&mut host);
    assert!(json_path(temp.path()).is_file(), "F7 stop did not write the dump");
    let json = fs::read_to_string(json_path(temp.path())).unwrap();
    assert!(json.contains("\"stopped\": true"), "{json}");
}
