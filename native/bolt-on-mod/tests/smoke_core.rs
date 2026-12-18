// SPDX-License-Identifier: GPL-3.0-or-later
//! Drive the DLL smoke exports on the host platform without loading the DLL.
//! This checks the shared fake host, 54-part walk, self-check and box dump
//! sequence before the Windows stub host runs the same calls.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use bolt_on_mod::smoke::{
    bolt_on_smoke_busy, bolt_on_smoke_clear_parts, bolt_on_smoke_editor_action,
    bolt_on_smoke_editor_fallback_begin, bolt_on_smoke_init, bolt_on_smoke_last_error,
    bolt_on_smoke_live_objects, bolt_on_smoke_note_selfcheck, bolt_on_smoke_part_count,
    bolt_on_smoke_restore_config, bolt_on_smoke_select_part, bolt_on_smoke_set_key,
    bolt_on_smoke_shutdown, bolt_on_smoke_sound_check, bolt_on_smoke_tick, SmokeEngineTable,
    ENGINE_FLAG_EVENTS,
    ENGINE_FLAG_MODEL, ENGINE_FLAG_SOUND, ENGINE_FLAG_WEAPON, SMOKE_ENGINE_MAGIC,
    SMOKE_ENGINE_VERSION,
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn write_package(root: &Path) {
    fs::create_dir_all(root.join("assets/sounds/base")).unwrap();
    for name in ["shot.wav", "reload.wav"] {
        fs::copy(
            repo_root().join("assets/sounds/base").join(name),
            root.join("assets/sounds/base").join(name),
        )
        .unwrap();
    }
    let clip_dir = root.join("assets/attachment_sounds");
    fs::create_dir_all(&clip_dir).unwrap();
    fs::copy(
        repo_root().join("sound-clips/attachment_sounds/Duke 556_suppressor.wav"),
        clip_dir.join("Duke 556_suppressor.wav"),
    )
    .unwrap();
    fs::copy(repo_root().join("config.toml"), root.join("config.toml")).unwrap();
    fs::copy(
        repo_root().join("config-attachment-models.toml"),
        root.join("config-attachment-models.toml"),
    )
    .unwrap();
    fs::copy(
        repo_root().join("bolt-on-keys.ini"),
        root.join("bolt-on-keys.ini"),
    )
    .unwrap();
}

fn check(code: i32, stage: &str) {
    if code != 0 {
        let mut buffer = [0u8; 512];
        let count = bolt_on_smoke_last_error(buffer.as_mut_ptr(), buffer.len());
        let detail = String::from_utf8_lossy(&buffer[..count.min(buffer.len() - 1)]).into_owned();
        panic!("{stage} failed (code {code}): {detail}");
    }
}

fn press_key(vk: u32) {
    check(bolt_on_smoke_set_key(vk, 1), "set key down");
    check(bolt_on_smoke_tick(2), "tick after key down");
    check(bolt_on_smoke_set_key(vk, 0), "set key up");
    check(bolt_on_smoke_tick(2), "tick after key up");
}

