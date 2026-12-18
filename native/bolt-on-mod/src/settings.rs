// SPDX-License-Identifier: GPL-3.0-or-later
//! Bolt-On's tab in BBC-mods' in-game Mod Settings screen.
//!
//! Tab: "Bolt-On". All controls are switches, saved in `mods.ini` by BBC-mods:
//! * `bolt_on.attachments`    - attachments on/off
//! * `bolt_on.spawn_parts`    - spawned attachment objects on/off (fault switch)
//! * `bolt_on.sounds`         - shot and reload sounds on/off
//! * `bolt_on.keybinds`       - keybinds on/off
//! * `bolt_on.set_config`     - active set: config.toml
//! * `bolt_on.set_stock`      - active set: stock
//! * `bolt_on.set_quiet`      - active set: Quiet rifle
//! * `bolt_on.set_long_range` - active set: Long-range rifle
//! * `bolt_on.open_editor`    - open the attachment editor (momentary)
//! * `bolt_on.run_selfcheck`  - start the part self-check (momentary)
//! * `bolt_on.stop_selfcheck` - stop a running self-check (momentary)
//! * `bolt_on.dump_model_boxes` - dump every model box (momentary)
//! * `bolt_on.stop_model_box_dump` - stop a running model box dump (momentary)
//!
//! The four set switches are mutually exclusive: the last one switched on is
//! the active set, so it survives a restart through `mods.ini`.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::sdk::PluginApi;

pub const GROUP: &str = "Bolt-On";
pub const KEY_ATTACHMENTS: &str = "bolt_on.attachments";
pub const KEY_SPAWN_PARTS: &str = "bolt_on.spawn_parts";
pub const KEY_SOUNDS: &str = "bolt_on.sounds";
pub const KEY_KEYBINDS: &str = "bolt_on.keybinds";
pub const KEY_SET_CONFIG: &str = "bolt_on.set_config";
pub const KEY_SET_STOCK: &str = "bolt_on.set_stock";
pub const KEY_SET_QUIET: &str = "bolt_on.set_quiet";
pub const KEY_SET_LONG_RANGE: &str = "bolt_on.set_long_range";
pub const KEY_OPEN_EDITOR: &str = "bolt_on.open_editor";
pub const KEY_EDITOR_NEXT_SLOT: &str = "bolt_on.editor_next_slot";
pub const KEY_EDITOR_NEXT_PART: &str = "bolt_on.editor_next_part";
pub const KEY_EDITOR_STAGE_PART: &str = "bolt_on.editor_stage_part";
pub const KEY_EDITOR_REMOVE_PART: &str = "bolt_on.editor_remove_part";
pub const KEY_RUN_SELFCHECK: &str = "bolt_on.run_selfcheck";
pub const KEY_STOP_SELFCHECK: &str = "bolt_on.stop_selfcheck";
pub const KEY_DUMP_BOXES: &str = "bolt_on.dump_model_boxes";
pub const KEY_STOP_DUMP_BOXES: &str = "bolt_on.stop_model_box_dump";
pub const SET_SWITCH_KEYS: [&str; 4] = [
    KEY_SET_CONFIG,
    KEY_SET_STOCK,
    KEY_SET_QUIET,
    KEY_SET_LONG_RANGE,
];
pub const SET_SWITCH_LABELS: [&str; 4] = [
    "Config file set",
    "Stock set",
    "Quiet rifle set",
    "Long-range rifle set",
];

static ATTACHMENTS: AtomicBool = AtomicBool::new(true);
static SPAWN_PARTS: AtomicBool = AtomicBool::new(true);
static SOUNDS: AtomicBool = AtomicBool::new(true);
static KEYBINDS: AtomicBool = AtomicBool::new(true);
static SET_INDEX: AtomicUsize = AtomicUsize::new(0);
static EDITOR_REQUESTED: AtomicBool = AtomicBool::new(false);
static EDITOR_NEXT_SLOT: AtomicBool = AtomicBool::new(false);
static EDITOR_NEXT_PART: AtomicBool = AtomicBool::new(false);
static EDITOR_STAGE_PART: AtomicBool = AtomicBool::new(false);
static EDITOR_REMOVE_PART: AtomicBool = AtomicBool::new(false);
static SELFCHECK_REQUESTED: AtomicBool = AtomicBool::new(false);
static SELFCHECK_STOP_REQUESTED: AtomicBool = AtomicBool::new(false);
static BOXDUMP_REQUESTED: AtomicBool = AtomicBool::new(false);
static BOXDUMP_STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn attachments() -> bool {
    ATTACHMENTS.load(Ordering::Acquire)
}

