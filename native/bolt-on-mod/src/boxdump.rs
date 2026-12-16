// SPDX-License-Identifier: GPL-3.0-or-later
//! In-game model box dump: look up every catalog model and every gun root
//! model from `sound.rs` once through `LookupModelByKey`, then write one JSON
//! and one readable text file under `<Larp>\logs`. Missing models and failed
//! lookups become `found: false` rows and the dump continues.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::host::ModelBoxLookup;
use crate::model_key::{self, NamedModel};

pub const DUMP_JSON_FILE: &str = "bolt-on-model-boxes.json";
pub const DUMP_TEXT_FILE: &str = "bolt-on-model-boxes.txt";
/// Never look up more names than the full catalog plus sound.rs gun models.
pub const MAX_MODELS: usize = 121;
/// Small delay between lookups so model streaming is not spammed.
pub const STEP_DELAY_MS: u64 = 50;
/// A full dump stops safely after this time.
pub const MAX_TIME_MS: u64 = 60_000;

#[derive(Clone, Debug, PartialEq)]
pub struct DumpRow {
    pub name: String,
    pub key: u64,
    pub found: bool,
    pub min: Option<[f32; 3]>,
    pub max: Option<[f32; 3]>,
    pub model_index: Option<u32>,
    pub handle: Option<u64>,
    pub timestamp: String,
}

impl DumpRow {
    pub fn from_lookup(
        name: &str,
        key: u64,
        lookup: Option<ModelBoxLookup>,
        timestamp: String,
    ) -> Self {
        match lookup {
            Some(found) => {
                let bounds = found.bounds.filter(|bounds| bounds.is_sane());
                Self {
                    name: name.to_string(),
                    key,
                    found: true,
                    min: bounds.map(|bounds| bounds.min),
                    max: bounds.map(|bounds| bounds.max),
                    model_index: Some(found.model_index),
                    handle: Some(found.handle),
                    timestamp,
                }
            }
            None => Self {
                name: name.to_string(),
                key,
                found: false,
                min: None,
                max: None,
                model_index: None,
                handle: None,
                timestamp,
            },
        }
    }
}

/// Every model name the catalog knows (121 names) plus every gun root model
/// in `sound.rs`, in catalog order with no duplicates. The 45 gun root names
/// are already in the catalog's Weapon group, so the union is 121 names.
pub fn dump_names() -> Vec<NamedModel> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (name, _) in model_key::model_catalog_entries() {
        if seen.insert(name) {
            out.push(NamedModel {
                name: name.to_string(),
                key: model_key::model_key64(name),
            });
        }
    }
    for (_, name) in crate::sound::GUN_MODEL_NAMES {
        if seen.insert(*name) {
            out.push(NamedModel {
                name: (*name).to_string(),
                key: model_key::model_key64(name),
            });
        }
    }
    out
}

/// The `logs` folder under the LarpCity root. The installed asset root is
/// `<Larp>\mods\BoltOn`, so go up two folders for `<Larp>\logs`.
pub fn logs_dir(root: Option<&Path>) -> PathBuf {
    if let Some(explicit) =
        std::env::var_os("BOLT_ON_MODEL_BOX_DUMP_DIR").filter(|value| !value.is_empty())
    {
        return PathBuf::from(explicit);
    }
    if let Some(root) = root {
        let is_bolt_on = root
            .file_name()
            .map(|name| name.to_string_lossy().eq_ignore_ascii_case("BoltOn"))
            .unwrap_or(false);
        let parent_is_mods = root
            .parent()
            .and_then(|parent| parent.file_name())
            .map(|name| name.to_string_lossy().eq_ignore_ascii_case("mods"))
            .unwrap_or(false);
        if is_bolt_on && parent_is_mods {
            if let Some(larp_root) = root.parent().and_then(|parent| parent.parent()) {
                return larp_root.join("logs");
            }
        }
        return root.join("logs");
    }
    PathBuf::from("logs")
}

/// `<logs>\bolt-on-model-boxes.json` and `.txt` for the given asset root.
pub fn dump_paths(root: Option<&Path>) -> (PathBuf, PathBuf) {
    let dir = logs_dir(root);
    (dir.join(DUMP_JSON_FILE), dir.join(DUMP_TEXT_FILE))
}

pub fn utc_timestamp_now() -> String {
    format_utc(SystemTime::now())
}

/// ISO 8601 UTC timestamp, seconds precision, e.g. `2026-12-16T00:44:55Z`.
pub fn format_utc(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let days = seconds.div_euclid(86_400);
    let rem = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Howard Hinnant's civil-from-days algorithm, days since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_number(value: f32) -> String {
    if value.is_finite() {
        format!("{value}")
    } else {
        "null".to_string()
    }
}

