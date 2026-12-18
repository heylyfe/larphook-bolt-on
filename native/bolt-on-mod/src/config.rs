// SPDX-License-Identifier: GPL-3.0-or-later
//! Keybind parsing, `config.toml` (small TOML subset) parsing, the planner and
//! the weapon state builder. The numbers and rules match the editor catalogue.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::catalogue::{Item, CONFLICTS, FAMILIES, ITEMS, SLOTS};
use crate::stats;
use crate::weapon::{
    WeaponState, SLOT_NAME_MAX, STAT_COUNT, WEAPON_EQUIPPED, WEAPON_SLOTS_VALID, WEAPON_STATS_VALID,
};

pub const ACTION_OPEN_EDITOR: usize = 0;
pub const ACTION_TOGGLE: usize = 1;
pub const ACTION_RELOAD: usize = 2;
pub const ACTION_SELFCHECK: usize = 3;
pub const ACTION_DUMP_BOXES: usize = 4;
pub const ACTION_QUICK_CYCLE: usize = 5;
pub const ACTION_STATS_READOUT: usize = 6;
pub const ACTION_COUNT: usize = 7;
pub const ACTION_NAMES: [&str; ACTION_COUNT] = [
    "open_editor",
    "toggle",
    "reload",
    "selfcheck",
    "dump_boxes",
    "quick_cycle",
    "stats_readout",
];

/// Built-in defaults: F1, F2, F3, F5, F7, F9 and F10. F8 is fixed for mod
/// on/off. `settings.ini` lists the core keys; optional keys keep these
/// defaults and can be added back by name. BBC-mods mods use F4 (First Person)
/// and F6 (Custom Radio play/pause). F9 is the quick-test part cycle and F10
/// writes the stats readout to the log; if the game overlay uses either key,
/// rebind `quick_cycle` or `stats_readout` in `settings.ini` `[keys]` (or the
/// fallback `bolt-on-keys.ini`). Letters, digits, arrows and F are game
/// controls. These defaults do not clash with those.
pub const DEFAULT_KEYS: [u32; ACTION_COUNT] = [0x70, 0x71, 0x72, 0x74, 0x76, 0x78, 0x79];

/// Built-in keys used while the attachment editor window is open. The core
/// editor keys are listed in `settings.ini` `[keys]`; optional extras keys keep
/// these defaults and can be added back by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorKeys {
    pub up: u32,
    pub down: u32,
    pub left: u32,
    pub right: u32,
    pub stage: u32,
    pub remove: u32,
    pub compare: u32,
    pub photo: u32,
    pub card: u32,
    pub background: u32,
    pub save: u32,
    pub escape: u32,
    pub zoom_in: u32,
    pub zoom_out: u32,
}

/// Every editor action name in keybind files. All bindable actions share one
/// key space so two actions never fire from the same key press.
pub const EDITOR_ACTION_NAMES: [&str; 14] = [
    "editor_up",
    "editor_down",
    "editor_left",
    "editor_right",
    "editor_stage",
    "editor_remove",
    "editor_compare",
    "editor_photo",
    "editor_card",
    "editor_background",
    "editor_save",
    "editor_escape",
    "editor_zoom_in",
    "editor_zoom_out",
];