#[test]
fn smoke_core_walks_all_parts_selfcheck_and_boxdump() {
    // A null C ABI table is refused with a clear error and no panic.
    assert_eq!(
        bolt_on_smoke_init(
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null()
        ),
        1
    );
    let mut error = [0u8; 128];
    let count = bolt_on_smoke_last_error(error.as_mut_ptr(), error.len());
    let text = String::from_utf8_lossy(&error[..count.min(error.len() - 1)]);
    assert!(text.contains("null pointer"), "{text}");

    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let temp = std::env::temp_dir().join(format!(
        "bolt-on-smoke-core-{}-{}-{}",
        std::process::id(),
        "seq",
        id
    ));
    let _ = fs::remove_dir_all(&temp);
    let root = temp.join("mods").join("BoltOn");
    let logs = temp.join("logs");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&logs).unwrap();
    write_package(&root);
    let log_path = logs.join("bolt-on.log");

    let root_w = wide(root.to_str().unwrap());
    let log_w = wide(log_path.to_str().unwrap());
    let table = SmokeEngineTable {
        magic: SMOKE_ENGINE_MAGIC,
        version: SMOKE_ENGINE_VERSION,
        weapon_id: 7,
        rounds: 30,
        lookup_model_index: 1,
        flags: ENGINE_FLAG_WEAPON | ENGINE_FLAG_SOUND | ENGINE_FLAG_MODEL | ENGINE_FLAG_EVENTS,
        gun_model_key: 0x1234_5678_9ABC_DEF0,
        lookup_handle: 0x0050_0000,
    };
    check(
        bolt_on_smoke_init(root_w.as_ptr(), log_w.as_ptr(), &table),
        "init",
    );
    check(bolt_on_smoke_tick(32), "warm-up ticks");

    press_key(0x72); // F3 reload
    check(bolt_on_smoke_sound_check(), "sound check");

    // Editor fallback staging controls.
    check(
        bolt_on_smoke_editor_fallback_begin(),
        "editor fallback begin",
    );
    for action in 0..=3 {
        check(bolt_on_smoke_editor_action(action), "editor action");
        check(bolt_on_smoke_tick(2), "editor tick");
    }
    check(bolt_on_smoke_restore_config(), "restore after editor");
    check(bolt_on_smoke_tick(4), "tick after editor");

    let count = bolt_on_smoke_part_count();
    assert_eq!(count, 58);
    for index in 0..count {
        check(bolt_on_smoke_select_part(index), "select part");
        check(bolt_on_smoke_tick(8), "tick after select");
        assert!(
            bolt_on_smoke_live_objects() > 0,
            "part {index} equipped but no objects spawned"
        );
        check(bolt_on_smoke_clear_parts(), "clear parts");
        check(bolt_on_smoke_tick(8), "tick after clear");
        assert_eq!(
            bolt_on_smoke_live_objects(),
            0,
            "part {index} unequipped but objects stayed live"
        );
    }
    check(bolt_on_smoke_restore_config(), "restore after parts");
    check(bolt_on_smoke_tick(8), "tick after restore");

    press_key(0x74); // F5 self-check
    let mut guard = 0;
    while bolt_on_smoke_busy() & 1 != 0 {
        guard += 1;
        assert!(guard < 300, "self-check did not finish");
        check(bolt_on_smoke_tick(50), "tick while selfcheck");
    }
    check(bolt_on_smoke_note_selfcheck(), "note self-check");

    press_key(0x76); // F7 box dump
    let mut guard = 0;
    while bolt_on_smoke_busy() & 2 != 0 {
        guard += 1;
        assert!(guard < 120, "box dump did not finish");
        check(bolt_on_smoke_tick(50), "tick while boxdump");
    }
    check(bolt_on_smoke_tick(4), "tick after boxdump");

    let bits = bolt_on_smoke_shutdown();
    assert_eq!(bits, 0, "shutdown checks failed with bits {bits:#x}");

    let log = fs::read_to_string(&log_path).unwrap();
    assert!(log.contains("starting as a BBC-mods plugin"), "{log}");
    assert!(log.contains("reload: keys "), "{log}");
    assert!(log.contains("editor fallback: Saved "), "{log}");
    assert!(log.contains("editor fallback: Removed "), "{log}");
    assert!(
        log.contains("smoke: one shot event = one sound_play with one clip"),
        "{log}"
    );
    assert!(
        log.contains("summary: 58 of 58 parts spawned, 101 of 101 recipe models spawned, 0 errors"),
        "{log}"
    );
    assert!(
        log.contains("test objects left: 0; loadout restored: yes"),
        "{log}"
    );
    assert!(
        log.contains("model box dump: 121 of 121 names checked, 121 found, 0 missing"),
        "{log}"
    );
    assert!(!log.contains("[error]"), "{log}");

    let _ = fs::remove_dir_all(&temp);
}