pub fn set_attachments(on: bool) {
    ATTACHMENTS.store(on, Ordering::Release);
}

pub fn spawn_parts() -> bool {
    SPAWN_PARTS.load(Ordering::Acquire)
}

pub fn set_spawn_parts(on: bool) {
    SPAWN_PARTS.store(on, Ordering::Release);
}

pub fn sounds() -> bool {
    SOUNDS.load(Ordering::Acquire)
}

pub fn set_sounds(on: bool) {
    SOUNDS.store(on, Ordering::Release);
}

pub fn keybinds() -> bool {
    KEYBINDS.load(Ordering::Acquire)
}

pub fn set_keybinds(on: bool) {
    KEYBINDS.store(on, Ordering::Release);
}

pub fn set_index() -> usize {
    SET_INDEX.load(Ordering::Acquire)
}

pub fn set_set_index(index: usize) {
    SET_INDEX.store(crate::sets::clamp_set(index), Ordering::Release);
}

/// Take a pending "open the attachment editor" request. The switch acts like
/// a button: its getter always reads off, and one click queues one open.
pub fn take_editor_request() -> bool {
    EDITOR_REQUESTED.swap(false, Ordering::AcqRel)
}

pub fn take_editor_next_slot() -> bool {
    EDITOR_NEXT_SLOT.swap(false, Ordering::AcqRel)
}

pub fn take_editor_next_part() -> bool {
    EDITOR_NEXT_PART.swap(false, Ordering::AcqRel)
}

/// Queue one Mod Settings fallback control for the editor session.
pub fn request_editor_next_slot() {
    EDITOR_NEXT_SLOT.store(true, Ordering::Release);
}

pub fn request_editor_next_part() {
    EDITOR_NEXT_PART.store(true, Ordering::Release);
}

pub fn request_editor_stage_part() {
    EDITOR_STAGE_PART.store(true, Ordering::Release);
}

pub fn request_editor_remove_part() {
    EDITOR_REMOVE_PART.store(true, Ordering::Release);
}

pub fn take_editor_stage_part() -> bool {
    EDITOR_STAGE_PART.swap(false, Ordering::AcqRel)
}

pub fn take_editor_remove_part() -> bool {
    EDITOR_REMOVE_PART.swap(false, Ordering::AcqRel)
}

/// Queue one self-check start. Momentary switch and keybind both use this.
pub fn request_selfcheck() {
    SELFCHECK_REQUESTED.store(true, Ordering::Release);
}

/// Take a pending self-check start request.
pub fn take_selfcheck_request() -> bool {
    SELFCHECK_REQUESTED.swap(false, Ordering::AcqRel)
}

/// Ask a running self-check to stop safely.
pub fn request_selfcheck_stop() {
    SELFCHECK_STOP_REQUESTED.store(true, Ordering::Release);
}

/// Take a pending self-check stop request.
pub fn take_selfcheck_stop() -> bool {
    SELFCHECK_STOP_REQUESTED.swap(false, Ordering::AcqRel)
}

/// Queue one model box dump start. Momentary switch and keybind both use this.
pub fn request_box_dump() {
    BOXDUMP_REQUESTED.store(true, Ordering::Release);
}

/// Take a pending model box dump start request.
pub fn take_box_dump_request() -> bool {
    BOXDUMP_REQUESTED.swap(false, Ordering::AcqRel)
}

/// Ask a running model box dump to stop safely.
pub fn request_box_dump_stop() {
    BOXDUMP_STOP_REQUESTED.store(true, Ordering::Release);
}

/// Take a pending model box dump stop request.
pub fn take_box_dump_stop() -> bool {
    BOXDUMP_STOP_REQUESTED.swap(false, Ordering::AcqRel)
}