impl Default for EditorKeys {
    fn default() -> Self {
        Self {
            up: 0x26,
            down: 0x28,
            left: 0x25,
            right: 0x27,
            stage: 0x0D,
            remove: 0x08,
            compare: 0x43,
            photo: 0x50,
            card: 0x4C,
            background: 0x42,
            save: 0x53,
            escape: 0x1B,
            zoom_in: 0xBB,
            zoom_out: 0xBD,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyBinds {
    pub keys: [u32; ACTION_COUNT],
    pub editor: EditorKeys,
    /// Optional 64-bit model key for one stand-in attachment object. `None`
    /// uses the gun's own model key, so the pipeline can be seen first.
    pub stand_in_model: Option<u64>,
    pub warnings: Vec<String>,
    pub from_file: bool,
}

impl Default for KeyBinds {
    fn default() -> Self {
        Self {
            keys: DEFAULT_KEYS,
            editor: EditorKeys::default(),
            stand_in_model: None,
            warnings: Vec::new(),
            from_file: false,
        }
    }
}

/// Parse a decimal or `0x` hexadecimal 64-bit model key.
pub fn parse_model_key(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("auto")
        || trimmed.eq_ignore_ascii_case("gun")
    {
        return None;
    }
    let clean = trimmed.replace('_', "");
    if let Some(hex) = clean
        .strip_prefix("0x")
        .or_else(|| clean.strip_prefix("0X"))
    {
        u64::from_str_radix(hex, 16).ok()
    } else {
        clean.parse::<u64>().ok()
    }
}

/// Parse a Win32 virtual-key name. Returns `None` for an unknown name.
pub fn parse_vk(name: &str) -> Option<u32> {
    let upper = name.trim().to_ascii_uppercase();
    if upper.is_empty() {
        return None;
    }
    if upper.len() == 1 {
        let b = upper.as_bytes()[0];
        if b.is_ascii_alphanumeric() {
            return Some(b as u32);
        }
    }
    let fixed = match upper.as_str() {
        "SPACE" => Some(0x20),
        "ENTER" | "RETURN" => Some(0x0D),
        "TAB" => Some(0x09),
        "ESC" | "ESCAPE" => Some(0x1B),
        "BACKSPACE" => Some(0x08),
        "SHIFT" => Some(0x10),
        "CTRL" | "CONTROL" => Some(0x11),
        "ALT" => Some(0x12),
        "UP" => Some(0x26),
        "DOWN" => Some(0x28),
        "LEFT" => Some(0x25),
        "RIGHT" => Some(0x27),
        "PAGEUP" => Some(0x21),
        "PAGEDOWN" => Some(0x22),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "INSERT" => Some(0x2D),
        "DELETE" => Some(0x2E),
        "+" | "PLUS" => Some(0xBB),
        "-" | "MINUS" => Some(0xBD),
        _ => None,
    };
    if fixed.is_some() {
        return fixed;
    }
    if let Some(rest) = upper.strip_prefix('F') {
        if let Ok(n) = rest.parse::<u32>() {
            if (1..=24).contains(&n) {
                return Some(0x6F + n);
            }
        }
    }
    if let Some(rest) = upper.strip_prefix("0X") {
        if !rest.is_empty() && rest.len() <= 2 {
            if let Ok(v) = u32::from_str_radix(rest, 16) {
                if (1..=0xFE).contains(&v) {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_quote = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            in_quote = !in_quote;
        } else if !in_quote && (b == b'#' || b == b';') {
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn push_key_conflicts(out: &mut KeyBinds) {
    for (i, name_i) in ACTION_NAMES.iter().enumerate() {
        for (j, name_j) in ACTION_NAMES.iter().enumerate().skip(i + 1) {
            if out.keys[i] == out.keys[j] {
                out.warnings.push(format!(
                    "keybinds: `{name_i}` and `{name_j}` both use key 0x{:02X}",
                    out.keys[i]
                ));
            }
        }
    }
}

/// Return the other action that already owns `vk`, if any. Editor and global
/// keys share one key space.
fn key_owner(out: &KeyBinds, vk: u32, skip_action: &str) -> Option<&'static str> {
    for (index, name) in ACTION_NAMES.iter().enumerate() {
        if *name != skip_action && out.keys[index] == vk {
            return Some(name);
        }
    }
    for name in EDITOR_ACTION_NAMES.iter() {
        if *name == skip_action {
            continue;
        }
        if editor_key_for_name(&out.editor, name) == Some(vk) {
            return Some(name);
        }
    }
    None
}

/// Apply one action assignment to `out` and remember that the action was set.
/// F8 is fixed for mod on/off: `mod_toggle` must be F8, and no other action
/// may use it.
fn apply_keybind(
    out: &mut KeyBinds,
    provided: &mut BTreeSet<String>,
    action: &str,
    key_text: &str,
    label: &str,
    check_clash: bool,
) {
    let action = action.trim().to_ascii_lowercase();
    let key_text = key_text.trim();
    if action == "stand_in_model" {
        provided.insert(action);
        if key_text.is_empty()
            || key_text.eq_ignore_ascii_case("auto")
            || key_text.eq_ignore_ascii_case("gun")
        {
            out.stand_in_model = None;
        } else {
            match parse_model_key(key_text) {
                Some(key) if key != 0 => out.stand_in_model = Some(key),
                _ => out.warnings.push(format!(
                    "{label}: bad model key `{key_text}` for `stand_in_model`; keeping the gun model key"
                )),
            }
        }
        return;
    }
    if action == "mod_toggle" {
        provided.insert(action);
        match parse_vk(key_text) {
            Some(0x77) => {}
            Some(_) => out.warnings.push(format!(
                "{label}: `mod_toggle` is fixed to F8 (0x77); keeping F8"
            )),
            None => out.warnings.push(format!(
                "{label}: unknown key `{key_text}` for `mod_toggle`; keeping F8"
            )),
        }
        return;
    }
    if action.starts_with("editor_") {
        if editor_key_for_name(&out.editor, &action).is_none() {
            out.warnings
                .push(format!("{label}: unknown action `{}`", action.trim()));
            return;
        }
        provided.insert(action.clone());
        let Some(vk) = parse_vk(key_text) else {
            out.warnings.push(format!(
                "{label}: unknown key `{key_text}` for `{action}`; keeping default"
            ));
            return;
        };
        if vk == 0x77 {
            out.warnings.push(format!(
                "{label}: `{action}` cannot use F8 (0x77); keeping default"
            ));
            return;
        }
        if check_clash {
            if let Some(owner) = key_owner(out, vk, &action) {
                out.warnings.push(format!(
                    "{label}: `{action}` cannot use key 0x{vk:02X} (`{owner}` already uses it); keeping default"
                ));
                return;
            }
        }
        set_editor_key(&mut out.editor, &action, vk);
        return;
    }
    let Some(index) = ACTION_NAMES.iter().position(|name| *name == action) else {
        out.warnings
            .push(format!("{label}: unknown action `{}`", action.trim()));
        return;
    };
    provided.insert(action.clone());
    let Some(vk) = parse_vk(key_text) else {
        out.warnings.push(format!(
            "{label}: unknown key `{key_text}` for `{action}`; keeping default"
        ));
        return;
    };
    if vk == 0x77 {
        out.warnings.push(format!(
            "{label}: `{action}` cannot use F8 (0x77); keeping default"
        ));
        return;
    }
    if check_clash {
        if let Some(owner) = key_owner(out, vk, &action) {
            out.warnings.push(format!(
                "{label}: `{action}` cannot use key 0x{vk:02X} (`{owner}` already uses it); keeping default"
            ));
            return;
        }
    }
    out.keys[index] = vk;
}

/// Parse the plain fallback keybind file. Unknown actions and bad keys are
/// warnings; the default for that action stays in place.
pub fn parse_keybinds(text: &str) -> KeyBinds {
    let mut out = KeyBinds::default();
    let mut provided = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for (line_no, raw) in text.lines().enumerate() {
        let raw = if line_no == 0 {
            raw.strip_prefix('\u{feff}').unwrap_or(raw)
        } else {
            raw
        };
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let Some((left, right)) = line.split_once('=') else {
            out.warnings.push(format!(
                "keybinds line {}: expected action = key",
                line_no + 1
            ));
            continue;
        };
        let action = left.trim().to_ascii_lowercase();
        if !seen.insert(action.clone()) {
            out.warnings.push(format!(
                "keybinds line {}: duplicate action `{action}`; later value wins when valid",
                line_no + 1
            ));
        }
        apply_keybind(&mut out, &mut provided, left, right, "keybinds", true);
    }
    out.from_file = true;
    push_key_conflicts(&mut out);
    out
}

/// Parse the `[keys]` section from `settings.ini` text. Only lines inside
/// `[keys]` are read here; other sections belong to the settings parser.
fn parse_settings_keys(
    text: &str,
    out: &mut KeyBinds,
    provided: &mut BTreeSet<String>,
) {
    let mut in_keys = false;
    let mut seen = BTreeSet::new();
    for (line_no, raw) in text.lines().enumerate() {
        let raw = if line_no == 0 {
            raw.strip_prefix('\u{feff}').unwrap_or(raw)
        } else {
            raw
        };
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            if line.ends_with(']') && line.len() >= 2 {
                in_keys = line[1..line.len() - 1].trim().eq_ignore_ascii_case("keys");
            } else {
                in_keys = false;
                out.warnings.push(format!(
                    "keybinds: settings.ini [keys] line {}: bad section header `{line}`; ignored",
                    line_no + 1
                ));
            }
            continue;
        }
        if !in_keys {
            continue;
        }
        let Some((left, right)) = line.split_once('=') else {
            out.warnings.push(format!(
                "keybinds: settings.ini [keys] line {}: expected action = key",
                line_no + 1
            ));
            continue;
        };
        let action = left.trim().to_ascii_lowercase();
        if !seen.insert(action.clone()) {
            out.warnings.push(format!(
                "keybinds: settings.ini [keys] line {}: duplicate action `{action}`; later value wins when valid",
                line_no + 1
            ));
        }
        apply_keybind(
            out,
            provided,
            left,
            right,
            "keybinds: settings.ini [keys]",
            true,
        );
    }
}

fn parse_fallback_keys(
    text: &str,
    out: &mut KeyBinds,
    provided: &mut BTreeSet<String>,
) {
    // Parse into a temporary set so only actions missing from settings.ini
    // are copied. Lines for actions already set in settings.ini are ignored.
    // Clashes are checked when a missing action is merged into `out`, so a
    // fallback default that settings.ini rebound does not cause a false clash.
    let mut temp = KeyBinds::default();
    let mut temp_provided = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for (line_no, raw) in text.lines().enumerate() {
        let raw = if line_no == 0 {
            raw.strip_prefix('\u{feff}').unwrap_or(raw)
        } else {
            raw
        };
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let Some((left, right)) = line.split_once('=') else {
            temp.warnings.push(format!(
                "keybinds: fallback line {}: expected action = key",
                line_no + 1
            ));
            continue;
        };
        let action = left.trim().to_ascii_lowercase();
        if provided.contains(&action) {
            continue;
        }
        if !seen.insert(action.clone()) {
            temp.warnings.push(format!(
                "keybinds: fallback line {}: duplicate action `{action}`; later value wins when valid",
                line_no + 1
            ));
        }
        apply_keybind(
            &mut temp,
            &mut temp_provided,
            left,
            right,
            "keybinds: fallback",
            false,
        );
    }
    for action in &temp_provided {
        if provided.contains(action) {
            continue;
        }
        if let Some(index) = ACTION_NAMES.iter().position(|name| *name == action) {
            let candidate = temp.keys[index];
            if let Some(owner) = key_owner(out, candidate, action) {
                out.warnings.push(format!(
                    "keybinds: fallback: `{action}` cannot use key 0x{candidate:02X} (`{owner}` already uses it); keeping default"
                ));
                continue;
            }
            out.keys[index] = candidate;
            provided.insert(action.clone());
        } else if action.starts_with("editor_") {
            let Some(candidate) = editor_key_for_name(&temp.editor, action) else {
                continue;
            };
            if let Some(owner) = key_owner(out, candidate, action) {
                out.warnings.push(format!(
                    "keybinds: fallback: `{action}` cannot use key 0x{candidate:02X} (`{owner}` already uses it); keeping default"
                ));
                continue;
            }
            if let Some(dst) = editor_key_mut(&mut out.editor, action) {
                *dst = candidate;
                provided.insert(action.clone());
            }
        } else if action == "stand_in_model" {
            out.stand_in_model = temp.stand_in_model;
            provided.insert(action.clone());
        } else if action == "mod_toggle" {
            provided.insert(action.clone());
        }
    }
    out.warnings.extend(temp.warnings);
}

fn editor_key_for_name(keys: &EditorKeys, action: &str) -> Option<u32> {
    Some(match action {
        "editor_up" => keys.up,
        "editor_down" => keys.down,
        "editor_left" => keys.left,
        "editor_right" => keys.right,
        "editor_stage" => keys.stage,
        "editor_remove" => keys.remove,
        "editor_compare" => keys.compare,
        "editor_photo" => keys.photo,
        "editor_card" => keys.card,
        "editor_background" => keys.background,
        "editor_save" => keys.save,
        "editor_escape" => keys.escape,
        "editor_zoom_in" => keys.zoom_in,
        "editor_zoom_out" => keys.zoom_out,
        _ => return None,
    })
}

fn editor_key_mut<'a>(keys: &'a mut EditorKeys, action: &str) -> Option<&'a mut u32> {
    Some(match action {
        "editor_up" => &mut keys.up,
        "editor_down" => &mut keys.down,
        "editor_left" => &mut keys.left,
        "editor_right" => &mut keys.right,
        "editor_stage" => &mut keys.stage,
        "editor_remove" => &mut keys.remove,
        "editor_compare" => &mut keys.compare,
        "editor_photo" => &mut keys.photo,
        "editor_card" => &mut keys.card,
        "editor_background" => &mut keys.background,
        "editor_save" => &mut keys.save,
        "editor_escape" => &mut keys.escape,
        "editor_zoom_in" => &mut keys.zoom_in,
        "editor_zoom_out" => &mut keys.zoom_out,
        _ => return None,
    })
}

/// Parse `settings.ini` `[keys]` first, then read the fallback keybind text
/// only for actions that are missing from `[keys]`. Final key conflicts are
/// checked across the merged result.
pub fn parse_keybinds_merged(settings_text: &str, fallback_text: Option<&str>) -> KeyBinds {
    let mut out = KeyBinds::default();
    let mut provided = BTreeSet::new();
    parse_settings_keys(settings_text, &mut out, &mut provided);
    if let Some(fallback_text) = fallback_text {
        parse_fallback_keys(fallback_text, &mut out, &mut provided);
    }
    out.from_file = true;
    push_key_conflicts(&mut out);
    out
}

/// Load keybinds with `settings.ini` `[keys]` as the primary place and
/// `fallback_path` (`bolt-on-keys.ini`) only for actions missing there.
pub fn load_keybinds_from_settings(
    settings_path: Option<&Path>,
    fallback_path: Option<&Path>,
) -> KeyBinds {
    let settings_text = match settings_path {
        Some(path) if path.is_file() => match std::fs::read_to_string(path) {
            Ok(text) => Some(text),
            Err(error) => {
                let mut out = KeyBinds::default();
                out.warnings.push(format!(
                    "keybinds: cannot read {}: {error}",
                    path.display()
                ));
                out
                    .warnings
                    .push("keybinds: using defaults".to_string());
                return out;
            }
        },
        _ => None,
    };
    let fallback_text = match fallback_path {
        Some(path) if path.is_file() => match std::fs::read_to_string(path) {
            Ok(text) => Some(text),
            Err(error) => {
                let mut out = KeyBinds::default();
                out.warnings.push(format!(
                    "keybinds: cannot read {}: {error}",
                    path.display()
                ));
                return out;
            }
        },
        _ => None,
    };
    match (settings_text, fallback_text) {
        (None, None) => {
            let mut out = KeyBinds::default();
            match fallback_path {
                Some(path) => out.warnings.push(format!(
                    "keybinds: file not found at {}; using defaults",
                    path.display()
                )),
                None => out
                    .warnings
                    .push("keybinds: no keybind file; using defaults".to_string()),
            }
            out
        }
        (settings, fallback) => {
            parse_keybinds_merged(settings.as_deref().unwrap_or(""), fallback.as_deref())
        }
    }
}

fn set_editor_key(keys: &mut EditorKeys, action: &str, vk: u32) -> bool {
    match action {
        "editor_up" => keys.up = vk,
        "editor_down" => keys.down = vk,
        "editor_left" => keys.left = vk,
        "editor_right" => keys.right = vk,
        "editor_stage" => keys.stage = vk,
        "editor_remove" => keys.remove = vk,
        "editor_compare" => keys.compare = vk,
        "editor_photo" => keys.photo = vk,
        "editor_card" => keys.card = vk,
        "editor_background" => keys.background = vk,
        "editor_save" => keys.save = vk,
        "editor_escape" => keys.escape = vk,
        "editor_zoom_in" => keys.zoom_in = vk,
        "editor_zoom_out" => keys.zoom_out = vk,
        _ => return false,
    }
    true
}

/// Load only the fallback keybind file. Kept for old callers and tests;
/// `load_keybinds_from_settings` is the runtime path.
pub fn load_keybinds(path: Option<&Path>) -> KeyBinds {
    let Some(path) = path else {
        let mut out = KeyBinds::default();
        out.warnings
            .push("keybinds: no keybind file; using defaults".to_string());
        return out;
    };
    if !path.is_file() {
        let mut out = KeyBinds::default();
        out.warnings.push(format!(
            "keybinds: file not found at {}; using defaults",
            path.display()
        ));
        return out;
    }
    match std::fs::read_to_string(path) {
        Ok(text) => parse_keybinds(&text),
        Err(error) => {
            let mut out = KeyBinds::default();
            out.warnings
                .push(format!("keybinds: cannot read {}: {error}", path.display()));
            out
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GunEntry {
    pub name: String,
    pub class: String,
    pub slots: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoadoutConfig {
    pub family: String,
    pub gun: Option<String>,
    pub rounds: Option<f64>,
    /// Slot name -> item id, in the order read from the file.
    pub items: BTreeMap<String, String>,
    /// Every gun name in the `[guns]` table, in file order, with its slots.
    pub guns: Vec<GunEntry>,
    /// Optional game display name -> gun id map from `[gun_ids]`.
    pub gun_ids: BTreeMap<String, String>,
    /// Optional per-optic zoom overrides from `[optic_zoom]`.
    pub optic_zoom: BTreeMap<String, f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub stats: [f32; STAT_COUNT],
    pub price: i64,
    pub rounds: Option<u32>,
    /// Sum of the non-optic part effects on the four menu bars.
    pub game_effect: stats::GameEffect,
}

#[derive(Clone, Debug)]
pub struct LoadedLoadout {
    pub config: LoadoutConfig,
    pub plan: Plan,
}

pub fn slot_index(slot: &str) -> Option<usize> {
    SLOTS.iter().position(|name| *name == slot)
}

pub fn item_by_id(id: &str) -> Option<&'static Item> {
    ITEMS.iter().find(|item| item.id == id)
}

pub fn field_index(name: &str) -> Option<usize> {
    match name {
        "damage" => Some(0),
        "rate" => Some(1),
        "recoil" => Some(2),
        "spread" => Some(3),
        "range" => Some(4),
        "ads" => Some(5),
        "reload" => Some(6),
        "noise" => Some(7),
        "capacity" => Some(8),
        "move" => Some(9),
        "zoom" => Some(10),
        "pen" => Some(11),
        _ => None,
    }
}

pub fn family_allows(slot: &str, family: &str) -> bool {
    FAMILIES
        .iter()
        .find(|(name, _)| *name == slot)
        .map(|(_, families)| families.contains(&family))
        .unwrap_or(false)
}

/// True when a gun family or an explicit `[gun_slots]` slot list supports the
/// slot. Every gun that supports a slot accepts the same parts for that slot.
pub fn slot_fits_gun(slot: &str, family: &str, supported_slots: Option<&[String]>) -> bool {
    match supported_slots {
        Some(slots) => slots.iter().any(|supported| supported == slot),
        None => family_allows(slot, family),
    }
}

pub fn known_family(family: &str) -> bool {
    FAMILIES
        .iter()
        .any(|(_, families)| families.contains(&family))
}

fn parse_quoted(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.len() < 2 || !trimmed.starts_with('"') || !trimmed.ends_with('"') {
        return Err(format!("expected a quoted string, got `{trimmed}`"));
    }
    Ok(trimmed[1..trimmed.len() - 1].to_string())
}

fn parse_key(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.starts_with('"') {
        parse_quoted(trimmed)
    } else if trimmed.is_empty() {
        Err("expected a key".to_string())
    } else {
        Ok(trimmed.to_string())
    }
}

fn parse_string_array(value: &str) -> Result<Vec<String>, String> {
    let trimmed = value.trim();
    if trimmed.len() < 2 || !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return Err(format!(
            "expected a list of quoted strings, got `{trimmed}`"
        ));
    }
    let mut out = Vec::new();
    let mut rest = trimmed[1..trimmed.len() - 1].trim();
    while !rest.is_empty() {
        if !rest.starts_with('"') {
            return Err(format!("expected a quoted string in list, got `{rest}`"));
        }
        let Some(end) = rest[1..].find('"').map(|at| at + 1) else {
            return Err(format!("unterminated string in list `{trimmed}`"));
        };
        out.push(rest[1..end].to_string());
        rest = rest[end + 1..].trim_start();
        if rest.is_empty() {
            break;
        }
        let Some(after) = rest.strip_prefix(',') else {
            return Err(format!("expected a comma in list `{trimmed}`"));
        };
        rest = after.trim_start();
    }
    Ok(out)
}

/// Parse the small part of TOML that `config.toml` uses. Other tables such as
/// `[finishes]` are ignored, like the editor ignores them.
pub fn parse_config(text: &str) -> Result<LoadoutConfig, String> {
    #[derive(PartialEq)]
    enum Section {
        Top,
        Items,
        GunSlots,
        Guns,
        GunIds,
        OpticZoom,
        Other,
    }
    let mut section = Section::Top;
    let mut version: Option<u32> = None;
    let mut family: Option<String> = None;
    let mut gun: Option<String> = None;
    let mut rounds: Option<f64> = None;
    let mut items = BTreeMap::new();
    let mut class_slots: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut raw_guns: Vec<(String, String)> = Vec::new();
    let mut seen_guns = std::collections::BTreeSet::new();
    let mut seen_tables = std::collections::BTreeSet::new();
    let mut gun_ids: BTreeMap<String, String> = BTreeMap::new();
    let mut optic_zoom: BTreeMap<String, f32> = BTreeMap::new();

    for (line_no, raw) in text.lines().enumerate() {
        let raw = if line_no == 0 {
            raw.strip_prefix('\u{feff}').unwrap_or(raw)
        } else {
            raw
        };
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let name = line[1..line.len() - 1].trim();
            if matches!(
                name,
                "items" | "gun_slots" | "guns" | "gun_ids" | "optic_zoom"
            ) && !seen_tables.insert(name.to_string())
            {
                return Err(format!("config: duplicate `{name}` table"));
            }
            section = match name {
                "items" => Section::Items,
                "gun_slots" => Section::GunSlots,
                "guns" => Section::Guns,
                "gun_ids" => Section::GunIds,
                "optic_zoom" => Section::OpticZoom,
                _ => Section::Other,
            };
            continue;
        }
        let Some((left, right)) = line.split_once('=') else {
            return Err(format!("config line {}: expected key = value", line_no + 1));
        };
        let key = left.trim();
        let value = right.trim();
        match section {
            Section::Top => match key {
                "version" | "config_version" => {
                    let parsed = value.parse::<u32>().map_err(|_| {
                        format!("config line {}: version is not a number", line_no + 1)
                    })?;
                    version = Some(parsed);
                }
                "family" => family = Some(parse_quoted(value)?),
                "gun" => gun = Some(parse_quoted(value)?),
                "rounds" => {
                    let parsed = value.parse::<f64>().map_err(|_| {
                        format!("config line {}: rounds is not a number", line_no + 1)
                    })?;
                    if !parsed.is_finite() || parsed < 1.0 {
                        return Err("config: rounds must be a positive finite number".to_string());
                    }
                    rounds = Some(parsed);
                }
                _ => {}
            },
            Section::Items => {
                if slot_index(key).is_none() {
                    return Err(format!("config: unknown slot `{key}`"));
                }
                if items.contains_key(key) {
                    return Err(format!("config: duplicate item slot `{key}`"));
                }
                items.insert(key.to_string(), parse_quoted(value)?);
            }
            Section::GunSlots => {
                let class = parse_key(key)?;
                if class_slots.contains_key(&class) {
                    return Err(format!("config: duplicate gun class `{class}`"));
                }
                let slots = parse_string_array(value)
                    .map_err(|why| format!("config line {}: {why}", line_no + 1))?;
                for slot in &slots {
                    if slot_index(slot).is_none() {
                        return Err(format!("config: unknown slot `{slot}` in class `{class}`"));
                    }
                }
                class_slots.insert(class, slots);
            }
            Section::Guns => {
                let name = parse_key(key)?;
                if !seen_guns.insert(name.clone()) {
                    return Err(format!("config: duplicate gun name `{name}`"));
                }
                raw_guns.push((name, parse_quoted(value)?));
            }
            Section::GunIds => {
                let name = parse_key(key)?;
                if gun_ids.contains_key(&name) {
                    return Err(format!("config: duplicate gun id name `{name}`"));
                }
                let id = parse_quoted(value)?;
                if crate::sound::gun_name_for_id(&id).is_none() {
                    return Err(format!("config: unknown gun id `{id}` for `{name}`"));
                }
                gun_ids.insert(name, id);
            }
            Section::OpticZoom => {
                let id = parse_key(key)?;
                if optic_zoom.contains_key(&id) {
                    return Err(format!("config: duplicate optic `{id}` in [optic_zoom]"));
                }
                let Some(item) = item_by_id(&id) else {
                    return Err(format!("config: unknown optic `{id}` in [optic_zoom]"));
                };
                if item.slot != "optic" {
                    return Err(format!("config: `{id}` is not an optic"));
                }
                let parsed = value.parse::<f32>().map_err(|_| {
                    format!("config line {}: optic zoom is not a number", line_no + 1)
                })?;
                if !parsed.is_finite() || parsed <= 0.0 {
                    return Err(format!(
                        "config line {}: optic zoom must be a positive number",
                        line_no + 1
                    ));
                }
                optic_zoom.insert(id, crate::optics::clamp_zoom(parsed));
            }
            Section::Other => {}
        }
    }

    if let Some(version) = version {
        if version != 1 {
            return Err(format!(
                "config version {version} is not supported (expected 1); using stock fallback"
            ));
        }
    }
    let family = family.ok_or_else(|| "config: missing family".to_string())?;
    if !known_family(&family) {
        return Err(format!("config: unknown family `{family}`"));
    }
    let mut guns = Vec::new();
    for (name, class) in raw_guns {
        let Some(slots) = class_slots.get(&class) else {
            return Err(format!(
                "config: gun `{name}` uses class `{class}`, which has no [gun_slots] entry"
            ));
        };
        guns.push(GunEntry {
            name,
            class,
            slots: slots.clone(),
        });
    }
    for (slot, id) in &items {
        let Some(item) = item_by_id(id) else {
            return Err(format!("config: no item `{id}`"));
        };
        if item.slot != *slot {
            return Err(format!("config: `{id}` is not a {slot}"));
        }
        if !family_allows(slot, &family) {
            return Err(format!("config: `{id}` does not fit a {family}"));
        }
    }
    for (a, b) in CONFLICTS {
        if items.values().any(|id| id == a) && items.values().any(|id| id == b) {
            return Err(format!("config: {a} cannot go with {b}"));
        }
    }
    Ok(LoadoutConfig {
        family,
        gun,
        rounds,
        items,
        guns,
        gun_ids,
        optic_zoom,
    })
}

/// Match the config's gun names against the names the game exposes, ignoring
/// ASCII case. Returns the matched count and the names that never matched.
pub fn match_gun_names<'a>(guns: &'a [GunEntry], game_names: &[String]) -> (usize, Vec<&'a str>) {
    let mut matched = 0;
    let mut unmatched = Vec::new();
    for gun in guns {
        if game_names
            .iter()
            .any(|name| name.trim().eq_ignore_ascii_case(gun.name.trim()))
        {
            matched += 1;
        } else {
            unmatched.push(gun.name.as_str());
        }
    }
    (matched, unmatched)
}

impl LoadoutConfig {
    /// One line for the log.
    pub fn items_text(&self) -> String {
        items_text(&self.items)
    }
}

pub fn items_text(items: &BTreeMap<String, String>) -> String {
    if items.is_empty() {
        return "none".to_string();
    }
    items
        .iter()
        .map(|(slot, id)| format!("{slot}={id}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Keep only the fitted parts that fit `family`. This lets the same loadout
/// work on every compatible gun: a pistol keeps its muzzle and optic, and
/// skips a barrel or stock that a pistol does not take.
pub fn filter_for_family(
    items: &BTreeMap<String, String>,
    family: &str,
) -> (BTreeMap<String, String>, Vec<String>) {
    filter_for_gun(items, family, None)
}

/// Keep only the fitted parts that fit one gun's family and optional exact
/// `[gun_slots]` class slot list. Shared by the runtime, the editor and
/// self-check so every path ignores the same non-fitting selections.
pub fn filter_for_gun(
    items: &BTreeMap<String, String>,
    family: &str,
    supported_slots: Option<&[String]>,
) -> (BTreeMap<String, String>, Vec<String>) {
    let mut kept = BTreeMap::new();
    let mut skipped = Vec::new();
    for (slot, id) in items {
        let allowed = slot_index(slot).is_some()
            && item_by_id(id)
                .map(|item| item.slot == slot)
                .unwrap_or(false)
            && slot_fits_gun(slot, family, supported_slots);
        if allowed {
            kept.insert(slot.clone(), id.clone());
        } else {
            let name = if family.is_empty() { "this gun" } else { family };
            skipped.push(format!("{slot}={id} (does not fit {name})"));
        }
    }
    for (a, b) in CONFLICTS {
        if kept.values().any(|id| id == a) && kept.values().any(|id| id == b) {
            skipped.push(format!("{a} cannot go with {b}; skipped"));
            if let Some(slot) = item_by_id(a).map(|item| item.slot) {
                kept.remove(slot);
            }
        }
    }
    (kept, skipped)
}

/// One F9 quick-test step: the slot and part to fit next, plus the slot cursor
/// for the following press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuickCycleStep {
    pub slot: &'static str,
    pub item: &'static str,
    pub next_slot: usize,
}

fn item_conflicts_with(id: &str, items: &BTreeMap<String, String>) -> bool {
    for (a, b) in CONFLICTS {
        let other = if id == *a {
            *b
        } else if id == *b {
            *a
        } else {
            continue;
        };
        let other_slot = item_by_id(other).map(|item| item.slot).unwrap_or("");
        if items
            .get(other_slot)
            .is_some_and(|current| current == other)
        {
            return true;
        }
    }
    false
}

/// Non-stock parts for one slot that fit the gun family and do not conflict
/// with the rest of the loadout. The order is the catalogue order.
pub fn quick_cycle_options(
    slot: &str,
    family: &str,
    items: &BTreeMap<String, String>,
) -> Vec<&'static Item> {
    quick_cycle_options_for_families(slot, &[family], items)
}

/// Non-stock parts for one slot that fit every family in `families` and do
/// not conflict with the rest of the loadout. The order is the catalogue order.
pub fn quick_cycle_options_for_families(
    slot: &str,
    families: &[&str],
    items: &BTreeMap<String, String>,
) -> Vec<&'static Item> {
    if families.is_empty() || !families.iter().all(|family| family_allows(slot, family)) {
        return Vec::new();
    }
    ITEMS
        .iter()
        .filter(|item| {
            item.slot == slot && !is_stock_item(item.id) && !item_conflicts_with(item.id, items)
        })
        .collect()
}

/// Advance the quick-test cycle one press. It starts at `cursor` (a `SLOTS`
/// index), skips slots with no valid part for this gun, fits the next option
/// after the current one in that slot, and returns the next slot cursor.
pub fn quick_cycle_step(
    family: &str,
    items: &BTreeMap<String, String>,
    cursor: usize,
) -> Option<QuickCycleStep> {
    quick_cycle_step_for_families(&[family], items, cursor)
}

/// Advance the quick-test cycle one press, keeping only parts that fit every
/// family in `families`. The runtime passes both the held gun family and the
/// config family so a saved choice always parses on the next reload.
pub fn quick_cycle_step_for_families(
    families: &[&str],
    items: &BTreeMap<String, String>,
    cursor: usize,
) -> Option<QuickCycleStep> {
    quick_cycle_step_for_gun(families, None, items, cursor)
}

/// Advance the quick-test cycle one press, also honouring an optional exact
/// `[gun_slots]` class slot list when the held gun has one. Slots outside the
/// list are skipped even when the broad family would allow them.
pub fn quick_cycle_step_for_gun(
    families: &[&str],
    supported_slots: Option<&[String]>,
    items: &BTreeMap<String, String>,
    cursor: usize,
) -> Option<QuickCycleStep> {
    let start = cursor % SLOTS.len();
    for offset in 0..SLOTS.len() {
        let slot_index = (start + offset) % SLOTS.len();
        let slot = SLOTS[slot_index];
        if supported_slots.is_some_and(|slots| !slots.iter().any(|candidate| candidate == slot)) {
            continue;
        }
        let options = quick_cycle_options_for_families(slot, families, items);
        if options.is_empty() {
            continue;
        }
        let current = items.get(slot).map(String::as_str);
        let next_index = match current.and_then(|id| options.iter().position(|item| item.id == id))
        {
            Some(index) => (index + 1) % options.len(),
            None => 0,
        };
        return Some(QuickCycleStep {
            slot,
            item: options[next_index].id,
            next_slot: (slot_index + 1) % SLOTS.len(),
        });
    }
    None
}

/// Plan the stats in the same order and with the same rules as the editor.
/// The native runtime uses the default aim stance: the two conditional
/// effects (`braced` and `hip`) do not apply.
pub fn plan_for_items(
    items: &BTreeMap<String, String>,
    rounds_base: Option<f64>,
) -> Result<Plan, String> {
    plan_for_items_with_zoom(items, rounds_base, &BTreeMap::new())
}

/// Plan the stats with optional `[optic_zoom]` overrides. The override wins
/// over the catalogue's zoom value for the selected optic.
pub fn plan_for_items_with_zoom(
    items: &BTreeMap<String, String>,
    rounds_base: Option<f64>,
    optic_zoom: &BTreeMap<String, f32>,
) -> Result<Plan, String> {
    plan_for_items_with_effects(items, rounds_base, optic_zoom, &stats::PartEffects::default())
}

fn apply_plan_stat(stats: &mut [f32; STAT_COUNT], field: &str, value: f32) {
    let Some(index) = field_index(field) else {
        return;
    };
    if index >= 10 {
        stats[index] = value;
    } else {
        stats[index] += value;
    }
}

/// Plan the stats with optional `[optic_zoom]` overrides and tuned part
/// effects from `settings.ini`. Missing fields keep their catalogue value.
pub fn plan_for_items_with_effects(
    items: &BTreeMap<String, String>,
    rounds_base: Option<f64>,
    optic_zoom: &BTreeMap<String, f32>,
    part_effects: &stats::PartEffects,
) -> Result<Plan, String> {
    let mut stats = [100.0f32; STAT_COUNT];
    stats[10] = 1.0;
    stats[11] = 1.0;
    let mut price = 0i64;
    let mut game_effect = stats::GameEffect::ZERO;
    let mut optic_id: Option<&str> = None;
    for slot in SLOTS {
        let Some(id) = items.get(slot) else {
            continue;
        };
        let item = item_by_id(id).ok_or_else(|| format!("no item `{id}`"))?;
        price += item.price;
        game_effect = game_effect.plus(part_effects.menu_effect(id));
        let optic_can_zoom = item.slot == "optic" && !is_stock_item(id);
        if item.slot == "optic" {
            optic_id = Some(id.as_str());
        }
        for (field, value) in item.effect {
            if *field == "zoom" && !optic_can_zoom {
                continue;
            }
            let tuned = part_effects.plan_value(id, field, *value);
            apply_plan_stat(&mut stats, field, tuned);
        }
        for (field, value) in part_effects.overrides(id) {
            let Some(stat_name) = field.plan_stat_name() else {
                continue;
            };
            if stat_name == "zoom" && !optic_can_zoom {
                continue;
            }
            if item.effect.iter().any(|(builtin, _)| *builtin == stat_name) {
                continue;
            }
            apply_plan_stat(&mut stats, stat_name, value);
        }
    }
    if let Some(id) = optic_id {
        if !is_stock_item(id) {
            if let Some(zoom) = optic_zoom.get(id) {
                stats[10] = crate::optics::clamp_zoom(*zoom);
            }
        }
    }
    let rounds = rounds_base.map(|base| {
        let scaled = base * stats[8] as f64 / 100.0;
        if scaled.is_nan() {
            1
        } else if scaled >= u32::MAX as f64 {
            u32::MAX
        } else {
            scaled.floor().max(1.0) as u32
        }
    });
    Ok(Plan {
        stats,
        price,
        rounds,
        game_effect,
    })
}

pub fn plan_with_effects(
    config: &LoadoutConfig,
    part_effects: &stats::PartEffects,
) -> Result<Plan, String> {
    plan_for_items_with_effects(
        &config.items,
        config.rounds,
        &config.optic_zoom,
        part_effects,
    )
}

pub fn plan(config: &LoadoutConfig) -> Result<Plan, String> {
    plan_for_items_with_zoom(&config.items, config.rounds, &config.optic_zoom)
}

pub fn parse_and_plan(text: &str) -> Result<LoadedLoadout, String> {
    let config = parse_config(text)?;
    let plan = plan(&config)?;
    Ok(LoadedLoadout { config, plan })
}

/// Build the weapon state the mod writes: the host's baseline with the fitted
/// slots, scaled stats and magazine capacity. Stock scale is 100 for percent
/// fields, 1.0 for zoom and 1.0 for pen.
pub fn build_write_state(
    base: &WeaponState,
    plan: &Plan,
    items: &BTreeMap<String, String>,
) -> WeaponState {
    let mut out = *base;
    out.flags = base.flags | WEAPON_EQUIPPED | WEAPON_SLOTS_VALID | WEAPON_STATS_VALID;
    out.slots = [[0u8; SLOT_NAME_MAX]; crate::weapon::SLOT_COUNT];
    for (slot, id) in items {
        if let Some(index) = slot_index(slot) {
            out.set_slot_text(index, id);
        }
    }
    let finite_or = |value: f32, fallback: f32| {
        if value.is_finite() {
            value
        } else {
            fallback
        }
    };
    for index in 0..10 {
        let base_stat = finite_or(base.stats[index], 100.0).clamp(0.0, 10_000.0);
        let plan_stat = finite_or(plan.stats[index], 100.0).clamp(0.0, 10_000.0);
        out.stats[index] = (base_stat * plan_stat / 100.0).clamp(0.0, 100_000.0);
    }
    let base_zoom = finite_or(base.stats[10], 1.0).clamp(0.0, 100.0);
    let plan_zoom = finite_or(plan.stats[10], 1.0).clamp(0.0, 100.0);
    out.stats[10] = (base_zoom * plan_zoom).clamp(0.0, 100.0);
    let base_pen = finite_or(base.stats[11], 1.0).clamp(0.0, 100.0);
    let plan_pen = finite_or(plan.stats[11], 1.0).clamp(0.0, 100.0);
    out.stats[11] = (base_pen + (plan_pen - 1.0)).clamp(0.0, 100.0);
    if base.rounds > 0 {
        let plan_rounds = finite_or(plan.stats[8], 100.0).clamp(0.0, 10_000.0);
        let scaled = (base.rounds as f32 * plan_rounds / 100.0).floor().max(1.0);
        out.rounds = scaled as u32;
    } else {
        out.rounds = 0;
    }
    out.game = stats::apply_effect(base.game, plan.game_effect);
    out.accuracy_block =
        stats::scale_accuracy_block(base.accuracy_block, out.game.accuracy - base.game.accuracy);
    out.raw_damage_min =
        stats::scale_raw_damage_min(base.raw_damage_min, base.game.raw_damage, out.game.raw_damage);
    out
}

/// Stock parts are the default for a slot; `config.toml` leaves them out.
pub fn is_stock_item(item: &str) -> bool {
    item.ends_with(".none") || item.ends_with(".standard") || item.ends_with(".irons")
}

/// Replace only the `[items]` entries in an existing `config.toml` text. All
/// other sections, comments and key order stay as they are. Stock parts are
/// left out, matching the editor's `config.toml` export.
pub fn render_config_items(
    existing: &str,
    items: &BTreeMap<String, String>,
) -> Result<String, String> {
    let newline = if existing.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let had_trailing_newline = existing.ends_with('\n');
    let mut lines: Vec<String> = existing
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
        .collect();
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    let mut item_lines = Vec::new();
    for slot in SLOTS {
        let Some(id) = items.get(slot) else {
            continue;
        };
        let item = item_by_id(id).ok_or_else(|| format!("config: no item `{id}`"))?;
        if item.slot != slot {
            return Err(format!("config: `{id}` is not a {slot}"));
        }
        if is_stock_item(id) {
            continue;
        }
        if id.contains('"') || id.contains('\\') {
            return Err(format!(
                "config: item id `{id}` has an unsupported character"
            ));
        }
        item_lines.push(format!("{slot} = \"{id}\""));
    }
    let header = lines.iter().position(|line| {
        let clean = strip_comment(line).trim();
        clean.starts_with('[')
            && clean.ends_with(']')
            && clean[1..clean.len() - 1].trim() == "items"
    });
    let mut out: Vec<String> = Vec::new();
    if let Some(start) = header {
        let end = lines[start + 1..]
            .iter()
            .position(|line| {
                let clean = strip_comment(line).trim();
                clean.starts_with('[')
                    && clean.ends_with(']')
                    && clean.len() >= 2
            })
            .map(|offset| start + 1 + offset)
            .unwrap_or(lines.len());
        out.extend(lines[..=start].iter().cloned());
        for line in &lines[start + 1..end] {
            let trimmed = line.trim_start();
            if trimmed.starts_with('#') || trimmed.starts_with(';') {
                out.push(line.clone());
            }
        }
        out.extend(item_lines.clone());
        if end < lines.len() {
            if !out.last().is_some_and(|line| line.is_empty()) {
                out.push(String::new());
            }
            out.extend(lines[end..].iter().cloned());
        }
    } else if !item_lines.is_empty() {
        out = lines.clone();
        if !out.is_empty() && !out.last().is_some_and(|line| line.is_empty()) {
            out.push(String::new());
        }
        out.push("[items]".to_string());
        out.extend(item_lines.clone());
    } else {
        out = lines.clone();
    }
    let mut rendered = out.join(newline);
    if had_trailing_newline || !rendered.is_empty() {
        rendered.push_str(newline);
    }
    // Validate the whole file so a bad edit is never written to disk.
    parse_config(&rendered).map_err(|why| format!("config.toml would be invalid: {why}"))?;
    Ok(rendered)
}

/// Write the selected items back into `config.toml`, keeping every other
/// section in the file.
pub fn save_items_to_config(path: &Path, items: &BTreeMap<String, String>) -> Result<(), String> {
    let existing = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let rendered = render_config_items(&existing, items)?;
    crate::write_file_atomic(path, rendered.as_bytes())
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

#[cfg(test)]
mod keybind_tests {
    use super::*;

    #[test]
    fn settings_keys_override_and_fallback_fills_only_missing_actions() {
        let settings = "mod_enabled = 1\n[keys]\n; comment\nopen_editor = G\nreload = F11\neditor_photo = Q\nmod_toggle = F8\n";
        let fallback = "open_editor = F1\ntoggle = F2\nreload = F3\nselfcheck = F5\ndump_boxes = F7\nquick_cycle = F9\nstats_readout = F10\neditor_up = Up\neditor_photo = P\neditor_card = L\nstand_in_model = 0x1234\n";
        let keys = parse_keybinds_merged(settings, Some(fallback));
        assert!(keys.warnings.is_empty(), "{:?}", keys.warnings);
        assert_eq!(keys.keys[ACTION_OPEN_EDITOR], b'G' as u32);
        assert_eq!(keys.keys[ACTION_RELOAD], 0x7A);
        assert_eq!(keys.keys[ACTION_TOGGLE], 0x71);
        assert_eq!(keys.keys[ACTION_QUICK_CYCLE], 0x78);
        assert_eq!(keys.editor.photo, b'Q' as u32);
        assert_eq!(keys.editor.card, b'L' as u32);
        assert_eq!(keys.stand_in_model, Some(0x1234));
        assert!(keys.from_file);
    }

    #[test]
    fn old_settings_without_keys_uses_fallback_file() {
        let settings = "; old settings\nmod_enabled = 1\nonly_listed = 0\n[guns]\nDuke 556 = 1\n";
        let fallback = "open_editor = F1\ntoggle = G\nreload = F3\neditor_photo = Q\n";
        let keys = parse_keybinds_merged(settings, Some(fallback));
        assert_eq!(keys.keys[ACTION_TOGGLE], b'G' as u32);
        assert_eq!(keys.editor.photo, b'Q' as u32);
        assert_eq!(keys.keys[ACTION_SELFCHECK], 0x74);
    }

    #[test]
    fn fallback_override_of_settings_action_is_ignored() {
        let settings = "[keys]\ntoggle = G\n";
        let fallback = "toggle = F2\nreload = F12\n";
        let keys = parse_keybinds_merged(settings, Some(fallback));
        assert_eq!(keys.keys[ACTION_TOGGLE], b'G' as u32);
        assert_eq!(keys.keys[ACTION_RELOAD], 0x7B);
    }

    #[test]
    fn bad_settings_key_values_warn_and_keep_defaults_or_fallback() {
        let settings = "[keys]\nopen_editor = NOPE\ntoggle = F8\nmod_toggle = F9\nunknown_action = F4\neditor_photo = F8\n";
        let keys = parse_keybinds_merged(settings, None);
        let warnings = keys.warnings.join("\n");
        assert!(warnings.contains("unknown key `NOPE` for `open_editor`"), "{warnings}");
        assert!(warnings.contains("`toggle` cannot use F8"), "{warnings}");
        assert!(warnings.contains("`mod_toggle` is fixed to F8"), "{warnings}");
        assert!(warnings.contains("unknown action `unknown_action`"), "{warnings}");
        assert!(warnings.contains("`editor_photo` cannot use F8"), "{warnings}");
        assert_eq!(keys.keys[ACTION_OPEN_EDITOR], 0x70);
        assert_eq!(keys.keys[ACTION_TOGGLE], 0x71);
        assert_eq!(keys.editor.photo, b'P' as u32);
    }

    #[test]
    fn key_conflicts_are_rejected_with_warning_and_keep_defaults() {
        let settings = "[keys]\nopen_editor = F1\nreload = F1\neditor_photo = F1\n";
        let fallback = "quick_cycle = F10\nstats_readout = F10\n";
        let keys = parse_keybinds_merged(settings, Some(fallback));
        let warnings = keys.warnings.join("\n");
        assert!(
            warnings.contains("`reload` cannot use key 0x70 (`open_editor` already uses it)"),
            "{warnings}"
        );
        assert!(
            warnings.contains("`editor_photo` cannot use key 0x70 (`open_editor` already uses it)"),
            "{warnings}"
        );
        assert!(
            warnings.contains("`quick_cycle` cannot use key 0x79 (`stats_readout` already uses it)"),
            "{warnings}"
        );
        assert_eq!(keys.keys[ACTION_OPEN_EDITOR], 0x70);
        assert_eq!(keys.keys[ACTION_RELOAD], 0x72);
        assert_eq!(keys.editor.photo, b'P' as u32);
        assert_eq!(keys.keys[ACTION_QUICK_CYCLE], 0x78);
        assert_eq!(keys.keys[ACTION_STATS_READOUT], 0x79);
    }

    #[test]
    fn duplicate_key_actions_warn_and_last_valid_value_wins() {
        let settings = "[keys]\nopen_editor = G\nopen_editor = H\nreload = F12\nreload = NOPE\n";
        let keys = parse_keybinds_merged(settings, None);
        let warnings = keys.warnings.join("\n");
        assert!(
            warnings.contains("duplicate action `open_editor`"),
            "{warnings}"
        );
        assert!(warnings.contains("duplicate action `reload`"), "{warnings}");
        assert!(warnings.contains("unknown key `NOPE` for `reload`"), "{warnings}");
        assert_eq!(keys.keys[ACTION_OPEN_EDITOR], b'H' as u32);
        assert_eq!(keys.keys[ACTION_RELOAD], 0x7B);

        let fallback = "toggle = G\ntoggle = H\n";
        let old = parse_keybinds_merged("mod_enabled = 1\n", Some(fallback));
        assert_eq!(old.keys[ACTION_TOGGLE], b'H' as u32);
        assert!(
            old.warnings
                .iter()
                .any(|line| line.contains("duplicate action `toggle`")),
            "{:?}",
            old.warnings
        );
    }

    #[test]
    fn rejected_settings_action_does_not_fall_back_to_old_key_file() {
        let settings = "[keys]\ntoggle = F8\nopen_editor = F1\nreload = F1\n";
        let fallback = "toggle = G\nreload = F12\n";
        let keys = parse_keybinds_merged(settings, Some(fallback));
        assert_eq!(keys.keys[ACTION_TOGGLE], 0x71);
        assert_eq!(keys.keys[ACTION_RELOAD], 0x72);
        assert_eq!(keys.keys[ACTION_OPEN_EDITOR], 0x70);
    }

    #[test]
    fn editor_and_global_keys_share_one_fail_safe_key_space() {
        let settings = "[keys]\neditor_save = F3\neditor_card = C\neditor_compare = F2\n";
        let keys = parse_keybinds_merged(settings, None);
        let warnings = keys.warnings.join("\n");
        assert!(
            warnings.contains("`editor_save` cannot use key 0x72 (`reload` already uses it)"),
            "{warnings}"
        );
        assert!(
            warnings.contains("`editor_card` cannot use key 0x43 (`editor_compare` already uses it)"),
            "{warnings}"
        );
        assert!(
            warnings.contains("`editor_compare` cannot use key 0x71 (`toggle` already uses it)"),
            "{warnings}"
        );
        assert_eq!(keys.editor.save, b'S' as u32);
        assert_eq!(keys.editor.card, b'L' as u32);
        assert_eq!(keys.editor.compare, b'C' as u32);
    }

    #[test]
    fn trimmed_settings_keep_optional_defaults_and_allow_optional_overrides() {
        let settings = "mod_enabled = 1\n[keys]\nopen_editor = F1\nreload = F3\nmod_toggle = F8\nquick_cycle = F9\nstats_readout = F10\neditor_up = Up\neditor_down = Down\neditor_left = Left\neditor_right = Right\neditor_stage = Enter\neditor_remove = Backspace\neditor_compare = C\neditor_save = S\neditor_escape = Esc\n";
        let keys = parse_keybinds_merged(settings, None);
        assert!(keys.warnings.is_empty(), "{:?}", keys.warnings);
        assert_eq!(keys.keys, DEFAULT_KEYS);
        assert_eq!(keys.editor, EditorKeys::default());

        let with_optional = format!(
            "{settings}toggle = G\nselfcheck = F6\ndump_boxes = F7\neditor_photo = Q\neditor_card = K\neditor_background = N\neditor_zoom_in = F11\neditor_zoom_out = F12\n"
        );
        let keys = parse_keybinds_merged(&with_optional, None);
        assert!(keys.warnings.is_empty(), "{:?}", keys.warnings);
        assert_eq!(keys.keys[ACTION_TOGGLE], b'G' as u32);
        assert_eq!(keys.keys[ACTION_SELFCHECK], 0x75);
        assert_eq!(keys.keys[ACTION_DUMP_BOXES], 0x76);
        assert_eq!(keys.editor.photo, b'Q' as u32);
        assert_eq!(keys.editor.card, b'K' as u32);
        assert_eq!(keys.editor.background, b'N' as u32);
        assert_eq!(keys.editor.zoom_in, 0x7A);
        assert_eq!(keys.editor.zoom_out, 0x7B);

        let clash = parse_keybinds_merged("[keys]\neditor_photo = F1\ntoggle = F1\n", None);
        assert_eq!(clash.editor.photo, b'P' as u32);
        assert_eq!(clash.keys[ACTION_TOGGLE], 0x71);
        assert!(clash
            .warnings
            .iter()
            .any(|w| w.contains("`editor_photo` cannot use key 0x70")));
        assert!(clash
            .warnings
            .iter()
            .any(|w| w.contains("`toggle` cannot use key 0x70")));
    }

    #[test]
    fn malformed_section_header_does_not_keep_keys_active() {
        let settings = "[keys]\nopen_editor = G\n[extras\nreload = F9\nphoto_mode = 1\n[extras]\nloadout_card = 1\n";
        let keys = parse_keybinds_merged(settings, None);
        assert_eq!(keys.keys[ACTION_OPEN_EDITOR], b'G' as u32);
        assert_eq!(
            keys.keys[ACTION_RELOAD], DEFAULT_KEYS[ACTION_RELOAD],
            "line after bad header changed reload: {:?}",
            keys.warnings
        );
        assert!(
            keys.warnings
                .iter()
                .any(|line| line.contains("bad section header")),
            "{:?}",
            keys.warnings
        );
    }

    #[test]
    fn save_items_to_config_replaces_file_without_temp_leftovers() {
        let dir = std::env::temp_dir().join(format!(
            "bolt-on-config-save-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test").replace(':', "_")
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let existing = "version = 1\nfamily = \"rifle\"\n\n[items]\n";
        std::fs::write(&path, existing).unwrap();
        let mut items = BTreeMap::new();
        items.insert("muzzle".to_string(), "muzzle.suppressor".to_string());
        save_items_to_config(&path, &items).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("muzzle = \"muzzle.suppressor\""), "{text}");
        assert!(parse_config(&text).is_ok(), "{text}");
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["config.toml".to_string()], "{names:?}");

        // A directory in place of the target file cannot be replaced; the
        // directory stays intact and no temp file is left behind.
        let bad = dir.join("as-directory");
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(bad.join("sentinel"), b"keep").unwrap();
        assert!(crate::write_file_atomic(&bad, b"new").is_err());
        assert_eq!(std::fs::read_to_string(bad.join("sentinel")).unwrap(), "keep");
        let leftovers: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains("bolt-on-tmp"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_keys_lines_outside_keys_section_are_ignored() {
        let settings = "mod_enabled = 0\nonly_listed = 1\n[guns]\nDuke 556 = 0\n[keys]\nopen_editor = G\n[extras]\nphoto_mode = 1\n";
        let keys = parse_keybinds_merged(settings, None);
        assert!(keys.warnings.is_empty(), "{:?}", keys.warnings);
        assert_eq!(keys.keys[ACTION_OPEN_EDITOR], b'G' as u32);
        assert_eq!(keys.keys[ACTION_TOGGLE], 0x71);
    }
}