fn json_vec3(values: [f32; 3]) -> String {
    format!(
        "[{}, {}, {}]",
        json_number(values[0]),
        json_number(values[1]),
        json_number(values[2])
    )
}

fn json_optional_vec3(values: Option<[f32; 3]>) -> String {
    values.map(json_vec3).unwrap_or_else(|| "null".to_string())
}

fn json_optional_u32(value: Option<u32>) -> String {
    value
        .map(|number| number.to_string())
        .unwrap_or_else(|| "null".to_string())
}

fn json_optional_handle(value: Option<u64>) -> String {
    value
        .map(|handle| format!("\"0x{handle:016X}\""))
        .unwrap_or_else(|| "null".to_string())
}

pub fn render_json(
    started_at: &str,
    planned: usize,
    rows: &[DumpRow],
    stopped_reason: Option<&str>,
) -> String {
    let found = rows.iter().filter(|row| row.found).count();
    let missing = rows.len() - found;
    let generated_at = utc_timestamp_now();
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"schema_version\": 1,\n");
    out.push_str("  \"tool\": \"bolt-on-model-box-dump\",\n");
    out.push_str(&format!("  \"started_at\": {},\n", json_escape(started_at)));
    out.push_str(&format!(
        "  \"generated_at\": {},\n",
        json_escape(&generated_at)
    ));
    out.push_str(&format!("  \"planned\": {planned},\n"));
    out.push_str(&format!("  \"checked\": {},\n", rows.len()));
    out.push_str(&format!("  \"found\": {found},\n"));
    out.push_str(&format!("  \"missing\": {missing},\n"));
    out.push_str(&format!(
        "  \"stopped\": {},\n",
        if stopped_reason.is_some() {
            "true"
        } else {
            "false"
        }
    ));
    out.push_str(&format!(
        "  \"stop_reason\": {},\n",
        stopped_reason
            .map(json_escape)
            .unwrap_or_else(|| "null".to_string())
    ));
    out.push_str("  \"rows\": [\n");
    for (index, row) in rows.iter().enumerate() {
        out.push_str("    {\n");
        out.push_str(&format!("      \"name\": {},\n", json_escape(&row.name)));
        out.push_str(&format!("      \"key\": \"0x{:016X}\",\n", row.key));
        out.push_str(&format!(
            "      \"found\": {},\n",
            if row.found { "true" } else { "false" }
        ));
        out.push_str(&format!(
            "      \"min\": {},\n",
            json_optional_vec3(row.min)
        ));
        out.push_str(&format!(
            "      \"max\": {},\n",
            json_optional_vec3(row.max)
        ));
        out.push_str(&format!(
            "      \"model_index\": {},\n",
            json_optional_u32(row.model_index)
        ));
        out.push_str(&format!(
            "      \"handle\": {},\n",
            json_optional_handle(row.handle)
        ));
        out.push_str(&format!(
            "      \"timestamp\": {}\n",
            json_escape(&row.timestamp)
        ));
        if index + 1 < rows.len() {
            out.push_str("    },\n");
        } else {
            out.push_str("    }\n");
        }
    }
    out.push_str("  ]\n");
    out.push_str("}\n");
    out
}

fn fmt3(values: [f32; 3]) -> String {
    format!("[{:.4}, {:.4}, {:.4}]", values[0], values[1], values[2])
}

pub fn render_text(
    started_at: &str,
    planned: usize,
    rows: &[DumpRow],
    stopped_reason: Option<&str>,
) -> String {
    let found = rows.iter().filter(|row| row.found).count();
    let missing = rows.len() - found;
    let mut out = String::new();
    out.push_str("Bolt-On model box dump\n");
    out.push_str(&format!("started: {started_at}\n"));
    out.push_str(&format!(
        "planned: {planned}  checked: {}  found: {found}  missing: {missing}  stopped: {}\n",
        rows.len(),
        if stopped_reason.is_some() {
            "yes"
        } else {
            "no"
        }
    ));
    if let Some(reason) = stopped_reason {
        out.push_str(&format!("stop reason: {reason}\n"));
    }
    out.push_str("Each row: name, hex key, found or not found, box min/max in metres, model index, handle, timestamp.\n\n");
    for row in rows {
        if row.found {
            let min = row.min.map(fmt3).unwrap_or_else(|| "none".to_string());
            let max = row.max.map(fmt3).unwrap_or_else(|| "none".to_string());
            let index = row
                .model_index
                .map(|value| value.to_string())
                .unwrap_or_else(|| "none".to_string());
            let handle = row
                .handle
                .map(|value| format!("0x{value:016X}"))
                .unwrap_or_else(|| "none".to_string());
            out.push_str(&format!(
                "name {}  key 0x{:016X}  found  box min {min}  max {max}  model_index {index}  handle {handle}  timestamp {}\n",
                row.name, row.key, row.timestamp
            ));
        } else {
            out.push_str(&format!(
                "name {}  key 0x{:016X}  not found  timestamp {}\n",
                row.name, row.key, row.timestamp
            ));
        }
    }
    out
}