pub fn reset() {
    crate::user_settings::reset();
    ATTACHMENTS.store(true, Ordering::Release);
    SPAWN_PARTS.store(true, Ordering::Release);
    SOUNDS.store(true, Ordering::Release);
    KEYBINDS.store(true, Ordering::Release);
    SET_INDEX.store(0, Ordering::Release);
    EDITOR_REQUESTED.store(false, Ordering::Release);
    EDITOR_NEXT_SLOT.store(false, Ordering::Release);
    EDITOR_NEXT_PART.store(false, Ordering::Release);
    EDITOR_STAGE_PART.store(false, Ordering::Release);
    EDITOR_REMOVE_PART.store(false, Ordering::Release);
    SELFCHECK_REQUESTED.store(false, Ordering::Release);
    SELFCHECK_STOP_REQUESTED.store(false, Ordering::Release);
    BOXDUMP_REQUESTED.store(false, Ordering::Release);
    BOXDUMP_STOP_REQUESTED.store(false, Ordering::Release);
}

extern "C" fn get_attachments() -> bool {
    attachments()
}

extern "C" fn set_attachments_cb(on: bool) {
    set_attachments(on);
}

extern "C" fn get_spawn_parts() -> bool {
    spawn_parts()
}

extern "C" fn set_spawn_parts_cb(on: bool) {
    set_spawn_parts(on);
}

extern "C" fn get_sounds() -> bool {
    sounds()
}

extern "C" fn set_sounds_cb(on: bool) {
    set_sounds(on);
}

extern "C" fn get_keybinds() -> bool {
    keybinds()
}

extern "C" fn set_keybinds_cb(on: bool) {
    set_keybinds(on);
}

extern "C" fn get_open_editor() -> bool {
    false
}

extern "C" fn set_open_editor_cb(on: bool) {
    if on {
        EDITOR_REQUESTED.store(true, Ordering::Release);
    }
}

extern "C" fn get_run_selfcheck() -> bool {
    false
}

extern "C" fn set_run_selfcheck_cb(on: bool) {
    if on {
        request_selfcheck();
    }
}

extern "C" fn get_stop_selfcheck() -> bool {
    false
}

extern "C" fn set_stop_selfcheck_cb(on: bool) {
    if on {
        request_selfcheck_stop();
    }
}

extern "C" fn get_dump_boxes() -> bool {
    false
}

extern "C" fn set_dump_boxes_cb(on: bool) {
    if on {
        request_box_dump();
    }
}

extern "C" fn get_stop_dump_boxes() -> bool {
    false
}

extern "C" fn set_stop_dump_boxes_cb(on: bool) {
    if on {
        request_box_dump_stop();
    }
}

extern "C" fn get_editor_action() -> bool {
    false
}

extern "C" fn set_editor_next_slot_cb(on: bool) {
    if on {
        EDITOR_NEXT_SLOT.store(true, Ordering::Release);
    }
}

extern "C" fn set_editor_next_part_cb(on: bool) {
    if on {
        EDITOR_NEXT_PART.store(true, Ordering::Release);
    }
}

extern "C" fn set_editor_stage_part_cb(on: bool) {
    if on {
        EDITOR_STAGE_PART.store(true, Ordering::Release);
    }
}

extern "C" fn set_editor_remove_part_cb(on: bool) {
    if on {
        EDITOR_REMOVE_PART.store(true, Ordering::Release);
    }
}

macro_rules! set_switch {
    ($index:expr, $get_name:ident, $set_name:ident) => {
        extern "C" fn $get_name() -> bool {
            set_index() == $index
        }

        extern "C" fn $set_name(on: bool) {
            if on {
                set_set_index($index);
            }
            // Switching the active set switch off keeps one set active.
        }
    };
}

set_switch!(0, get_set_config, set_set_config);
set_switch!(1, get_set_stock, set_set_stock);
set_switch!(2, get_set_quiet, set_set_quiet);
set_switch!(3, get_set_long_range, set_set_long_range);

