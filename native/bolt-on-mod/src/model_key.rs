// SPDX-License-Identifier: GPL-3.0-or-later
//! 64-bit model keys (MurmurHash3_x64_128 low 64 bits), the game's shared
//! attachment model catalog, name matching and the editable model table.
//!
//! The game hashes model names case-insensitively with backslashes folded to
//! slashes and seed 0, returning the low 64 bits of MurmurHash3_x64_128.
//! The names below are base meshes from the GTA VI `data.rpf` shared
//! attachment catalog (families such as `w_at_pi`, `w_at_ar`, `w_at_sr`,
//! `w_at_sg`, `w_at_optic`, `w_at_flashlight`, `w_at_vertgrip_01`,
//! `w_at_vertgrip_02`, `w_at_angledgrip_01`, `w_at_suppressor_02` and
//! `w_at_ironsights_01`). LOD suffix meshes (`_hi`, `_mid`) are not models.

use std::collections::BTreeMap;
use std::path::Path;

const C1: u64 = 0x87c3_7b91_1142_53d5;
const C2: u64 = 0x4cf5_ad43_2745_937f;

fn fmix64(mut value: u64) -> u64 {
    value ^= value >> 33;
    value = value.wrapping_mul(0xff51_afd7_ed55_8ccd);
    value ^= value >> 33;
    value = value.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    value ^= value >> 33;
    value
}

fn rotl64(value: u64, amount: u32) -> u64 {
    value.rotate_left(amount)
}

fn fold_name(name: &str) -> Vec<u8> {
    name.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' => byte.to_ascii_lowercase(),
            b'\\' => b'/',
            other => other,
        })
        .collect()
}

/// MurmurHash3_x64_128 low 64 bits, the game's `ModelHash64` for model names.
pub fn model_key64(name: &str) -> u64 {
    let data = fold_name(name);
    let mut h1 = 0u64;
    let mut h2 = 0u64;
    let (chunks, tail) = data.as_chunks::<16>();
    for chunk in chunks {
        let mut k1 = u64::from_le_bytes(chunk[0..8].try_into().unwrap());
        let mut k2 = u64::from_le_bytes(chunk[8..16].try_into().unwrap());
        k1 = k1.wrapping_mul(C1);
        k1 = rotl64(k1, 31);
        k1 = k1.wrapping_mul(C2);
        h1 ^= k1;
        h1 = rotl64(h1, 27);
        h1 = h1.wrapping_add(h2);
        h1 = h1.wrapping_mul(5).wrapping_add(0x52dc_e729);
        k2 = k2.wrapping_mul(C2);
        k2 = rotl64(k2, 33);
        k2 = k2.wrapping_mul(C1);
        h2 ^= k2;
        h2 = rotl64(h2, 31);
        h2 = h2.wrapping_add(h1);
        h2 = h2.wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }
    let mut k1 = 0u64;
    let mut k2 = 0u64;
    for (index, byte) in tail.iter().enumerate() {
        if index < 8 {
            k1 |= (*byte as u64) << (8 * index);
        } else {
            k2 |= (*byte as u64) << (8 * (index - 8));
        }
    }
    if !tail.is_empty() {
        if tail.len() > 8 {
            k2 = k2.wrapping_mul(C2);
            k2 = rotl64(k2, 33);
            k2 = k2.wrapping_mul(C1);
            h2 ^= k2;
        }
        k1 = k1.wrapping_mul(C1);
        k1 = rotl64(k1, 31);
        k1 = k1.wrapping_mul(C2);
        h1 ^= k1;
    }
    h1 ^= data.len() as u64;
    h2 ^= data.len() as u64;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    h1 = fmix64(h1);
    h2 = fmix64(h2);
    h1.wrapping_add(h2)
}

/// One named model key from the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedModel {
    pub name: String,
    pub key: u64,
}

