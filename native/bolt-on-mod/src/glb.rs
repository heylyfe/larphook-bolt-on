// SPDX-License-Identifier: GPL-3.0-or-later
//! Bolt-On model selection and GLB header checks. The plugin never renders a
//! model by itself; it hands a checked file path to the game model hook.

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlbInfo {
    pub file_len: usize,
    pub json_len: u32,
}

/// Check a binary glTF 2.0 file before it is offered to a model hook.
pub fn validate_glb(path: &Path) -> Result<GlbInfo, String> {
    let data = fs::read(path).map_err(|error| format!("read failed: {error}"))?;
    if data.len() < 20 {
        return Err("file is too short for a GLB".to_string());
    }
    if &data[0..4] != b"glTF" {
        return Err("not a binary glTF file".to_string());
    }
    let version = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    if version != 2 {
        return Err(format!("unsupported glTF version {version}"));
    }
    let declared = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
    if declared != data.len() {
        return Err(format!(
            "declared length {declared} does not match file length {}",
            data.len()
        ));
    }
    let json_len = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);
    let json_type = u32::from_le_bytes([data[16], data[17], data[18], data[19]]);
    if json_type != 0x4E4F_534A {
        return Err("first GLB chunk is not JSON".to_string());
    }
    if json_len == 0 || 20usize.saturating_add(json_len as usize) > data.len() {
        return Err("GLB JSON chunk runs past the file".to_string());
    }
    Ok(GlbInfo {
        file_len: data.len(),
        json_len,
    })
}

/// Pick the Bolt-On stand-in model for a gun family. Same mapping as the editor.
pub fn model_for_family(family: &str) -> Option<&'static str> {
    match family {
        "pistol" | "smg" => Some("carbine"),
        "rifle" => Some("rifle"),
        "sniper" | "lmg" | "shotgun" => Some("marksman"),
        _ => None,
    }
}

pub fn model_path(root: &Path, family: &str) -> Option<PathBuf> {
    let name = model_for_family(family)?;
    Some(
        root.join("assets")
            .join("models")
            .join("guns")
            .join(format!("{name}.glb")),
    )
}