/// Register the Bolt-On tab through BBC-mods' C-ABI SDK. BBC-mods applies the
/// saved `mods.ini` values at once by calling each setter.
pub fn register(api: &mut dyn PluginApi) {
    api.register_switch(
        GROUP,
        KEY_ATTACHMENTS,
        "Attachments",
        "Apply the fitted parts and their weapon stat changes to the equipped gun.",
        get_attachments,
        set_attachments_cb,
    );
    api.register_switch(
        GROUP,
        KEY_SPAWN_PARTS,
        "Spawn attachment objects",
        "Create one CObject per fitted part and move it with the gun; turn off if it faults.",
        get_spawn_parts,
        set_spawn_parts_cb,
    );
    api.register_switch(
        GROUP,
        KEY_SOUNDS,
        "Shot and reload sounds",
        "Play the mod's WAV files for shots and reloads instead of staying quiet.",
        get_sounds,
        set_sounds_cb,
    );
    api.register_switch(
        GROUP,
        KEY_KEYBINDS,
        "Keybinds",
        "Use settings.ini [keys] (bolt-on-keys.ini fills missing actions; F1 open editor, F2 toggle, F3 reload).",
        get_keybinds,
        set_keybinds_cb,
    );
    api.register_switch(
        GROUP,
        KEY_SET_CONFIG,
        SET_SWITCH_LABELS[0],
        "Use the loadout in config.toml as the active attachment set.",
        get_set_config,
        set_set_config,
    );
    api.register_switch(
        GROUP,
        KEY_SET_STOCK,
        SET_SWITCH_LABELS[1],
        "Use the stock loadout (no parts) as the active attachment set.",
        get_set_stock,
        set_set_stock,
    );
    api.register_switch(
        GROUP,
        KEY_SET_QUIET,
        SET_SWITCH_LABELS[2],
        "Use the Quiet rifle loadout as the active attachment set.",
        get_set_quiet,
        set_set_quiet,
    );
    api.register_switch(
        GROUP,
        KEY_SET_LONG_RANGE,
        SET_SWITCH_LABELS[3],
        "Use the Long-range rifle loadout as the active attachment set.",
        get_set_long_range,
        set_set_long_range,
    );
    api.register_switch(
        GROUP,
        KEY_OPEN_EDITOR,
        "Open attachment editor",
        "Open the Bolt-On attachment editor over the game. Pick a slot and a part; Esc closes it.",
        get_open_editor,
        set_open_editor_cb,
    );
    api.register_switch(
        GROUP,
        KEY_RUN_SELFCHECK,
        "Run self-check",
        "Walk all 58 non-stock parts on the held gun, write logs\\bolt-on-selfcheck.log, then restore your loadout. Press F5 to start or stop.",
        get_run_selfcheck,
        set_run_selfcheck_cb,
    );
    api.register_switch(
        GROUP,
        KEY_STOP_SELFCHECK,
        "Stop self-check",
        "Stop a running self-check safely, free its test objects and restore your loadout.",
        get_stop_selfcheck,
        set_stop_selfcheck_cb,
    );
    api.register_switch(
        GROUP,
        KEY_DUMP_BOXES,
        "Dump model boxes",
        "Look up every catalog model and sound.rs gun model box through LookupModelByKey, write logs\\bolt-on-model-boxes.json and .txt, then stop. Safe: 121 model cap, 50 ms delay between lookups. Press F7 to start or stop.",
        get_dump_boxes,
        set_dump_boxes_cb,
    );
    api.register_switch(
        GROUP,
        KEY_STOP_DUMP_BOXES,
        "Stop model box dump",
        "Stop a running model box dump safely and keep the rows already read.",
        get_stop_dump_boxes,
        set_stop_dump_boxes_cb,
    );
    api.register_switch(
        GROUP,
        KEY_EDITOR_NEXT_SLOT,
        "Editor fallback: next slot",
        "Fallback editor without the window: move through all 14 slots (Muzzle, Barrel, Optic, Underbarrel, Laser, Magazine, Stock, Ammo, Charm, Paint, Bipod, Bayonet, Flashlight, Launcher). The chosen slot is logged in bolt-on.log.",
        get_editor_action,
        set_editor_next_slot_cb,
    );
    api.register_switch(
        GROUP,
        KEY_EDITOR_NEXT_PART,
        "Editor fallback: next part",
        "Fallback editor without the window: move through every part in the chosen slot. Same catalogue, fit rules and conflicts as the editor window.",
        get_editor_action,
        set_editor_next_part_cb,
    );
    api.register_switch(
        GROUP,
        KEY_EDITOR_STAGE_PART,
        "Editor fallback: stage part",
        "Fallback editor without the window: stage the chosen part, write config.toml and make the Config file set active.",
        get_editor_action,
        set_editor_stage_part_cb,
    );
    api.register_switch(
        GROUP,
        KEY_EDITOR_REMOVE_PART,
        "Editor fallback: remove part",
        "Fallback editor without the window: remove the part in the chosen slot and write config.toml.",
        get_editor_action,
        set_editor_remove_part_cb,
    );
}
