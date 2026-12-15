// SPDX-License-Identifier: GPL-3.0-or-later
//! Bolt-On's tab in BBC-mods' in-game Mod Settings screen.
//!
//! Tab: "Bolt-On". Switches and one choice, saved in `mods.ini` by BBC-mods:
//! * `bolt_on.attachments` - attachments on/off
//! * `bolt_on.sounds`      - shot and reload sounds on/off
//! * `bolt_on.keybinds`    - keybinds on/off
//! * `bolt_on.set`         - which attachment set is active

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::sdk::{CValuesFn, CValuesPush, PluginApi};
use crate::sets::SET_NAMES;

pub const GROUP: &str = "Bolt-On";
pub const KEY_ATTACHMENTS: &str = "bolt_on.attachments";
pub const KEY_SOUNDS: &str = "bolt_on.sounds";
pub const KEY_KEYBINDS: &str = "bolt_on.keybinds";
pub const KEY_SET: &str = "bolt_on.set";

static ATTACHMENTS: AtomicBool = AtomicBool::new(true);
static SOUNDS: AtomicBool = AtomicBool::new(true);
static KEYBINDS: AtomicBool = AtomicBool::new(true);
static SET_INDEX: AtomicUsize = AtomicUsize::new(0);

pub fn attachments() -> bool {
    ATTACHMENTS.load(Ordering::Acquire)
}

pub fn set_attachments(on: bool) {
    ATTACHMENTS.store(on, Ordering::Release);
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

pub fn reset() {
    ATTACHMENTS.store(true, Ordering::Release);
    SOUNDS.store(true, Ordering::Release);
    KEYBINDS.store(true, Ordering::Release);
    SET_INDEX.store(0, Ordering::Release);
}

extern "C" fn get_attachments() -> bool {
    attachments()
}

extern "C" fn set_attachments_cb(on: bool) {
    set_attachments(on);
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

extern "C" fn get_set_choice() -> usize {
    set_index()
}

extern "C" fn set_set_choice(index: usize) {
    set_set_index(index);
}

extern "C" fn set_values(ctx: *mut c_void, push: CValuesPush) {
    for name in SET_NAMES {
        push(ctx, name.as_ptr(), name.len());
    }
}

/// Register the Bolt-On tab through BBC-mods' C-ABI SDK. BBC-mods applies the
/// saved `mods.ini` value at once by calling each setter.
pub fn register(api: &mut dyn PluginApi) {
    let switch_values: CValuesFn = set_values;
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
        "Use bolt-on-keys.ini (F1 summary, F2 toggle, F3 reload).",
        get_keybinds,
        set_keybinds_cb,
    );
    api.register_choice(
        GROUP,
        KEY_SET,
        "Attachment set",
        "Choose which attachment set is active: config.toml, stock, Quiet rifle or Long-range rifle.",
        switch_values,
        get_set_choice,
        set_set_choice,
    );
}