/// Names with one of these words look like weapon attachments. The patterns
/// cover every part slot and part family, including ones with no shared game
/// mesh yet, so a host-provided catalog can add them without a code change.
pub const ATTACHMENT_KEYWORDS: &[&str] = &[
    "suppressor",
    "muzzle",
    "brake",
    "comp",
    "hider",
    "choke",
    "scope",
    "optic",
    "sight",
    "grip",
    "mag",
    "ammo",
    "barrel",
    "stock",
    "paint",
    "skin",
    "bipod",
    "laser",
    "charm",
    "sling",
    "light",
];

/// Base attachment meshes from the shared GTA VI `data.rpf` catalog.
/// `w_at_sg_choke_01` is kept by the `choke` keyword; `w_at_rail` has no
/// attachment keyword, so the startup filter drops it.
pub const GAME_MODEL_NAMES: &[&str] = &[
    "w_at_pi_suppressor_01",
    "w_at_pi_suppressor_02",
    "w_at_pi_muzzle_01",
    "w_at_pi_muzzle_02",
    "w_at_pi_muzzle_03",
    "w_at_pi_optic_dot_01",
    "w_at_pi_optic_dot_02",
    "w_at_pi_optic_holo_01",
    "w_at_pi_optic_holo_02",
    "w_at_pi_flashlight_01",
    "w_at_pi_flashlight_02",
    "w_at_ar_muzzle_01",
    "w_at_ar_muzzle_02",
    "w_at_ar_muzzle_03",
    "w_at_ar_muzzle_04",
    "w_at_ar_mag_01a",
    "w_at_ar_mag_01b",
    "w_at_ar_mag_02a",
    "w_at_ar_mag_02b",
    "w_at_ar_mag_03a",
    "w_at_ar_mag_03b",
    "w_at_sr_suppressor_01",
    "w_at_sr_suppressor_02",
    "w_at_sr_muzzle_01",
    "w_at_sg_suppressor_01",
    "w_at_sg_choke_01",
    "w_at_sg_opticmount_01",
    "w_at_sg_flashlight_mount_01",
    "w_at_optic_scope_01",
    "w_at_optic_scope_02",
    "w_at_optic_scope_03",
    "w_at_optic_scope_04",
    "w_at_optic_scopeinner_01",
    "w_at_optic_holo_01",
    "w_at_optic_holo_02",
    "w_at_optic_dot_01",
    "w_at_optic_dot_02",
    "w_at_optic_dot_03",
    "w_at_optic_riser_01",
    "w_at_optic_riser_02",
    "w_at_optic_rail_01",
    "w_at_flashlight_torch_01",
    "w_at_flashlight_torch_02",
    "w_at_flashlight_mount_01",
    "w_at_flashlight_mount_02",
    "w_at_vertgrip_01",
    "w_at_vertgrip_02",
    "w_at_angledgrip_01",
    "w_at_ironsights_01",
    "w_at_ironsights_01a",
    "w_at_ironsights_01b",
    "w_at_suppressor_01",
    "w_at_suppressor_02",
    "w_at_pi_flashlight_01_b",
    "w_at_pi_flashlight_02_b",
    "w_at_pi_railplate_01",
    "w_at_ar_magpull_01",
    "w_at_ar_mag_01a_follower_01",
    "w_at_sg_choke_01_d01",
    "w_at_sg_follower_01",
    "w_at_sg_shellsaddle_01",
    "w_at_sg_rail_01",
    "w_at_angledgrip_02",
    "w_at_frontgrip_00",
    "w_at_railcover_01",
    "w_at_rail_bottom_01",
    "w_at_rail_bottom_02",
    "w_at_rail_side_01",
    "w_at_rail_side_02",
    "w_at_rail",
    "w_ammo_12g_01",
    "w_ammo_40mm_01",
    "w_ammo_50cal_pistol_01",
    "w_ammo_50cal_rifle_01",
    "w_ammo_556mm_01",
    "w_ammo_762mm_01",
];

/// A plain file next to `config.toml` that maps each part id to one game
/// model name or 64-bit key. Edit one line and press F3 or restart.
pub const ATTACHMENT_MODELS_FILE: &str = "config-attachment-models.toml";