/// Write both dump files under `<Larp>\logs`. Returns the written paths.
pub fn write_result(
    root: Option<&Path>,
    started_at: &str,
    planned: usize,
    rows: &[DumpRow],
    stopped_reason: Option<&str>,
) -> Result<(PathBuf, PathBuf), String> {
    let (json_path, text_path) = dump_paths(root);
    if let Some(parent) = json_path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let json = render_json(started_at, planned, rows, stopped_reason);
    let text = render_text(started_at, planned, rows, stopped_reason);
    crate::log::with_lock(|| {
        fs::write(&json_path, json).map_err(|error| format!("{}: {error}", json_path.display()))?;
        fs::write(&text_path, text).map_err(|error| format!("{}: {error}", text_path.display()))?;
        Ok((json_path, text_path))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_utc_is_iso_8601() {
        assert_eq!(format_utc(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        assert_eq!(
            format_utc(UNIX_EPOCH + std::time::Duration::from_secs(1_797_382_136)),
            "2026-12-16T00:48:56Z"
        );
    }

    #[test]
    fn dump_names_covers_catalog_and_every_sound_gun_model() {
        let names = dump_names();
        assert_eq!(names.len(), 121);
        assert_eq!(names.len(), MAX_MODELS);
        let unique: BTreeSet<&str> = names.iter().map(|model| model.name.as_str()).collect();
        assert_eq!(unique.len(), 121);
        for (name, _) in model_key::model_catalog_entries() {
            assert!(unique.contains(name), "catalog name missing: {name}");
        }
        for (_, name) in crate::sound::GUN_MODEL_NAMES {
            assert!(unique.contains(*name), "sound.rs gun model missing: {name}");
        }
        for model in &names {
            assert_eq!(model.key, model_key::model_key64(&model.name));
        }
    }

    #[test]
    fn row_text_and_json_show_found_and_not_found() {
        let found = DumpRow {
            name: "w_at_pi_suppressor_01".to_string(),
            key: 0x70E9_9EEA_ABEE_0EC2,
            found: true,
            min: Some([-0.1, -0.02, -0.02]),
            max: Some([0.1, 0.02, 0.02]),
            model_index: Some(42),
            handle: Some(0x7FF6_0000_1000),
            timestamp: "2026-12-16T00:44:55Z".to_string(),
        };
        let missing = DumpRow::from_lookup(
            "w_at_missing_01",
            0x1234,
            None,
            "2026-12-16T00:44:56Z".to_string(),
        );
        let rows = vec![found, missing];
        let json = render_json("2026-12-16T00:44:54Z", 2, &rows, Some("stop switch"));
        assert!(json.contains("\"schema_version\": 1"));
        assert!(json.contains("\"planned\": 2"));
        assert!(json.contains("\"stopped\": true"));
        assert!(json.contains("\"stop_reason\": \"stop switch\""));
        assert!(json.contains("\"name\": \"w_at_pi_suppressor_01\""));
        assert!(json.contains("\"key\": \"0x70E99EEAABEE0EC2\""));
        assert!(json.contains("\"found\": true"));
        assert!(json.contains("\"min\": [-0.1, -0.02, -0.02]"));
        assert!(json.contains("\"handle\": \"0x00007FF600001000\""));
        assert!(json.contains("\"found\": false"));
        assert!(json.contains("\"min\": null"));
        let text = render_text("2026-12-16T00:44:54Z", 2, &rows, None);
        assert!(text.contains("Bolt-On model box dump"));
        assert!(text.contains("found") && text.contains("not found"));
        assert!(text.contains("name w_at_pi_suppressor_01  key 0x70E99EEAABEE0EC2  found"));
        assert!(text.contains("model_index 42  handle 0x00007FF600001000"));
        assert!(text.contains("name w_at_missing_01  key 0x0000000000001234  not found"));
    }
}
