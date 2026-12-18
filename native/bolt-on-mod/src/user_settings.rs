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

/// Optional features from `[extras]`. `badge` defaults on (the small
/// click-through BOLT-ON ON corner indicator); photo mode and loadout card
/// default off. Core compare, F9, F10, part effects, laser, optic zoom and
/// stats are not gated by these switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extras {
    pub badge: bool,
    pub photo_mode: bool,
    pub loadout_card: bool,
}

impl Default for Extras {
    fn default() -> Self {
        Self {
            badge: true,
            photo_mode: false,
            loadout_card: false,
        }
    }
}

impl Extras {
    pub const ALL_ON: Self = Self {
        badge: true,
        photo_mode: true,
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

    /// Number of allowed guns out of `total_guns`. With `only_listed = 0`,
    /// every gun is on except the listed exceptions set to 0. With
    /// `only_listed = 1`, only listed guns set to 1 are on.
    pub fn allowed_gun_count(&self, total_guns: usize) -> usize {
        if self.only_listed {
            self.guns.values().filter(|allowed| **allowed).count()
        } else {
            let off = self.guns.values().filter(|allowed| !**allowed).count();
            total_guns.saturating_sub(off)
        }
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

fn builtin_part_effect(item: &crate::catalogue::Item, field: EffectField) -> Option<f32> {
    if field.is_menu() {
        let effect = crate::stats::item_effect(item.id);
        return Some(match field {
            EffectField::Damage => effect.damage,
            EffectField::Accuracy => effect.accuracy,
            EffectField::Handling => effect.handling,
            EffectField::Range => effect.range,
            _ => 0.0,
        });
    }
    let stat_name = field.plan_stat_name()?;
    item.effect
        .iter()
        .find(|(name, _)| *name == stat_name)
        .map(|(_, value)| *value)
}

/// Parse `settings.ini` text. Never fails: bad lines and bad values keep the
/// safe default (enabled, all guns allowed) and add a warning.
pub fn parse_settings(text: &str) -> IniSettings {
    let mut settings = IniSettings {
        from_file: true,
        ..IniSettings::default()
    };
    let mut section = String::new();
    let mut section_valid = true;
    let mut extras_seen = [false; 3];
    let mut reticle_choice_warned = false;
    let mut part_effects_default_warned = false;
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
                section_valid = true;
            } else {
                section_valid = false;
                settings.warnings.push(format!(
                    "settings.ini: line {line_no}: bad section header `{clean}`; ignored"
                ));
            }
            continue;
        }
        if !section_valid {
            settings.warnings.push(format!(
                "settings.ini: line {line_no}: ignored `{clean}` after bad section header"
            ));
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
                if lower == "reticle_choice" {
                    if parse_value(value) == Some(true) && !reticle_choice_warned {
                        reticle_choice_warned = true;
                        settings.warnings.push(format!(
                            "settings.ini: line {line_no}: reticle_choice is gone and ignored; guns use the normal game reticle"
                        ));
                    }
                    continue;
                }
                let which = match lower.as_str() {
                    "badge" => Some(0u8),
                    "photo_mode" => Some(1u8),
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
                        0 => settings.extras.badge = on,
                        1 => settings.extras.photo_mode = on,
                        _ => settings.extras.loadout_card = on,
                    },
                    None => {
                        let default_on = which == 0;
                        match which {
                            0 => settings.extras.badge = true,
                            1 => settings.extras.photo_mode = false,
                            _ => settings.extras.loadout_card = false,
                        }
                        settings.warnings.push(format!(
                            "settings.ini: line {line_no}: bad value `{value}` for {lower}; using {} ({})",
                            if default_on { "on" } else { "off" },
                            if default_on { "1" } else { "0" }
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
                            // A later bad duplicate must not leave an earlier
                            // valid override active while warning otherwise.
                            settings.part_effects.remove(item.id, field);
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
                    if let Some(default) = builtin_part_effect(item, field) {
                        if (clamped - default).abs() <= 1e-6 {
                            part_effects_default_warned = true;
                        }
                    }
                    settings.part_effects.set(item.id, field, clamped);
                }
            }
            // Old reticle tables are ignored silently; the setting is gone.
            "reticles" => {}
            other => {
                settings.warnings.push(format!(
                    "settings.ini: line {line_no}: unknown section `[{other}]`; ignored"
                ));
            }
        }
    }
    if !settings.only_listed && settings.guns.values().any(|allowed| *allowed) {
        settings.warnings.push(
            "settings.ini: [guns] lists guns set to 1; only exceptions (= 0) are needed"
                .to_string(),
        );
    }
    if part_effects_default_warned {
        settings.warnings.push(
            "settings.ini: [part_effects] lists built-in defaults; only overrides are needed"
                .to_string(),
        );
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
    crate::write_file_atomic(path, output.as_bytes())
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn replace_mod_enabled(text: &str, value: &str) -> String {
    let (bom, text) = match text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", text),
    };
    let mut out = String::with_capacity(text.len() + 16);
    out.push_str(bom);
    let mut section = String::new();
    let mut section_valid = true;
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
        if clean.starts_with('[') {
            if clean.ends_with(']') && clean.len() >= 2 {
                section = clean[1..clean.len() - 1].trim().to_ascii_lowercase();
                section_valid = true;
            } else {
                section_valid = false;
            }
        }
        if section_valid && section.is_empty() {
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
    fn malformed_section_header_does_not_leak_into_previous_section() {
        let parsed = parse_settings(
            "mod_enabled = 1\nonly_listed = 0\n[guns]\nDuke 556 = 0\n[extras\nDuke 556 = 1\nphoto_mode = 1\nmod_enabled = 0\n[extras]\nloadout_card = 1\n",
        );
        assert!(!parsed.gun_allowed("Duke 556"), "bad header changed [guns]");
        assert_eq!(parsed.guns.len(), 1, "bad header added gun entries: {:?}", parsed.guns);
        assert!(!parsed.extras.photo_mode, "bad header changed [extras]");
        assert!(parsed.mod_enabled, "bad header changed mod_enabled");
        assert!(parsed.extras.loadout_card, "valid section after bad header failed");
        assert!(
            parsed
                .warnings
                .iter()
                .any(|line| line.contains("bad section header")),
            "{:?}",
            parsed.warnings
        );

        let top = parse_settings("[bad\nmod_enabled = 0\n");
        assert!(top.mod_enabled, "bad header at top level changed mod_enabled");
        assert!(top
            .warnings
            .iter()
            .any(|line| line.contains("bad section header")));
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
        assert!(
            parsed.warnings.is_empty(),
            "last value = 0 must not warn about exceptions: {:?}",
            parsed.warnings
        );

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
    fn shipped_settings_has_no_part_effect_overrides_and_builtin_defaults_cover_46_parts() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../settings.ini");
        let text = fs::read_to_string(&path).unwrap();
        let parsed = parse_settings(&text);
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
        assert!(
            parsed.part_effects.is_empty(),
            "shipped [part_effects] should be empty"
        );
        assert!(text.contains("[part_effects]"));
        assert!(text.contains("; muzzle.suppressor = damage=2"));
        let mut listed = 0usize;
        for item in crate::catalogue::ITEMS {
            let menu = crate::stats::item_effect(item.id);
            let has_effect = !item.effect.is_empty()
                || menu != crate::stats::GameEffect::ZERO;
            let stock = item.id.ends_with(".none")
                || item.id.ends_with(".standard")
                || item.id.ends_with(".irons");
            if stock || !has_effect {
                assert_eq!(
                    menu,
                    crate::stats::GameEffect::ZERO,
                    "stock or cosmetic part {} has a menu effect",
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
        assert_eq!(listed, 46);
    }

    #[test]
    fn old_full_part_effect_table_loads_with_one_warning_and_same_values() {
        // The full 42-line table shipped before defaults moved into code.
        const OLD_FULL_PART_EFFECTS: &str = r#"muzzle.suppressor = damage=-0.3 accuracy=0.3 handling=-0.4 range=-0.8 plan_damage=-8 ads=6 move=-3 noise=-55 recoil=-12 plan_range=-12
muzzle.oilcan = damage=-0.2 accuracy=0.1 handling=-0.2 range=-1.2 plan_damage=-5 ads=3 move=-1 noise=-45 recoil=-6 plan_range=-18
muzzle.compensator = damage=0 accuracy=0.8 handling=-0.2 range=0 ads=2 move=-1 noise=8 recoil=-18 spread=6
muzzle.brake = damage=0 accuracy=0.6 handling=-0.4 range=-0.2 move=-2 noise=25 recoil=-24 spread=5
muzzle.flashhider = damage=0 accuracy=0.4 handling=0 range=0 noise=5 recoil=-4 spread=-6
muzzle.choke = damage=0 accuracy=0.4 handling=-0.3 range=0.6 ads=5 move=-1 plan_range=8 spread=-10
barrel.long = damage=0.3 accuracy=0.5 handling=-1 range=1.6 plan_damage=6 ads=10 move=-4 noise=8 plan_range=18
barrel.short = damage=-0.2 accuracy=-0.6 handling=1.2 range=-1.2 ads=-12 move=5 noise=5 plan_range=-14 spread=8
barrel.heavy = damage=0 accuracy=1 handling=-1.1 range=0.2 ads=12 move=-6 recoil=-14 spread=-8
barrel.light = damage=0 accuracy=-0.4 handling=0.9 range=-0.2 ads=-6 move=8 recoil=8 spread=4
barrel.match = damage=0 accuracy=1.1 handling=-0.4 range=0.8 ads=4 move=-2 plan_range=8 spread=-10
optic.reddot = damage=0 accuracy=0 handling=0 range=0 ads=-8 move=-2 spread=-4 zoom=1.2
optic.holo = damage=0 accuracy=0 handling=0 range=0 ads=-6 move=-2 spread=-5 zoom=1.4
optic.prism2x = damage=0 accuracy=0 handling=0 range=0 ads=4 plan_range=10 spread=-8 zoom=2
optic.scope4x = damage=0 accuracy=0 handling=0 range=0 ads=14 plan_range=25 spread=-14 zoom=4
optic.scope8x = damage=0 accuracy=0 handling=0 range=0 ads=28 move=-4 plan_range=40 spread=-18 zoom=8
optic.thermal = damage=0 accuracy=0 handling=0 range=0 ads=16 move=-4 plan_range=30 spread=-10 zoom=3
optic.nightvision = damage=0 accuracy=0 handling=0 range=0 ads=4 move=-2 plan_range=8 spread=-2 zoom=1.6
optic.canted = damage=0 accuracy=0 handling=0 range=0 ads=-6 move=-1 spread=-2
optic.micro = damage=0 accuracy=0 handling=0 range=0 ads=-7 move=-1 spread=-1 zoom=1.1
underbarrel.angled = damage=0 accuracy=0.5 handling=0.4 range=0 ads=-5 move=-2 recoil=-8 spread=-4
underbarrel.vertical = damage=0 accuracy=0.8 handling=-0.3 range=0 ads=4 move=-2 recoil=-14 spread=-2
underbarrel.bipod = damage=0 accuracy=0.4 handling=-1 range=0.3 ads=10 move=-8
underbarrel.laser = damage=0 accuracy=0.5 handling=0 range=0 move=-1
underbarrel.flashlight = damage=0 accuracy=0 handling=-0.1 range=0 move=-2
underbarrel.sling = damage=0 accuracy=0 handling=0.6 range=0 ads=-6 move=2 reload=5
laser.dbla = damage=0 accuracy=0.6 handling=-0.1 range=0 move=-1 spread=-5
magazine.extended = damage=0 accuracy=0 handling=-0.2 range=0 move=-2 reload=12 capacity=60
magazine.drum = damage=0 accuracy=-0.3 handling=-1.5 range=0 ads=12 move=-10 reload=45 capacity=150
magazine.quickdraw = damage=0 accuracy=0 handling=0.4 range=0 reload=-25 capacity=-15
magazine.taped = damage=0 accuracy=-0.2 handling=-0.5 range=0 move=-4 reload=40 capacity=100
magazine.belt = damage=0 accuracy=-0.3 handling=-0.7 range=0 ads=3 move=-5 reload=20 capacity=100
stock.heavy = damage=0 accuracy=1 handling=-1.2 range=0 ads=14 move=-8 recoil=-20
stock.light = damage=0 accuracy=-0.5 handling=1 range=0 ads=-12 move=6 recoil=10
stock.folding = damage=0 accuracy=-0.3 handling=0.7 range=0 ads=-8 move=4 recoil=6
stock.riser = damage=0 accuracy=0.6 handling=-0.2 range=0.4 ads=4 plan_range=8 spread=-8
stock.skeleton = damage=0 accuracy=-0.2 handling=0.8 range=0 ads=-6 move=7 recoil=4
ammo.ap = damage=-0.4 accuracy=0 handling=-0.2 range=0.8 plan_damage=-8 plan_range=10 pen=2
ammo.hollow = damage=0.7 accuracy=0 handling=-0.1 range=-0.6 plan_damage=14 plan_range=-10 pen=0
ammo.tracer = damage=-0.1 accuracy=0.4 handling=0 range=0.2 plan_damage=-2 spread=-5 pen=1
ammo.rubber = damage=-2.5 accuracy=0 handling=0.6 range=-0.5 plan_damage=-45 noise=-10 recoil=-10 pen=0
ammo.subsonic = damage=-0.2 accuracy=0.2 handling=-0.2 range=-1 plan_damage=-5 noise=-25 plan_range=-15 pen=1
"#;
        let text = format!("mod_enabled = 1\n[part_effects]\n{OLD_FULL_PART_EFFECTS}");
        let parsed = parse_settings(&text);
        assert_eq!(parsed.warnings.len(), 1, "{:?}", parsed.warnings);
        assert!(
            parsed.warnings[0].contains("[part_effects] lists built-in defaults"),
            "{:?}",
            parsed.warnings
        );
        let mut parts = 0usize;
        let mut fields = 0usize;
        for line in OLD_FULL_PART_EFFECTS.lines() {
            let (id, values) = line.split_once('=').unwrap();
            let id = id.trim();
            let item =
                crate::config::item_by_id(id).unwrap_or_else(|| panic!("missing item {id}"));
            parts += 1;
            for token in values.split_whitespace() {
                let (name, value) = token.split_once('=').unwrap();
                let field =
                    EffectField::parse(name).unwrap_or_else(|| panic!("bad field {name}"));
                let expected: f32 = value.parse().unwrap();
                fields += 1;
                assert_eq!(
                    builtin_part_effect(item, field),
                    Some(expected),
                    "built-in default {id} {name}"
                );
                assert_eq!(
                    parsed.part_effects.get(id, field),
                    Some(expected),
                    "old table value {id} {name}"
                );
            }
        }
        assert_eq!(parts, 42);
        assert_eq!(fields, 321);
    }

    #[test]
    fn part_effect_overrides_can_add_stock_part_and_new_field() {
        let parsed = parse_settings(
            "[part_effects]\nmuzzle.none = damage=2 reload=10\nmuzzle.suppressor = reload=10\n",
        );
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
        assert_eq!(parsed.part_effects.menu_effect("muzzle.none").damage, 2.0);
        assert_eq!(
            parsed
                .part_effects
                .plan_value("muzzle.none", "reload", 0.0),
            10.0
        );
        assert_eq!(
            parsed
                .part_effects
                .plan_value("muzzle.suppressor", "reload", 0.0),
            10.0
        );
        let items = BTreeMap::from([("muzzle".to_string(), "muzzle.none".to_string())]);
        let plan = crate::config::plan_for_items_with_effects(
            &items,
            None,
            &BTreeMap::new(),
            &parsed.part_effects,
        )
        .unwrap();
        assert_eq!(plan.game_effect.damage, 2.0);
        assert_eq!(plan.stats[6], 110.0);
    }

    #[test]
    fn old_full_gun_list_loads_with_one_warning() {
        let mut text = String::from("mod_enabled = 1\nonly_listed = 0\n\n[guns]\n");
        for index in 0..59 {
            text.push_str(&format!("Gun {index} = 1\n"));
        }
        let parsed = parse_settings(&text);
        assert!(parsed.guns.values().all(|allowed| *allowed));
        assert_eq!(parsed.allowed_gun_count(59), 59);
        assert_eq!(parsed.warnings.len(), 1, "{:?}", parsed.warnings);
        assert!(parsed.warnings[0].contains("[guns] lists guns set to 1"));
    }

    #[test]
    fn empty_gun_list_allows_every_gun_and_exceptions_turn_one_off() {
        let empty = parse_settings("mod_enabled = 1\nonly_listed = 0\n\n[guns]\n");
        assert!(empty.guns.is_empty());
        assert!(empty.warnings.is_empty(), "{:?}", empty.warnings);
        assert!(empty.gun_allowed("Duke 556"));
        assert!(empty.gun_allowed("Any Unlisted Gun"));
        assert_eq!(empty.allowed_gun_count(59), 59);

        let one_off = parse_settings("only_listed = 0\n[guns]\nDuke 556 = 0\n");
        assert!(!one_off.gun_allowed("Duke 556"));
        assert!(one_off.gun_allowed("Kozlov KZ-59"));
        assert_eq!(one_off.allowed_gun_count(59), 58);
        assert!(one_off.warnings.is_empty(), "{:?}", one_off.warnings);
    }

    #[test]
    fn old_reticle_choice_warns_once_and_is_ignored() {
        let parsed = parse_settings(
            "mod_enabled = 1\n[extras]\nreticle_choice = 1\nphoto_mode = 1\n[reticles]\noptic.reddot = holo\noptic.holo = ring\n",
        );
        assert!(parsed.extras.photo_mode);
        assert!(!parsed.extras.loadout_card);
        assert_eq!(parsed.warnings.len(), 1, "{:?}", parsed.warnings);
        assert!(parsed.warnings[0].contains("reticle_choice is gone and ignored"));

        let off = parse_settings("[extras]\nreticle_choice = 0\n");
        assert!(off.warnings.is_empty(), "{:?}", off.warnings);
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
    fn extras_badge_defaults_on_photo_and_card_default_off() {
        let old = parse_settings("mod_enabled = 1\nonly_listed = 0\n[guns]\nDuke 556 = 0\n");
        assert_eq!(old.extras, Extras::default());
        assert!(old.extras.badge);
        assert!(!old.extras.photo_mode && !old.extras.loadout_card);
        assert!(old.warnings.is_empty(), "{:?}", old.warnings);

        let parsed = parse_settings(
            "[extras]\n; comment\nbadge = 1\nphoto_mode = 1\nloadout_card = 1\n",
        );
        assert_eq!(parsed.extras, Extras::ALL_ON);
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);

        let badge_off = parse_settings("[extras]\nbadge = 0\nphoto_mode = 1\nloadout_card = 1\n");
        assert!(!badge_off.extras.badge);
        assert!(badge_off.extras.photo_mode && badge_off.extras.loadout_card);

        let bad = parse_settings(
            "[extras]\nbadge = maybe\nphoto_mode = maybe\nloadout_card = yes\nbogus = 1\n",
        );
        assert_eq!(bad.extras, Extras::default());
        let warnings = bad.warnings.join("\n");
        assert!(warnings.contains("bad value `maybe` for badge"), "{warnings}");
        assert!(warnings.contains("using on (1)"), "{warnings}");
        assert!(warnings.contains("bad value `maybe` for photo_mode"), "{warnings}");
        assert!(warnings.contains("bad value `yes` for loadout_card"), "{warnings}");
        assert!(warnings.contains("unknown extra `bogus`"), "{warnings}");

        // A later valid line wins, and one bad line does not turn off others.
        let mixed = parse_settings(
            "[extras]\nbadge = 0\nbadge = 1\nphoto_mode = 1\nloadout_card = 1\nloadout_card = 0\n",
        );
        assert!(mixed.extras.badge);
        assert!(mixed.extras.photo_mode);
        assert!(!mixed.extras.loadout_card);
        assert!(
            mixed
                .warnings
                .iter()
                .any(|line| line.contains("duplicate extra `badge`")),
            "{:?}",
            mixed.warnings
        );
        assert!(
            mixed
                .warnings
                .iter()
                .any(|line| line.contains("duplicate extra `loadout_card`")),
            "{:?}",
            mixed.warnings
        );

        let crlf_bom = "\u{feff}; keep header\r\nmod_enabled = 1\r\n[extras]\r\nbadge = 1\r\nphoto_mode = 1\r\n";
        assert!(parse_settings(crlf_bom).extras.photo_mode);
        let saved = replace_mod_enabled(crlf_bom, "0");
        assert!(saved.starts_with('\u{feff}'), "{saved:?}");
        assert!(saved.contains("; keep header\r\n"), "{saved:?}");
        assert!(saved.contains("mod_enabled = 0\r\n"), "{saved:?}");
        assert!(saved.contains("photo_mode = 1\r\n"), "{saved:?}");
    }

    #[test]
    fn saves_keep_extras_keys_and_comments() {
        let text = "; keep header\nmod_enabled = 1\n\n[extras]\n; keep extras comment\nbadge = 0\nphoto_mode = 1\nloadout_card = 1\n\n[keys]\n; keep keys comment\nopen_editor = F1\ntoggle = G\nmod_toggle = F8\neditor_photo = P\n";
        let updated = replace_mod_enabled(text, "0");
        assert!(updated.contains("; keep extras comment"), "{updated}");
        assert!(updated.contains("badge = 0"), "{updated}");
        assert!(updated.contains("photo_mode = 1"), "{updated}");
        assert!(updated.contains("loadout_card = 1"), "{updated}");
        assert!(updated.contains("; keep keys comment"), "{updated}");
        assert!(updated.contains("toggle = G"), "{updated}");
        assert!(updated.contains("mod_toggle = F8"), "{updated}");
        assert!(updated.contains("editor_photo = P"), "{updated}");
        assert!(updated.contains("mod_enabled = 0"), "{updated}");
        let parsed = parse_settings(&updated);
        assert!(!parsed.extras.badge);
        assert!(parsed.extras.photo_mode);
        assert!(parsed.extras.loadout_card);
    }

    #[test]
    fn shipped_settings_has_default_extras_and_trimmed_key_section() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../settings.ini");
        let text = fs::read_to_string(&path).unwrap();
        let parsed = parse_settings(&text);
        assert_eq!(parsed.extras, Extras::default());
        assert!(text.contains("badge = 1"), "shipped settings should show badge = 1");
        assert!(parsed.guns.is_empty(), "shipped [guns] should be empty");
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
        assert!(!text.contains("reticle_choice"), "shipped settings still has reticle_choice");
        assert!(!text.contains("[reticles]"), "shipped settings still has [reticles]");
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
        assert!(text.contains("Optional keys keep built-in defaults"));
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

    #[test]
    fn duplicate_part_effect_bad_value_restores_builtin_default() {
        let parsed = parse_settings(
            "[part_effects]\nmuzzle.suppressor = damage=2 accuracy=1\nmuzzle.suppressor = damage=oops\n",
        );
        assert_eq!(
            parsed
                .part_effects
                .get("muzzle.suppressor", EffectField::Damage),
            None,
            "bad duplicate left the earlier tuned damage active"
        );
        assert_eq!(
            parsed.part_effects.menu_effect("muzzle.suppressor").damage,
            crate::stats::item_effect("muzzle.suppressor").damage
        );
        // A valid field from the earlier line is untouched.
        assert_eq!(
            parsed
                .part_effects
                .get("muzzle.suppressor", EffectField::Accuracy),
            Some(1.0)
        );
        assert!(parsed
            .warnings
            .iter()
            .any(|line| line.contains("bad number `oops`")));
    }

    #[test]
    fn write_mod_enabled_creates_missing_file_and_reports_unwritable_path() {
        let dir = std::env::temp_dir().join(format!(
            "bolt-on-settings-write-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test").replace(':', "_")
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("nested").join(SETTINGS_FILE);
        write_mod_enabled(&path, false).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("mod_enabled = 0"), "{text}");
        assert!(!parse_settings(&text).mod_enabled);
        write_mod_enabled(&path, true).unwrap();
        assert!(parse_settings(&fs::read_to_string(&path).unwrap()).mod_enabled);

        // A directory where the file should be is an unwritable path: the
        // error comes back and F8 keeps running with the in-memory state.
        let bad = dir.join("as-directory");
        fs::create_dir_all(&bad).unwrap();
        assert!(write_mod_enabled(&bad, false).is_err());
        assert!(bad.is_dir(), "failed write replaced the directory");
        let leftovers: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains("bolt-on-tmp"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mod_enabled_save_ignores_lines_inside_a_bad_section() {
        let text = "; keep header\nonly_listed = 1\n[bad\nmod_enabled = 1\n[extras]\nbadge = 0\n";
        let updated = replace_mod_enabled(text, "0");
        let parsed = parse_settings(&updated);
        assert!(!parsed.mod_enabled, "{updated}");
        assert!(parsed.only_listed, "{updated}");
        assert!(!parsed.extras.badge, "{updated}");
        assert!(updated.contains("; keep header"), "{updated}");
        assert!(updated.contains("[extras]\nbadge = 0"), "{updated}");
        assert!(
            updated.starts_with("mod_enabled = 0\n; keep header\nonly_listed = 1\n"),
            "{updated}"
        );
    }
}