pub fn model_is_attachment_like(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ATTACHMENT_KEYWORDS
        .iter()
        .any(|keyword| lower.contains(keyword))
}

/// The key used while a part is fitted from its shipped GLB file rather than
/// a game catalog model. It is not a game model key; the runtime resolves the
/// engine model key separately when it spawns the part object.
pub fn local_part_key(item: &str) -> u64 {
    model_key64(&format!("bolt-on/assets/models/{item}.glb"))
}

/// All model keys the host exposes with a name.
pub fn game_model_catalog() -> Vec<NamedModel> {
    GAME_MODEL_NAMES
        .iter()
        .map(|name| NamedModel {
            name: (*name).to_string(),
            key: model_key64(name),
        })
        .collect()
}

/// Keep only named models whose name contains an attachment word.
pub fn attachment_models(models: &[NamedModel]) -> Vec<NamedModel> {
    models
        .iter()
        .filter(|model| model_is_attachment_like(&model.name))
        .cloned()
        .collect()
}

fn part_aliases(part: &str) -> Vec<&'static str> {
    match part {
        "suppressor" => vec!["suppressor"],
        "oilcan" => vec!["suppressor", "supp"],
        "compensator" => vec!["compensator", "comp"],
        "brake" => vec!["brake"],
        "flashhider" => vec!["flashhider", "hider"],
        "reddot" => vec!["dot"],
        "holo" => vec!["holo"],
        "prism2x" => vec!["prism", "scope"],
        "scope4x" | "scope8x" => vec!["scope"],
        "thermal" => vec!["thermal", "scope"],
        "nightvision" => vec!["nightvision", "night", "scope"],
        "canted" => vec!["canted", "dot"],
        "micro" => vec!["micro", "dot"],
        "angled" => vec!["angledgrip", "angled", "grip"],
        "vertical" => vec!["vertgrip", "vertical", "vert", "grip"],
        "bipod" => vec!["bipod"],
        "laser" => vec!["laser"],
        "flashlight" => vec!["flashlight", "torch", "light"],
        "sling" => vec!["sling"],
        "extended" | "drum" | "quickdraw" | "taped" | "belt" => vec!["magazine", "mag"],
        "long" | "short" | "heavy" | "match" | "light" => vec!["barrel"],
        "folding" | "riser" | "skeleton" => vec!["stock"],
        "ap" | "hollow" | "tracer" | "rubber" | "subsonic" => vec!["ammo"],
        "olive" | "worn" | "ranger" | "desert" | "night" | "rust" => {
            vec!["paint", "skin"]
        }
        "brass-olive" | "spent-case" | "paracord" | "dogtag" | "medal" | "shell" => {
            vec!["charm"]
        }
        _ => Vec::new(),
    }
}

fn slot_aliases(slot: &str) -> Vec<&'static str> {
    match slot {
        "muzzle" => vec!["muzzle", "suppressor", "compensator", "brake", "hider"],
        "optic" => vec!["optic", "scope", "sight", "dot", "holo"],
        "underbarrel" => vec!["underbarrel"],
        "magazine" => vec!["magazine", "mag"],
        "barrel" => vec!["barrel"],
        "stock" => vec!["stock"],
        "ammo" => vec!["ammo"],
        "charm" => vec!["charm"],
        "paint" => vec!["paint", "skin"],
        _ => Vec::new(),
    }
}

