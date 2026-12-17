// SPDX-License-Identifier: GPL-3.0-or-later
//! User-facing `settings.ini`: master switch, `only_listed` mode, the
//! per-gun allow list, extra feature switches and the rest of the player
//! settings. Missing files and bad values fall back to safe defaults and
//! never stop the mod.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::config::item_by_id;
use crate::reticle::Reticle;
use crate::stats::{EffectField, PartEffects};

/// File name under the Bolt-On data folder (`<Larp>\mods\BoltOn`).
pub const SETTINGS_FILE: &str = "settings.ini";

static MOD_ENABLED: AtomicBool = AtomicBool::new(true);
static GUN_ALLOWED: AtomicBool = AtomicBool::new(true);

/// Current master switch for the stream override gate and the editor.
pub fn mod_enabled() -> bool {
    MOD_ENABLED.load(Ordering::Acquire)
}

pub fn set_mod_enabled(enabled: bool) {
    MOD_ENABLED.store(enabled, Ordering::Release);
}

/// Whether the held gun is on the allow list (independent of `mod_enabled`).
/// The editor reads this so it can show both states clearly.
pub fn gun_allowed() -> bool {
    GUN_ALLOWED.load(Ordering::Acquire)
}

pub fn set_gun_allowed(allowed: bool) {
    GUN_ALLOWED.store(allowed, Ordering::Release);
}

/// Test helper: restore the default enabled state.
pub fn reset() {
    MOD_ENABLED.store(true, Ordering::Release);
    GUN_ALLOWED.store(true, Ordering::Release);
}

/// Optional editor extras from `[extras]`. All default off so a fresh
/// install has only the core features. Core compare, F9, F10, part effects,
/// laser, optic zoom and stats are not gated by these switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Extras {
    pub photo_mode: bool,
    pub reticle_choice: bool,
    pub loadout_card: bool,
}

impl Extras {
    pub const ALL_ON: Self = Self {
        photo_mode: true,
        reticle_choice: true,
        loadout_card: true,
    };
}

#[derive(Clone, Debug, PartialEq)]
pub struct IniSettings {
    pub mod_enabled: bool,
    pub only_listed: bool,
    pub extras: Extras,
    /// Gun names exactly as shown in `config.toml` and the player sees them.
    pub guns: BTreeMap<String, bool>,
    /// Tuned part effect values from `[part_effects]`; missing parts and fields
    /// fall back to the built-in defaults.
    pub part_effects: PartEffects,
    /// Per-optic reticle choices from `[reticles]`; missing optics use their
    /// built-in default.
    pub reticles: BTreeMap<String, Reticle>,
    pub warnings: Vec<String>,
    /// True when the file was found and read.
    pub from_file: bool,
}

impl Default for IniSettings {
    fn default() -> Self {
        Self {
            mod_enabled: true,
            only_listed: false,
            extras: Extras::default(),
            guns: BTreeMap::new(),
            part_effects: PartEffects::default(),
            reticles: BTreeMap::new(),
            warnings: Vec::new(),
            from_file: false,
        }
    }
}

impl IniSettings {
    /// Per-gun allow list check. `only_listed = 1` means only guns set to 1
    /// are allowed; `only_listed = 0` allows every gun except ones set to 0.
    pub fn gun_allowed(&self, gun_name: &str) -> bool {
        let name = gun_name.trim();
        if name.is_empty() {
            return !self.only_listed;
        }
        match self
            .guns
            .iter()
            .find(|(key, _)| key.trim().eq_ignore_ascii_case(name))
        {
            Some((_, allowed)) => *allowed,
            None => !self.only_listed,
        }
    }

    /// True when the mod is enabled and the given gun is allowed.
    pub fn active_for_gun(&self, gun_name: &str) -> bool {
        self.mod_enabled && self.gun_allowed(gun_name)
    }

    pub fn allowed_gun_count(&self) -> usize {
        self.guns.values().filter(|allowed| **allowed).count()
    }
}

fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_quote = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            in_quote = !in_quote;
        } else if !in_quote && (b == b';' || b == b'#') {
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn parse_value(value: &str) -> Option<bool> {
    match value.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

/// Parse `settings.ini` text. Never fails: bad lines and bad values keep the
/// safe default (enabled, all guns allowed) and add a warning.
pub fn parse_settings(text: &str) -> IniSettings {
    let mut settings = IniSettings {
        from_file: true,
        ..IniSettings::default()
    };
    let mut section = String::new();
    let mut extras_seen = [false; 3];
    for (index, raw) in text.lines().enumerate() {
        let line_no = index + 1;
        let raw = if index == 0 {
            raw.strip_prefix('\u{feff}').unwrap_or(raw)
        } else {
            raw
        };
        let clean = strip_comment(raw).trim();
        if clean.is_empty() {
            continue;
        }
        if clean.starts_with('[') {
            if clean.ends_with(']') && clean.len() >= 2 {
                section = clean[1..clean.len() - 1].trim().to_ascii_lowercase();
            } else {
                settings.warnings.push(format!(
                    "settings.ini: line {line_no}: bad section header `{clean}`; ignored"
                ));
            }
            continue;
        }
        let Some((key, value)) = clean.split_once('=') else {
            settings.warnings.push(format!(
                "settings.ini: line {line_no}: expected `name = value`; ignored"
            ));
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if key.is_empty() {
            settings
                .warnings
                .push(format!("settings.ini: line {line_no}: empty name; ignored"));
            continue;
        }
        match section.as_str() {
            "" => {
                let lower = key.to_ascii_lowercase();
                if lower == "mod_enabled" {
                    match parse_value(value) {
                        Some(on) => settings.mod_enabled = on,
                        None => {
                            settings.mod_enabled = true;
                            settings.warnings.push(format!(
                                "settings.ini: line {line_no}: bad value `{value}` for mod_enabled; using on (1)"
                            ));
                        }
                    }
                } else if lower == "only_listed" {
                    match parse_value(value) {
                        Some(on) => settings.only_listed = on,
                        None => {
                            settings.only_listed = false;
                            settings.warnings.push(format!(
                                "settings.ini: line {line_no}: bad value `{value}` for only_listed; using off (0)"
                            ));
                        }
                    }
                } else {
                    settings.warnings.push(format!(
                        "settings.ini: line {line_no}: unknown setting `{key}`; ignored"
                    ));
                }
            }
            "guns" => match parse_value(value) {
                Some(on) => {
                    // Last entry wins even when two names differ only in case.
                    settings
                        .guns
                        .retain(|existing, _| !existing.trim().eq_ignore_ascii_case(key));
                    settings.guns.insert(key.to_string(), on);
                }
                None => {
                    settings
                        .guns
                        .retain(|existing, _| !existing.trim().eq_ignore_ascii_case(key));
                    settings.guns.insert(key.to_string(), true);
                    settings.warnings.push(format!(
                        "settings.ini: line {line_no}: bad value `{value}` for gun `{key}`; using on (1)"
                    ));
                }
            },
            // Keybinds are read by the runtime's keybind parser from [keys].
            "keys" => {}
            "extras" => {
                let lower = key.to_ascii_lowercase();
                let which = match lower.as_str() {
                    "photo_mode" => Some(0u8),
                    "reticle_choice" => Some(1u8),
                    "loadout_card" => Some(2u8),
                    _ => None,
                };
                let Some(which) = which else {
                    settings.warnings.push(format!(
                        "settings.ini: line {line_no}: unknown extra `{key}` in [extras]; ignored"
                    ));
                    continue;
                };
                let slot = which as usize;
                if extras_seen[slot] {
                    settings.warnings.push(format!(
                        "settings.ini: line {line_no}: duplicate extra `{lower}`; later value wins when valid"
                    ));
                }
                extras_seen[slot] = true;
                match parse_value(value) {
                    Some(on) => match which {
                        0 => settings.extras.photo_mode = on,
                        1 => settings.extras.reticle_choice = on,
                        _ => settings.extras.loadout_card = on,
                    },
                    None => {
                        match which {
                            0 => settings.extras.photo_mode = false,
                            1 => settings.extras.reticle_choice = false,
                            _ => settings.extras.loadout_card = false,
                        }
                        settings.warnings.push(format!(
                            "settings.ini: line {line_no}: bad value `{value}` for {lower}; using off (0)"
                        ));
                    }
                }
            }
            "part_effects" => {
                let lower = key.to_ascii_lowercase();
                let Some(item) = item_by_id(&lower) else {
                    settings.warnings.push(format!(
                        "settings.ini: line {line_no}: unknown part `{key}` in [part_effects]; ignored"
                    ));
                    continue;
                };
                for token in value.split_whitespace() {
                    let Some((field_name, number)) = token.split_once('=') else {
                        settings.warnings.push(format!(
                            "settings.ini: line {line_no}: bad part effect `{token}` for `{}`; expected field=value",
                            item.id
                        ));
                        continue;
                    };
                    let Some(field) = EffectField::parse(field_name) else {
                        settings.warnings.push(format!(
                            "settings.ini: line {line_no}: unknown field `{}` for `{}`; ignored",
                            field_name.trim(),
                            item.id
                        ));
                        continue;
                    };
                    let raw = number.trim();
                    let parsed = match raw.parse::<f32>() {
                        Ok(value) if value.is_finite() => value,
                        _ => {
                            settings.warnings.push(format!(
                                "settings.ini: line {line_no}: bad number `{raw}` for `{}` `{}`; using built-in default",
                                item.id,
                                field.name()
                            ));
                            continue;
                        }
                    };
                    let clamped = field.clamp_value(parsed);
                    if (clamped - parsed).abs() > 1e-6 {
                        settings.warnings.push(format!(
                            "settings.ini: line {line_no}: value `{raw}` for `{}` `{}` clamped to {clamped}",
                            item.id,
                            field.name()
                        ));
                    }
                    settings.part_effects.set(item.id, field, clamped);
                }
            }
            "reticles" => {
                let lower = key.trim().to_ascii_lowercase();
                let Some(item) = item_by_id(&lower) else {
                    settings.warnings.push(format!(
                        "settings.ini: line {line_no}: unknown optic `{key}` in [reticles]; ignored"
                    ));
                    continue;
                };
                if item.slot != "optic" {
                    settings.warnings.push(format!(
                        "settings.ini: line {line_no}: `{key}` is not an optic; ignored"
                    ));
                    continue;
                }
                match Reticle::parse(value) {
                    Some(reticle) => {
                        settings.reticles.insert(lower, reticle);
                    }
                    None => {
                        let default = Reticle::default_for_optic(&lower);
                        settings.reticles.insert(lower, default);
                        settings.warnings.push(format!(
                            "settings.ini: line {line_no}: bad reticle `{value}` for `{}`; using default `{}`",
                            item.id,
                            default.id()
                        ));
                    }
                }
            }
            other => {
                settings.warnings.push(format!(
                    "settings.ini: line {line_no}: unknown section `[{other}]`; ignored"
                ));
            }
        }
    }
    settings
}

/// Read `settings.ini` from the Bolt-On data root. A missing or unreadable file
/// falls back to enabled with all guns allowed and a warning.
pub fn load_settings(root: Option<&Path>) -> IniSettings {
    let Some(root) = root else {
        let mut settings = IniSettings::default();
        settings.warnings.push(
            "settings.ini: data folder not found; using defaults (mod enabled, all guns allowed)"
                .to_string(),
        );
        return settings;
    };
    let path = root.join(SETTINGS_FILE);
    match fs::read_to_string(&path) {
        Ok(text) => parse_settings(&text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut settings = IniSettings::default();
            settings.warnings.push(format!(
                "settings.ini: not found at {}; using defaults (mod enabled, all guns allowed)",
                path.display()
            ));
            settings
        }
        Err(error) => {
            let mut settings = IniSettings::default();
            settings.warnings.push(format!(
                "settings.ini: cannot read {} ({error}); using defaults (mod enabled, all guns allowed)",
                path.display()
            ));
            settings
        }
    }
}

/// Write `mod_enabled` back to `settings.ini`, keeping comments and all other
/// lines. A missing file is created with a short header.
pub fn write_mod_enabled(path: &Path, enabled: bool) -> Result<(), String> {
    let value = if enabled { "1" } else { "0" };
    let existing = match fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
    };
    let output = match existing {
        Some(text) => replace_mod_enabled(&text, value),
        None => format!(
            "; Bolt-On settings. Change a value, then press F3 in game or restart.\n; 1 = on, 0 = off\nmod_enabled = {value}\nonly_listed = 0\n\n[guns]\n"
        ),
    };
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
    }
    fs::write(path, output).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// Write one optic's reticle choice to `settings.ini`, keeping comments and all
/// other lines. A missing file is created with a short header.
pub fn write_reticle(path: &Path, optic_id: &str, reticle: Reticle) -> Result<(), String> {
    let value = reticle.id();
    let existing = match fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
    };
    let output = match existing {
        Some(text) => replace_reticle(&text, optic_id, value),
        None => format!(
            "; Bolt-On settings. Change a value, then press F3 in game or restart.\n; 1 = on, 0 = off\nmod_enabled = 1\nonly_listed = 0\n\n[guns]\n\n[reticles]\n{optic_id} = {value}\n"
        ),
    };
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
    }
    fs::write(path, output).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn replace_reticle(text: &str, optic_id: &str, value: &str) -> String {
    let (bom, text) = match text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", text),
    };
    let crlf = text.contains("\r\n");
    let newline = if crlf { "\r\n" } else { "\n" };
    let mut lines: Vec<(String, &'static str)> = Vec::new();
    for raw in text.split_inclusive('\n') {
        let (line, ending) = match raw.strip_suffix('\n') {
            Some(without_newline) => match without_newline.strip_suffix('\r') {
                Some(without_cr) => (without_cr, "\r\n"),
                None => (without_newline, "\n"),
            },
            None => (raw, ""),
        };
        lines.push((line.to_string(), ending));
    }
    let mut section = String::new();
    let mut section_start: Option<usize> = None;
    let mut section_end: Option<usize> = None;
    let mut replaced = false;
    for (index, entry) in lines.iter_mut().enumerate() {
        let line = entry.0.clone();
        let without_comment = strip_comment(&line);
        let clean = without_comment.trim();
        if clean.starts_with('[') && clean.ends_with(']') && clean.len() >= 2 {
            if section == "reticles" && section_end.is_none() {
                section_end = Some(index);
            }
            section = clean[1..clean.len() - 1].trim().to_ascii_lowercase();
            if section == "reticles" && section_start.is_none() {
                section_start = Some(index);
            }
            continue;
        }
        if section == "reticles" {
            if let Some((key, _)) = clean.split_once('=') {
                if key.trim().eq_ignore_ascii_case(optic_id) {
                    let comment = line[without_comment.trim_end().len()..].to_string();
                    entry.0 = format!("{} = {value}{comment}", key.trim());
                    replaced = true;
                }
            }
        }
    }
    if !replaced {
        if let Some(start) = section_start {
            let end = section_end.unwrap_or(lines.len());
            let mut insert_at = start + 1;
            for (index, (line, _)) in lines.iter().enumerate().take(end).skip(start + 1) {
                let clean = strip_comment(line).trim();
                if !clean.is_empty() {
                    insert_at = index + 1;
                }
            }
            if insert_at > 0 && lines[insert_at - 1].1.is_empty() {
                lines[insert_at - 1].1 = newline;
            }
            lines.insert(insert_at, (format!("{optic_id} = {value}"), newline));
        } else {
            if let Some((_, last_ending)) = lines.last_mut() {
                if last_ending.is_empty() {
                    *last_ending = newline;
                }
            }
            lines.push((String::new(), newline));
            lines.push(("[reticles]".to_string(), newline));
            lines.push((format!("{optic_id} = {value}"), newline));
        }
    }
    let mut out = String::with_capacity(text.len() + 32);
    out.push_str(bom);
    for (line, ending) in lines {
        out.push_str(&line);
        out.push_str(ending);
    }
    out
}

fn replace_mod_enabled(text: &str, value: &str) -> String {
    let (bom, text) = match text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", text),
    };
    let mut out = String::with_capacity(text.len() + 16);
    out.push_str(bom);
    let mut section = String::new();
    let mut replaced = false;
    for raw in text.split_inclusive('\n') {
        let (line, ending) = match raw.strip_suffix('\n') {
            Some(without_newline) => match without_newline.strip_suffix('\r') {
                Some(without_cr) => (without_cr, "\r\n"),
                None => (without_newline, "\n"),
            },
            None => (raw, ""),
        };
        let without_comment = strip_comment(line);
        let clean = without_comment.trim();
        if clean.starts_with('[') && clean.ends_with(']') && clean.len() >= 2 {
            section = clean[1..clean.len() - 1].trim().to_ascii_lowercase();
        }
        if section.is_empty() {
            if let Some((key, _)) = clean.split_once('=') {
                if key.trim().eq_ignore_ascii_case("mod_enabled") {
                    let comment = &line[without_comment.trim_end().len()..];
                    out.push_str("mod_enabled = ");
                    out.push_str(value);
                    out.push_str(comment);
                    out.push_str(ending);
                    replaced = true;
                    continue;
                }
            }
        }
        out.push_str(line);
        out.push_str(ending);
    }
    if !replaced {
        let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let prefix = format!("mod_enabled = {value}{newline}");
        out.insert_str(bom.len(), &prefix);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_comments_spaces_and_gun_names() {
        let parsed = parse_settings(
            "; comment\nmod_enabled = 1 # inline\nonly_listed = 1\n\n[guns]\n  Kozlov KZ-59 = 0 ; off\nDuke 556=1\nHawk & Little .38 = 1\nAdB PD-90 = 0 ; off\n",
        );
        assert!(parsed.mod_enabled);
        assert!(parsed.only_listed);
        assert!(!parsed.gun_allowed("Kozlov KZ-59"));
        assert!(parsed.gun_allowed("  duke 556 "));
        assert!(parsed.gun_allowed("Hawk & Little .38"));
        assert!(!parsed.gun_allowed("AdB PD-90"));
        assert!(!parsed.gun_allowed("Arras Flasher"));
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
    }

    #[test]
    fn bad_values_fall_back_enabled_with_warning() {
        let parsed =
            parse_settings("mod_enabled = maybe\nonly_listed = 2\n[guns]\nKozlov KZ-59 = yes\n");
        assert!(parsed.mod_enabled);
        assert!(!parsed.only_listed);
        assert!(parsed.gun_allowed("Kozlov KZ-59"));
        assert_eq!(
            parsed
                .warnings
                .iter()
                .filter(|line| line.contains("bad value"))
                .count(),
            3
        );
    }

    #[test]
    fn duplicate_guns_and_mod_enabled_round_trip_last_value() {
        let text = "mod_enabled = 1 # keep\nmod_enabled = 0\n[guns]\nDuke 556 = 1\nduke 556 = 0\n";
        let parsed = parse_settings(text);
        assert!(!parsed.mod_enabled);
        assert!(!parsed.gun_allowed("Duke 556"));

        let updated = replace_mod_enabled(text, "1");
        assert_eq!(updated.matches("mod_enabled = 1").count(), 2);
        assert!(updated.contains("mod_enabled = 1 # keep"));
        let reparsed = parse_settings(&updated);
        assert!(reparsed.mod_enabled);

        let bom = "\u{feff}mod_enabled = 0\nonly_listed = 1\n";
        let parsed_bom = parse_settings(bom);
        assert!(!parsed_bom.mod_enabled);
        assert!(parsed_bom.only_listed);
        let updated_bom = replace_mod_enabled(bom, "1");
        assert!(updated_bom.starts_with('\u{feff}'));
        assert!(parse_settings(&updated_bom).mod_enabled);
    }

    #[test]
    fn only_listed_off_allows_unlisted_guns() {
        let parsed = parse_settings("only_listed = 0\n[guns]\nDuke 556 = 0\n");
        assert!(!parsed.gun_allowed("Duke 556"));
        assert!(parsed.gun_allowed("Arras Flasher"));
        assert!(parsed.gun_allowed("not a real gun"));
    }

    #[test]
    fn part_effect_table_parses_overrides_and_missing_fields_use_builtin() {
        let old = parse_settings("mod_enabled = 1\n[guns]\nDuke 556 = 1\n");
        assert!(old.part_effects.is_empty());
        assert_eq!(
            old.part_effects.menu_effect("muzzle.suppressor"),
            crate::stats::item_effect("muzzle.suppressor")
        );

        let parsed = parse_settings(
            "; tune\nmod_enabled = 1\n[part_effects]\n; my part\nmuzzle.suppressor = damage=2 accuracy=1 plan_damage=10 spread=-3\n",
        );
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
        let effect = parsed.part_effects.menu_effect("muzzle.suppressor");
        assert_eq!(effect.damage, 2.0);
        assert_eq!(effect.accuracy, 1.0);
        assert_eq!(effect.handling, -0.4); // missing field keeps built-in
        assert_eq!(effect.range, -0.8);
        assert_eq!(
            parsed
                .part_effects
                .plan_value("muzzle.suppressor", "damage", -8.0),
            10.0
        );
        assert_eq!(
            parsed
                .part_effects
                .plan_value("muzzle.suppressor", "spread", 6.0),
            -3.0
        );
        assert_eq!(
            parsed
                .part_effects
                .plan_value("muzzle.suppressor", "range", -12.0),
            -12.0
        );
        // An untouched part still uses the built-in values.
        assert_eq!(
            parsed.part_effects.menu_effect("barrel.long"),
            crate::stats::item_effect("barrel.long")
        );
    }

    #[test]
    fn bad_part_effect_lines_warn_ignore_bad_values_and_clamp() {
        let parsed = parse_settings(
            "[part_effects]\nnot.a.part = damage=1\nmuzzle.suppressor = damage=oops accuracy=99 handling=nan range=inf bogus=2 plan_damage=9999 zoom=99 pen=-5\n",
        );
        let warnings = parsed.warnings.join("\n");
        assert!(warnings.contains("unknown part `not.a.part`"), "{warnings}");
        assert!(warnings.contains("bad number `oops`"), "{warnings}");
        assert!(warnings.contains("bad number `nan`"), "{warnings}");
        assert!(warnings.contains("bad number `inf`"), "{warnings}");
        assert!(warnings.contains("unknown field `bogus`"), "{warnings}");
        assert!(warnings.contains("clamped"), "{warnings}");

        // Bad numbers do not zero the stat; each keeps its built-in default.
        assert_eq!(
            parsed
                .part_effects
                .get("muzzle.suppressor", EffectField::Damage),
            None
        );
        assert_eq!(
            parsed
                .part_effects
                .menu_effect("muzzle.suppressor")
                .damage,
            crate::stats::item_effect("muzzle.suppressor").damage
        );
        assert_eq!(
            parsed
                .part_effects
                .get("muzzle.suppressor", EffectField::Accuracy),
            Some(10.0)
        );
        assert_eq!(
            parsed
                .part_effects
                .get("muzzle.suppressor", EffectField::PlanDamage),
            Some(1000.0)
        );
        assert_eq!(
            parsed
                .part_effects
                .get("muzzle.suppressor", EffectField::Zoom),
            Some(crate::optics::MAX_ZOOM)
        );
        assert_eq!(
            parsed
                .part_effects
                .get("muzzle.suppressor", EffectField::Pen),
            Some(0.0)
        );
    }

    #[test]
    fn shipped_settings_part_effect_table_matches_builtin_defaults() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../settings.ini");
        let text = fs::read_to_string(&path).unwrap();
        let parsed = parse_settings(&text);
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
        let mut listed = 0usize;
        for item in crate::catalogue::ITEMS {
            let menu = crate::stats::item_effect(item.id);
            let has_effect = !item.effect.is_empty()
                || menu != crate::stats::GameEffect::ZERO;
            let stock = item.id.ends_with(".none")
                || item.id.ends_with(".standard")
                || item.id.ends_with(".irons");
            if stock || !has_effect {
                assert!(
                    parsed.part_effects.overrides(item.id).next().is_none(),
                    "shipped table should not list stock or cosmetic part {}",
                    item.id
                );
                continue;
            }
            listed += 1;
            assert_eq!(
                parsed.part_effects.menu_effect(item.id),
                menu,
                "menu defaults for {}",
                item.id
            );
            for (field, value) in item.effect {
                assert_eq!(
                    parsed.part_effects.plan_value(item.id, field, *value),
                    *value,
                    "plan default {field} for {}",
                    item.id
                );
            }
        }
        assert_eq!(listed, 42);
        let mut optics = 0usize;
        for item in crate::catalogue::ITEMS.iter().filter(|item| {
            item.slot == "optic" && !crate::config::is_stock_item(item.id)
        }) {
            optics += 1;
            assert_eq!(
                parsed.reticles.get(item.id),
                Some(&Reticle::default_for_optic(item.id)),
                "shipped reticle default for {}",
                item.id
            );
        }
        assert_eq!(optics, 9);
    }

    #[test]
    fn reticle_table_parses_choices_and_missing_optics_use_defaults() {
        let parsed = parse_settings(
            "mod_enabled = 1\n[reticles]\n; my optic\noptic.reddot = holo\noptic.holo = CHEVRON\noptic.micro = ring\n",
        );
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
        assert_eq!(parsed.reticles.get("optic.reddot"), Some(&Reticle::Holo));
        assert_eq!(parsed.reticles.get("optic.holo"), Some(&Reticle::Chevron));
        assert_eq!(parsed.reticles.get("optic.micro"), Some(&Reticle::Ring));
        assert_eq!(
            crate::reticle::resolve(Some("optic.scope4x"), &parsed.reticles),
            Some(Reticle::Crosshair)
        );
        assert_eq!(
            crate::reticle::resolve(Some("optic.reddot"), &parsed.reticles),
            Some(Reticle::Holo)
        );
        assert_eq!(
            crate::reticle::resolve(Some("optic.irons"), &parsed.reticles),
            None
        );
        assert_eq!(crate::reticle::resolve(None, &parsed.reticles), None);
    }

    #[test]
    fn bad_reticle_values_warn_and_fall_back_to_default() {
        let parsed = parse_settings(
            "[reticles]\noptic.reddot = laser\noptic.holo = dot\nnot.an.optic = dot\nmuzzle.suppressor = dot\n",
        );
        let warnings = parsed.warnings.join("\n");
        assert!(warnings.contains("bad reticle `laser`"), "{warnings}");
        assert!(warnings.contains("using default `dot`"), "{warnings}");
        assert!(warnings.contains("unknown optic `not.an.optic`"), "{warnings}");
        assert!(warnings.contains("not an optic"), "{warnings}");
        assert_eq!(parsed.reticles.get("optic.reddot"), Some(&Reticle::Dot));
        assert_eq!(parsed.reticles.get("optic.holo"), Some(&Reticle::Dot));
        assert!(!parsed.reticles.contains_key("not.an.optic"));
        assert!(!parsed.reticles.contains_key("muzzle.suppressor"));
    }

    #[test]
    fn mod_enabled_and_reticle_saves_keep_reticles_and_comments() {
        let text = "; keep header\nmod_enabled = 1\n\n[reticles]\n; keep reticle comment\noptic.reddot = dot\noptic.holo = holo ; inline\n\n[part_effects]\n; keep part comment\nmuzzle.suppressor = damage=1\n";
        let updated = replace_mod_enabled(text, "0");
        assert!(updated.contains("; keep header"), "{updated}");
        assert!(updated.contains("; keep reticle comment"), "{updated}");
        assert!(updated.contains("optic.reddot = dot"), "{updated}");
        assert!(updated.contains("optic.holo = holo ; inline"), "{updated}");
        assert!(updated.contains("; keep part comment"), "{updated}");
        let parsed = parse_settings(&updated);
        assert_eq!(parsed.reticles.get("optic.reddot"), Some(&Reticle::Dot));
        assert_eq!(parsed.reticles.get("optic.holo"), Some(&Reticle::Holo));

        let changed = replace_reticle(&updated, "optic.reddot", "ring");
        assert!(changed.contains("; keep header"), "{changed}");
        assert!(changed.contains("; keep reticle comment"), "{changed}");
        assert!(changed.contains("optic.reddot = ring"), "{changed}");
        assert!(changed.contains("optic.holo = holo ; inline"), "{changed}");
        assert!(changed.contains("; keep part comment"), "{changed}");
        let parsed = parse_settings(&changed);
        assert_eq!(parsed.reticles.get("optic.reddot"), Some(&Reticle::Ring));
        assert_eq!(parsed.reticles.get("optic.holo"), Some(&Reticle::Holo));

        let added = replace_reticle(&changed, "optic.scope4x", "chevron");
        assert!(added.contains("optic.scope4x = chevron"), "{added}");
        let parsed = parse_settings(&added);
        assert_eq!(
            parsed.reticles.get("optic.scope4x"),
            Some(&Reticle::Chevron)
        );
        let fresh = replace_reticle("mod_enabled = 1\n", "optic.reddot", "holo");
        assert!(fresh.contains("[reticles]"), "{fresh}");
        assert_eq!(
            parse_settings(&fresh).reticles.get("optic.reddot"),
            Some(&Reticle::Holo)
        );
        let crlf = "mod_enabled = 1\r\n[reticles]\r\noptic.reddot = dot\r\n";
        let updated_crlf = replace_reticle(crlf, "optic.reddot", "ring");
        assert!(updated_crlf.contains("optic.reddot = ring\r\n"), "{updated_crlf:?}");
    }

    #[test]
    fn adding_reticle_without_trailing_newline_keeps_lines_separate() {
        for text in [
            "mod_enabled = 1\n[reticles]\noptic.reddot = dot",
            "mod_enabled = 1\n[reticles]\noptic.reddot = dot ; inline",
            "mod_enabled = 1\n[reticles]",
            "mod_enabled = 1\n[reticles]\n; comment",
        ] {
            let added = replace_reticle(text, "optic.holo", "holo");
            assert!(!added.contains("dotoptic"), "{added:?}");
            let parsed = parse_settings(&added);
            assert_eq!(
                parsed.reticles.get("optic.holo"),
                Some(&Reticle::Holo),
                "{added:?}"
            );
            if text.contains("optic.reddot") {
                assert_eq!(
                    parsed.reticles.get("optic.reddot"),
                    Some(&Reticle::Dot),
                    "{added:?}"
                );
            }
        }
    }

    #[test]
    fn mod_enabled_insert_keeps_crlf() {
        let text = "[guns]\r\nDuke 556 = 1\r\n";
        let updated = replace_mod_enabled(text, "0");
        assert!(updated.starts_with("mod_enabled = 0\r\n"), "{updated:?}");
        let without_crlf = updated.replace("\r\n", "");
        assert!(!without_crlf.contains('\n'), "{updated:?}");
        assert!(parse_settings(&updated).guns.contains_key("Duke 556"));
    }

    #[test]
    fn bad_duplicate_gun_value_removes_earlier_case_variant() {
        let parsed = parse_settings("[guns]\nDuke 556 = 0\nduke 556 = nope\n");
        assert!(parsed.gun_allowed("Duke 556"));
        assert_eq!(parsed.guns.len(), 1);
        assert!(parsed
            .warnings
            .iter()
            .any(|line| line.contains("bad value")));
    }

    #[test]
    fn extras_default_off_missing_and_bad_values_fall_back_off() {
        let old = parse_settings("mod_enabled = 1\nonly_listed = 0\n[guns]\nDuke 556 = 1\n");
        assert_eq!(old.extras, Extras::default());
        assert!(!old.extras.photo_mode && !old.extras.reticle_choice && !old.extras.loadout_card);
        assert!(old.warnings.is_empty(), "{:?}", old.warnings);

        let parsed = parse_settings(
            "[extras]\n; comment\nphoto_mode = 1\nreticle_choice = 1\nloadout_card = 1\n",
        );
        assert_eq!(parsed.extras, Extras::ALL_ON);
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);

        let bad = parse_settings(
            "[extras]\nphoto_mode = maybe\nreticle_choice = 2\nloadout_card = yes\nbogus = 1\n",
        );
        assert_eq!(bad.extras, Extras::default());
        let warnings = bad.warnings.join("\n");
        assert!(warnings.contains("bad value `maybe` for photo_mode"), "{warnings}");
        assert!(warnings.contains("using off (0)"), "{warnings}");
        assert!(warnings.contains("bad value `2` for reticle_choice"), "{warnings}");
        assert!(warnings.contains("bad value `yes` for loadout_card"), "{warnings}");
        assert!(warnings.contains("unknown extra `bogus`"), "{warnings}");

        // A later valid line wins, and one bad line does not turn off others.
        let mixed = parse_settings(
            "[extras]\nphoto_mode = 1\nloadout_card = 1\nreticle_choice = nope\nloadout_card = 0\n",
        );
        assert!(mixed.extras.photo_mode);
        assert!(!mixed.extras.reticle_choice);
        assert!(!mixed.extras.loadout_card);
        assert!(
            mixed
                .warnings
                .iter()
                .any(|line| line.contains("duplicate extra `loadout_card`")),
            "{:?}",
            mixed.warnings
        );

        let crlf_bom = "\u{feff}; keep header\r\nmod_enabled = 1\r\n[extras]\r\nphoto_mode = 1\r\n";
        assert!(parse_settings(crlf_bom).extras.photo_mode);
        let saved = replace_mod_enabled(crlf_bom, "0");
        assert!(saved.starts_with('\u{feff}'), "{saved:?}");
        assert!(saved.contains("; keep header\r\n"), "{saved:?}");
        assert!(saved.contains("mod_enabled = 0\r\n"), "{saved:?}");
        assert!(saved.contains("photo_mode = 1\r\n"), "{saved:?}");
    }

    #[test]
    fn reticle_save_keeps_crlf_bom_and_comments() {
        let text = "\u{feff}; head\r\nmod_enabled = 1\r\n\r\n[extras]\r\nreticle_choice = 1\r\n\r\n[reticles]\r\n; keep reticle comment\r\noptic.reddot = dot\r\n";
        let updated = replace_reticle(text, "optic.reddot", "ring");
        assert!(updated.starts_with('\u{feff}'), "{updated:?}");
        assert!(updated.contains("; head\r\n"), "{updated:?}");
        assert!(updated.contains("; keep reticle comment\r\n"), "{updated:?}");
        assert!(updated.contains("reticle_choice = 1\r\n"), "{updated:?}");
        assert!(updated.contains("optic.reddot = ring\r\n"), "{updated:?}");
        let parsed = parse_settings(&updated);
        assert!(parsed.extras.reticle_choice);
        assert_eq!(parsed.reticles.get("optic.reddot"), Some(&Reticle::Ring));
    }

    #[test]
    fn saves_keep_extras_keys_and_comments() {
        let text = "; keep header\nmod_enabled = 1\n\n[extras]\n; keep extras comment\nphoto_mode = 1\nreticle_choice = 0\nloadout_card = 1\n\n[keys]\n; keep keys comment\nopen_editor = F1\ntoggle = G\nmod_toggle = F8\neditor_photo = P\n\n[reticles]\n; keep reticle comment\noptic.reddot = dot\n";
        let updated = replace_mod_enabled(text, "0");
        assert!(updated.contains("; keep extras comment"), "{updated}");
        assert!(updated.contains("photo_mode = 1"), "{updated}");
        assert!(updated.contains("reticle_choice = 0"), "{updated}");
        assert!(updated.contains("loadout_card = 1"), "{updated}");
        assert!(updated.contains("; keep keys comment"), "{updated}");
        assert!(updated.contains("toggle = G"), "{updated}");
        assert!(updated.contains("mod_toggle = F8"), "{updated}");
        assert!(updated.contains("editor_photo = P"), "{updated}");
        assert!(updated.contains("mod_enabled = 0"), "{updated}");

        let reticle_updated = replace_reticle(&updated, "optic.reddot", "ring");
        assert!(reticle_updated.contains("; keep extras comment"), "{reticle_updated}");
        assert!(reticle_updated.contains("photo_mode = 1"), "{reticle_updated}");
        assert!(reticle_updated.contains("; keep keys comment"), "{reticle_updated}");
        assert!(reticle_updated.contains("toggle = G"), "{reticle_updated}");
        assert!(reticle_updated.contains("optic.reddot = ring"), "{reticle_updated}");
        let parsed = parse_settings(&reticle_updated);
        assert!(parsed.extras.photo_mode);
        assert!(parsed.extras.loadout_card);
        assert!(!parsed.extras.reticle_choice);
    }

    #[test]
    fn shipped_settings_has_extras_off_and_trimmed_key_section() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../settings.ini");
        let text = fs::read_to_string(&path).unwrap();
        let parsed = parse_settings(&text);
        assert_eq!(parsed.extras, Extras::default());
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
        let keys = crate::config::parse_keybinds_merged(&text, None);
        assert!(keys.warnings.is_empty(), "{:?}", keys.warnings);
        assert_eq!(keys.keys, crate::config::DEFAULT_KEYS);
        assert_eq!(keys.editor, crate::config::EditorKeys::default());
        for core in [
            "open_editor = F1",
            "reload = F3",
            "mod_toggle = F8",
            "quick_cycle = F9",
            "stats_readout = F10",
            "editor_up = Up",
            "editor_down = Down",
            "editor_left = Left",
            "editor_right = Right",
            "editor_stage = Enter",
            "editor_remove = Backspace",
            "editor_compare = C",
            "editor_save = S",
            "editor_escape = Esc",
        ] {
            assert!(text.contains(core), "missing core key `{core}`");
        }
        for optional in [
            "toggle =",
            "selfcheck =",
            "dump_boxes =",
            "editor_photo =",
            "editor_reticle =",
            "editor_card =",
            "editor_background =",
            "editor_zoom_in =",
            "editor_zoom_out =",
        ] {
            assert!(
                !text.lines().any(|line| line.trim_start().starts_with(optional)),
                "optional key `{optional}` still listed"
            );
        }
        assert!(text.contains("Optional keys keep their built-in defaults"));
        assert!(text.contains("Optional names:"));
    }

    #[test]
    fn mod_enabled_save_keeps_part_effect_table_and_comments() {
        let text = "; keep this header\nmod_enabled = 1\nonly_listed = 0\n\n[part_effects]\n; keep this part comment\nmuzzle.suppressor = damage=1 accuracy=0.5 plan_damage=20\n\n; Muzzle\n";
        let updated = replace_mod_enabled(text, "0");
        assert!(updated.contains("; keep this header"), "{updated}");
        assert!(updated.contains("; keep this part comment"), "{updated}");
        assert!(
            updated.contains("muzzle.suppressor = damage=1 accuracy=0.5 plan_damage=20"),
            "{updated}"
        );
        assert!(updated.contains("mod_enabled = 0"), "{updated}");
        let parsed = parse_settings(&updated);
        assert_eq!(
            parsed
                .part_effects
                .get("muzzle.suppressor", EffectField::PlanDamage),
            Some(20.0)
        );
        assert_eq!(
            parsed.part_effects.menu_effect("muzzle.suppressor").accuracy,
            0.5
        );
    }
}