fn model_score(name: &str, slot: &str, item: &str) -> usize {
    let lower = name.to_ascii_lowercase();
    let part = item.rsplit('.').next().unwrap_or(item);
    let part_lower = part.to_ascii_lowercase();
    // Ammo part names carry no caliber, so slot-only matching would pick one
    // arbitrary cartridge for every ammo part. Bind ammo models by explicit
    // table row instead; `auto` leaves it on the logged code-shape fallback.
    if slot == "ammo" {
        return 0;
    }
    // Slot families without a shared mesh still need their own name pattern.
    // Avoid cross-slot matches such as a charm named `shell` taking an ammo
    // model, or paint `olive` taking a charm model.
    let specific = match slot {
        "charm" => vec!["charm"],
        "paint" => vec!["paint", "skin"],
        "barrel" => vec!["barrel"],
        "stock" => vec!["stock"],
        _ => Vec::new(),
    };
    let aliases = if specific.is_empty() {
        part_aliases(&part_lower)
    } else {
        specific
    };
    let mut score = 0usize;
    for (index, alias) in aliases.iter().enumerate() {
        if lower.contains(alias) {
            score += 100usize.saturating_sub(index * 10);
            break;
        }
    }
    for (index, alias) in slot_aliases(slot).iter().enumerate() {
        if lower.contains(alias) {
            score += 20usize.saturating_sub(index * 2);
            break;
        }
    }
    if slot.len() >= 3 && lower.contains(&slot.to_ascii_lowercase()) {
        score += 5;
    }
    score
}

/// Pick the closest matching attachment model by slot and part name.
/// Ties prefer the lower model name, so `_01` wins over `_02`.
pub fn match_attachment_model(
    slot: &str,
    item: &str,
    models: &[NamedModel],
) -> Option<NamedModel> {
    let mut best: Option<(usize, &NamedModel)> = None;
    for model in models {
        if !model_is_attachment_like(&model.name) {
            continue;
        }
        let score = model_score(&model.name, slot, item);
        if score == 0 {
            continue;
        }
        let replace = match best {
            None => true,
            Some((best_score, best_model)) => {
                score > best_score || (score == best_score && model.name < best_model.name)
            }
        };
        if replace {
            best = Some((score, model));
        }
    }
    best.map(|(_, model)| model.clone())
}

fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_quote = false;
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'"' {
            in_quote = !in_quote;
        } else if !in_quote && (byte == b'#' || byte == b';') {
            return &line[..index];
        }
        index += 1;
    }
    line
}

fn clean_token(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1].trim().to_string()
    } else {
        trimmed.to_string()
    }
}

/// Parse the plain `config-attachment-models.toml` table. Returns the mapping
/// and a list of readable warnings for bad lines.
pub fn parse_attachment_model_table(text: &str) -> (BTreeMap<String, String>, Vec<String>) {
    let mut table = BTreeMap::new();
    let mut warnings = Vec::new();
    let mut section: Option<String> = None;
    for (line_no, raw) in text.lines().enumerate() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let name = clean_token(&line[1..line.len() - 1]);
            section = (!name.is_empty() && name != "models").then_some(name);
            continue;
        }
        let Some((left, right)) = line.split_once('=') else {
            warnings.push(format!(
                "attachment models line {}: expected \"part.id\" = \"model name\"",
                line_no + 1
            ));
            continue;
        };
        let mut key = clean_token(left);
        if !key.contains('.') {
            if let Some(name) = &section {
                key = format!("{name}.{key}");
            }
        }
        if key.is_empty() || !key.contains('.') {
            warnings.push(format!(
                "attachment models line {}: bad part name `{key}`",
                line_no + 1
            ));
            continue;
        }
        table.insert(key, clean_token(right));
    }
    (table, warnings)
}

/// Load the model table next to `config.toml`. A missing file is fine: every
/// part then uses name matching. A missing row also uses name matching.
pub fn load_attachment_model_table(root: Option<&Path>) -> (BTreeMap<String, String>, Vec<String>) {
    let Some(root) = root else {
        return (BTreeMap::new(), Vec::new());
    };
    let path = root.join(ATTACHMENT_MODELS_FILE);
    if !path.is_file() {
        return (BTreeMap::new(), Vec::new());
    }
    match std::fs::read_to_string(&path) {
        Ok(text) => parse_attachment_model_table(&text),
        Err(error) => (
            BTreeMap::new(),
            vec![format!(
                "attachment models: cannot read {}: {error}",
                path.display()
            )],
        ),
    }
}

fn parse_hex_key(text: &str) -> Option<u64> {
    let clean = text.trim().replace('_', "");
    let hex = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X"))?;
    u64::from_str_radix(hex, 16).ok()
}

/// Resolve one part to a game model. An explicit row wins; an empty row means
/// no game model; an `auto` row or a missing row uses closest name matching.
pub fn resolve_attachment_model(
    slot: &str,
    item: &str,
    models: &[NamedModel],
    table: &BTreeMap<String, String>,
) -> Option<NamedModel> {
    if let Some(choice) = table.get(item) {
        let choice = choice.trim();
        if choice.is_empty() {
            return None;
        }
        if !choice.eq_ignore_ascii_case("auto") {
            if let Some(key) = parse_hex_key(choice) {
                return models.iter().find(|model| model.key == key).cloned();
            }
            return models
                .iter()
                .find(|model| model.name.eq_ignore_ascii_case(choice))
                .cloned();
        }
    }
    match_attachment_model(slot, item, models)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog_with(names: &[&str]) -> Vec<NamedModel> {
        names
            .iter()
            .map(|name| NamedModel {
                name: (*name).to_string(),
                key: model_key64(name),
            })
            .collect()
    }

    #[test]
    fn model_keys_match_published_gta_vi_hashes() {
        // Published Prefix Hash64 values from the GTA VI weapon catalog.
        assert_eq!(model_key64("w_at_pi"), 0x6992_3327_80B2_2FCE);
        assert_eq!(model_key64("w_at_ar"), 0x2930_30CC_2B06_65CC);
        assert_eq!(model_key64("w_at_rail"), 0x2584_DF5B_C608_0ACB);
        // Case and backslash folding.
        assert_eq!(model_key64("W_AT_PI"), model_key64("w_at_pi"));
        assert_eq!(model_key64("w_at\\pi"), model_key64("w_at/pi"));
        // Known attachment keys from the catalog names.
        assert_eq!(model_key64("w_at_pi_suppressor_01"), 0x70E9_9EEA_ABEE_0EC2);
        assert_eq!(model_key64("w_at_pi_suppressor_02"), 0x8C6D_4D18_F1E2_1EEA);
        assert_eq!(model_key64("w_at_ar_muzzle_01"), 0x5B73_7776_4C2D_77FB);
        assert_eq!(model_key64("w_at_optic_scope_01"), 0xD7B0_5D61_62DE_60B4);
    }

    #[test]
    fn catalog_keeps_only_attachment_names() {
        let all = game_model_catalog();
        assert!(all.iter().any(|model| model.name == "w_at_rail"));
        let kept = attachment_models(&all);
        assert!(kept.iter().all(|model| model_is_attachment_like(&model.name)));
        assert!(!kept.iter().any(|model| model.name == "w_at_rail"));
        assert!(kept.iter().any(|model| model.name == "w_at_sg_choke_01"));
        assert!(kept.iter().any(|model| model.name == "w_ammo_556mm_01"));
        assert!(kept.iter().any(|model| model.name == "w_at_frontgrip_00"));
        assert!(kept.iter().any(|model| model.name == "w_at_ironsights_01a"));
        for keyword in ATTACHMENT_KEYWORDS {
            assert!(
                model_is_attachment_like(&format!("w_at_test_{keyword}_01")),
                "keyword {keyword} is not accepted"
            );
        }
        assert!(!model_is_attachment_like("w_at_pi"));
    }

    #[test]
    fn name_matching_picks_suppressor_brake_scope_grip_and_mag() {
        let models = catalog_with(&[
            "w_at_pi_suppressor_01",
            "w_at_pi_muzzle_01",
            "w_at_optic_scope_01",
            "w_at_vertgrip_01",
            "w_at_angledgrip_01",
            "w_at_ar_mag_01a",
            "w_at_rail",
        ]);
        assert_eq!(
            match_attachment_model("muzzle", "muzzle.suppressor", &models)
                .unwrap()
                .name,
            "w_at_pi_suppressor_01"
        );
        let brake = match_attachment_model("muzzle", "muzzle.brake", &models).unwrap();
        assert!(brake.name.contains("muzzle"), "{}", brake.name);
        assert_eq!(
            match_attachment_model("optic", "optic.scope4x", &models)
                .unwrap()
                .name,
            "w_at_optic_scope_01"
        );
        assert_eq!(
            match_attachment_model("underbarrel", "underbarrel.vertical", &models)
                .unwrap()
                .name,
            "w_at_vertgrip_01"
        );
        assert_eq!(
            match_attachment_model("underbarrel", "underbarrel.angled", &models)
                .unwrap()
                .name,
            "w_at_angledgrip_01"
        );
        assert_eq!(
            match_attachment_model("magazine", "magazine.extended", &models)
                .unwrap()
                .name,
            "w_at_ar_mag_01a"
        );
        assert!(match_attachment_model("charm", "charm.paracord", &models).is_none());
    }

    #[test]
    fn name_matching_covers_barrel_stock_ammo_paint_bipod_laser_and_charm() {
        let models = catalog_with(&[
            "w_test_barrel_01",
            "w_test_stock_01",
            "w_ammo_12g_01",
            "w_ammo_556mm_01",
            "w_ammo_762mm_01",
            "w_test_paint_01",
            "w_test_bipod_01",
            "w_test_laser_01",
            "w_test_charm_01",
        ]);
        let pick = |slot: &str, item: &str| {
            match_attachment_model(slot, item, &models).map(|model| model.name)
        };
        assert_eq!(
            pick("barrel", "barrel.long").as_deref(),
            Some("w_test_barrel_01")
        );
        assert_eq!(
            pick("stock", "stock.heavy").as_deref(),
            Some("w_test_stock_01")
        );
        assert!(pick("ammo", "ammo.ap").is_none());
        assert_eq!(
            pick("paint", "paint.olive").as_deref(),
            Some("w_test_paint_01")
        );
        assert_eq!(
            pick("underbarrel", "underbarrel.bipod").as_deref(),
            Some("w_test_bipod_01")
        );
        assert_eq!(
            pick("underbarrel", "underbarrel.laser").as_deref(),
            Some("w_test_laser_01")
        );
        assert_eq!(
            pick("charm", "charm.shell").as_deref(),
            Some("w_test_charm_01")
        );
        // Real ammo models bind through an explicit table row.
        let ammo = catalog_with(&["w_ammo_12g_01", "w_ammo_556mm_01", "w_ammo_762mm_01"]);
        let mut table = BTreeMap::new();
        table.insert(
            "ammo.subsonic".to_string(),
            "w_ammo_762mm_01".to_string(),
        );
        assert_eq!(
            resolve_attachment_model("ammo", "ammo.subsonic", &ammo, &table)
                .unwrap()
                .name,
            "w_ammo_762mm_01"
        );
    }

    #[test]
    fn table_override_and_auto_row_work() {
        let models = catalog_with(&["w_at_pi_suppressor_01", "w_at_pi_suppressor_02"]);
        let (table, warnings) = parse_attachment_model_table(
            "# comment\n[models]\n\"muzzle.suppressor\" = \"w_at_pi_suppressor_02\"\n\"muzzle.oilcan\" = \"auto\"\n\"charm.paracord\" = \"\"\nbad line\n",
        );
        assert_eq!(warnings.len(), 1);
        assert_eq!(
            resolve_attachment_model("muzzle", "muzzle.suppressor", &models, &table)
                .unwrap()
                .name,
            "w_at_pi_suppressor_02"
        );
        assert_eq!(
            resolve_attachment_model("muzzle", "muzzle.oilcan", &models, &table)
                .unwrap()
                .name,
            "w_at_pi_suppressor_01"
        );
        assert!(resolve_attachment_model("charm", "charm.paracord", &models, &table).is_none());
    }
}
