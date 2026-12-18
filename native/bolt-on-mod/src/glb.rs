// SPDX-License-Identifier: GPL-3.0-or-later
//! Bolt-On model selection, GLB header checks and attachment node reading.
//! The gun model owns one node per attachment slot named `attach:<slot>` with
//! its own translation and scale. The runtime places each part at that node;
//! if the node is missing, that part is skipped and logged.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::shape::GunBounds;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlbInfo {
    pub file_len: usize,
    pub json_len: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttachmentNode {
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}

impl Default for AttachmentNode {
    fn default() -> Self {
        Self {
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        }
    }
}

impl AttachmentNode {
    pub fn is_sane(&self) -> bool {
        self.translation.iter().all(|v| v.is_finite())
            && self.rotation.iter().all(|v| v.is_finite())
            && self.scale.iter().all(|v| v.is_finite() && v.abs() > 1e-6)
    }
}

/// A gun model read from an optional GLB override or the game host.
#[derive(Clone, Debug, PartialEq)]
pub struct GunModel {
    pub bounds: GunBounds,
    pub nodes: BTreeMap<String, AttachmentNode>,
}

/// Read the gun model's bounding box and `attach:<slot>` nodes from a GLB.
pub fn model_info(path: &Path) -> Result<GunModel, String> {
    let data = fs::read(path).map_err(|error| format!("read failed: {error}"))?;
    let info = validate_glb_bytes(&data)?;
    let json_bytes = &data[20..20 + info.json_len as usize];
    let nodes = parse_attachment_nodes(json_bytes)?;
    let bounds = parse_bounds(json_bytes)?;
    if !bounds.is_sane() {
        return Err("GLB has no valid POSITION bounds".to_string());
    }
    Ok(GunModel { bounds, nodes })
}

/// Check a binary glTF 2.0 file before it is offered to a model hook.
pub fn validate_glb(path: &Path) -> Result<GlbInfo, String> {
    let data = fs::read(path).map_err(|error| format!("read failed: {error}"))?;
    validate_glb_bytes(&data)
}

fn validate_glb_bytes(data: &[u8]) -> Result<GlbInfo, String> {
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
    let json_end = 20usize
        .checked_add(json_len as usize)
        .filter(|end| *end <= data.len())
        .ok_or_else(|| "GLB JSON chunk runs past the file".to_string())?;
    if json_len == 0 {
        return Err("GLB JSON chunk is empty".to_string());
    }
    let mut offset = json_end;
    let mut bin_seen = false;
    while offset < data.len() {
        if data.len() - offset < 8 {
            return Err("GLB chunk header runs past the file".to_string());
        }
        let chunk_len = u32::from_le_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]) as usize;
        let chunk_type = u32::from_le_bytes([
            data[offset + 4],
            data[offset + 5],
            data[offset + 6],
            data[offset + 7],
        ]);
        let chunk_end = offset
            .checked_add(8)
            .and_then(|start| start.checked_add(chunk_len))
            .filter(|end| *end <= data.len())
            .ok_or_else(|| "GLB chunk runs past the file".to_string())?;
        if chunk_type == 0x004E_4942 {
            if bin_seen || chunk_len == 0 {
                return Err("GLB BIN chunk is empty or duplicated".to_string());
            }
            bin_seen = true;
        }
        offset = chunk_end;
    }
    if offset != data.len() {
        return Err("GLB chunks do not cover the file".to_string());
    }
    Ok(GlbInfo {
        file_len: data.len(),
        json_len,
    })
}

type Mounts = BTreeMap<String, AttachmentNode>;
type RifleEntry = (String, Mounts);

struct Json<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Json<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn skip_ws(&mut self) {
        while self
            .bytes
            .get(self.at)
            .map(|b| b.is_ascii_whitespace())
            .unwrap_or(false)
        {
            self.at += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.at).copied()
    }

    fn take(&mut self, expected: u8) -> bool {
        self.skip_ws();
        if self.bytes.get(self.at) == Some(&expected) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn string(&mut self) -> Option<String> {
        self.skip_ws();
        if self.bytes.get(self.at) != Some(&b'"') {
            return None;
        }
        self.at += 1;
        let mut out = String::new();
        while let Some(&b) = self.bytes.get(self.at) {
            self.at += 1;
            match b {
                b'"' => return Some(out),
                b'\\' => {
                    let esc = *self.bytes.get(self.at)?;
                    self.at += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hex = self.bytes.get(self.at..self.at + 4)?;
                            let text = std::str::from_utf8(hex).ok()?;
                            let code = u32::from_str_radix(text, 16).ok()?;
                            out.push(char::from_u32(code)?);
                            self.at += 4;
                        }
                        _ => return None,
                    }
                }
                _ => out.push(b as char),
            }
        }
        None
    }

    fn number(&mut self) -> Option<f64> {
        self.skip_ws();
        let start = self.at;
        while let Some(&b) = self.bytes.get(self.at) {
            if b.is_ascii_digit() || matches!(b, b'-' | b'+' | b'.' | b'e' | b'E') {
                self.at += 1;
            } else {
                break;
            }
        }
        if start == self.at {
            return None;
        }
        std::str::from_utf8(&self.bytes[start..self.at])
            .ok()?
            .parse::<f64>()
            .ok()
    }

    fn array<const N: usize>(&mut self) -> Option<[f32; N]> {
        if !self.take(b'[') {
            return None;
        }
        let mut out = [0.0f32; N];
        for (index, slot) in out.iter_mut().enumerate() {
            *slot = self.number()? as f32;
            if index + 1 < N && !self.take(b',') {
                return None;
            }
        }
        if self.take(b',') {
            // More elements than expected: skip them, then close the array.
            loop {
                if !self.skip_value() {
                    return None;
                }
                if self.take(b']') {
                    return Some(out);
                }
                if !self.take(b',') {
                    return None;
                }
            }
        }
        if !self.take(b']') {
            return None;
        }
        Some(out)
    }

    /// Consume a JSON array token and return its first three numbers only if
    /// the array has exactly three entries. Non-3 arrays are skipped safely,
    /// which matters because glTF accessors include scalar/vec2/vec4 min/max.
    fn array3(&mut self) -> Option<[f32; 3]> {
        if self.peek() != Some(b'[') {
            self.skip_value();
            return None;
        }
        self.at += 1;
        let mut values = Vec::new();
        loop {
            if self.take(b']') {
                break;
            }
            values.push(self.number()? as f32);
            if self.take(b',') {
                continue;
            }
            if self.take(b']') {
                break;
            }
            return None;
        }
        if values.len() == 3 {
            Some([values[0], values[1], values[2]])
        } else {
            None
        }
    }

    fn skip_value(&mut self) -> bool {
        self.skip_value_depth(0)
    }

    fn skip_value_depth(&mut self, depth: usize) -> bool {
        // A corrupt GLB or index.json can nest arrays/objects thousands deep.
        // Stop before the native stack overflows; a valid glTF payload stays
        // far below this limit.
        const MAX_JSON_DEPTH: usize = 64;
        if depth > MAX_JSON_DEPTH {
            return false;
        }
        match self.peek() {
            Some(b'"') => self.string().is_some(),
            Some(b'{') => {
                self.at += 1;
                if self.take(b'}') {
                    return true;
                }
                loop {
                    if self.string().is_none()
                        || !self.take(b':')
                        || !self.skip_value_depth(depth + 1)
                    {
                        return false;
                    }
                    if self.take(b'}') {
                        return true;
                    }
                    if !self.take(b',') {
                        return false;
                    }
                }
            }
            Some(b'[') => {
                self.at += 1;
                if self.take(b']') {
                    return true;
                }
                loop {
                    if !self.skip_value_depth(depth + 1) {
                        return false;
                    }
                    if self.take(b']') {
                        return true;
                    }
                    if !self.take(b',') {
                        return false;
                    }
                }
            }
            Some(_) => {
                self.skip_ws();
                let start = self.at;
                while let Some(&b) = self.bytes.get(self.at) {
                    if b.is_ascii_alphanumeric()
                        || matches!(b, b'-' | b'+' | b'.')
                    {
                        self.at += 1;
                    } else {
                        break;
                    }
                }
                self.at > start
            }
            None => false,
        }
    }
}

/// Read the `attach:<slot>` nodes from a GLB's own JSON chunk. Freshly built
/// models carry these nodes; for an older shipped GLB without embedded nodes,
/// the sibling `index.json` mount table (translation and scale) is used.
pub fn attachment_nodes(path: &Path) -> Result<BTreeMap<String, AttachmentNode>, String> {
    let data = fs::read(path).map_err(|error| format!("read failed: {error}"))?;
    let info = validate_glb_bytes(&data)?;
    let json_bytes = &data[20..20 + info.json_len as usize];
    let nodes = parse_attachment_nodes(json_bytes)?;
    if !nodes.is_empty() {
        return Ok(nodes);
    }
    attachment_nodes_from_index(path).or(Ok(nodes))
}

fn attachment_nodes_from_index(model_path: &Path) -> Result<BTreeMap<String, AttachmentNode>, String> {
    let Some(stem) = model_path.file_stem().and_then(|name| name.to_str()) else {
        return Err("model file has no name".to_string());
    };
    let Some(parent) = model_path.parent() else {
        return Err("model file has no folder".to_string());
    };
    let text = fs::read_to_string(parent.join("index.json"))
        .map_err(|error| format!("model index read failed: {error}"))?;
    let mut json = Json::new(text.as_bytes());
    let mut out = BTreeMap::new();
    if !json.take(b'{') {
        return Err("model index is not an object".to_string());
    }
    loop {
        if json.take(b'}') {
            break;
        }
        let Some(key) = json.string() else {
            return Err("model index has a bad key".to_string());
        };
        if !json.take(b':') {
            return Err("model index is missing ':'".to_string());
        }
        if key == "rifles" {
            if !json.take(b'[') {
                return Err("model index rifles is not an array".to_string());
            }
            loop {
                if json.take(b']') {
                    break;
                }
                let Some((id, mounts)) = parse_rifle_entry(&mut json)? else {
                    return Err("bad rifle entry in model index".to_string());
                };
                if id == stem {
                    out = mounts;
                }
                if json.take(b',') {
                    continue;
                }
                if json.take(b']') {
                    break;
                }
                return Err("model index rifles array is malformed".to_string());
            }
        } else if !json.skip_value() {
            return Err(format!("model index bad value for `{key}`"));
        }
        if json.take(b',') {
            continue;
        }
        if json.take(b'}') {
            break;
        }
        return Err("model index top level is malformed".to_string());
    }
    Ok(out)
}

fn parse_rifle_entry(json: &mut Json<'_>) -> Result<Option<RifleEntry>, String> {
    if json.peek() != Some(b'{') {
        return Err("rifle entry is not an object".to_string());
    }
    json.at += 1;
    let mut id = String::new();
    let mut mounts = BTreeMap::new();
    loop {
        if json.take(b'}') {
            break;
        }
        let Some(field) = json.string() else {
            return Err("rifle entry has a bad field".to_string());
        };
        if !json.take(b':') {
            return Err("rifle entry is missing ':'".to_string());
        }
        if field == "id" {
            id = json.string().unwrap_or_default();
        } else if field == "mounts" {
            mounts = parse_mounts(json)?;
        } else if !json.skip_value() {
            return Err("rifle entry has a bad value".to_string());
        }
        if json.take(b',') {
            continue;
        }
        if json.take(b'}') {
            break;
        }
        return Err("rifle entry is malformed".to_string());
    }
    Ok(Some((id, mounts)))
}

fn parse_mounts(json: &mut Json<'_>) -> Result<Mounts, String> {
    let mut out = BTreeMap::new();
    if json.peek() != Some(b'{') {
        return Err("mounts is not an object".to_string());
    }
    json.at += 1;
    loop {
        if json.take(b'}') {
            break;
        }
        let Some(slot) = json.string() else {
            return Err("mount has a bad slot".to_string());
        };
        if !json.take(b':') || json.peek() != Some(b'{') {
            return Err("mount value is not an object".to_string());
        }
        json.at += 1;
        let mut node = AttachmentNode::default();
        loop {
            if json.take(b'}') {
                break;
            }
            let Some(field) = json.string() else {
                return Err("mount has a bad field".to_string());
            };
            if !json.take(b':') {
                return Err("mount is missing ':'".to_string());
            }
            match field.as_str() {
                "offset" | "translation" => {
                    if let Some(v) = json.array::<3>() {
                        node.translation = v;
                    }
                }
                "scale" => {
                    if let Some(v) = json.array::<3>() {
                        node.scale = v;
                    }
                }
                "rotation" => {
                    if !json.skip_value() {
                        return Err("mount has a bad rotation".to_string());
                    }
                }
                _ => {
                    if !json.skip_value() {
                        return Err("mount has a bad value".to_string());
                    }
                }
            }
            if json.take(b',') {
                continue;
            }
            if json.take(b'}') {
                break;
            }
            return Err("mount fields are malformed".to_string());
        }
        if node.is_sane() {
            out.insert(slot, node);
        }
        if json.take(b',') {
            continue;
        }
        if json.take(b'}') {
            break;
        }
        return Err("mounts object is malformed".to_string());
    }
    Ok(out)
}

fn position_accessors(json_bytes: &[u8]) -> std::collections::BTreeSet<usize> {
    let needle = b"\"POSITION\"";
    let mut out = std::collections::BTreeSet::new();
    let mut at = 0usize;
    while at + needle.len() <= json_bytes.len() {
        let Some(rel) = json_bytes[at..]
            .windows(needle.len())
            .position(|window| window == needle)
        else {
            break;
        };
        let mut cursor = at + rel + needle.len();
        at = cursor;
        while json_bytes
            .get(cursor)
            .is_some_and(|byte| byte.is_ascii_whitespace())
        {
            cursor += 1;
        }
        if json_bytes.get(cursor) != Some(&b':') {
            continue;
        }
        cursor += 1;
        while json_bytes
            .get(cursor)
            .is_some_and(|byte| byte.is_ascii_whitespace())
        {
            cursor += 1;
        }
        let start = cursor;
        while json_bytes
            .get(cursor)
            .is_some_and(|byte| byte.is_ascii_digit())
        {
            cursor += 1;
        }
        if cursor > start {
            if let Ok(text) = std::str::from_utf8(&json_bytes[start..cursor]) {
                if let Ok(index) = text.parse::<usize>() {
                    out.insert(index);
                }
            }
        }
    }
    out
}

fn parse_bounds(json_bytes: &[u8]) -> Result<GunBounds, String> {
    let mut json = Json::new(json_bytes);
    let position_accessors = position_accessors(json_bytes);
    let use_all_accessors = position_accessors.is_empty();
    let mut accessor_index_hint = 0usize;
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    if !json.take(b'{') {
        return Err("GLB JSON is not an object".to_string());
    }
    loop {
        if json.take(b'}') {
            break;
        }
        let Some(key) = json.string() else {
            return Err("GLB JSON has a bad key".to_string());
        };
        if !json.take(b':') {
            return Err("GLB JSON is missing ':'".to_string());
        }
        if key == "accessors" {
            if !json.take(b'[') {
                return Err("GLB accessors is not an array".to_string());
            }
            loop {
                if json.take(b']') {
                    break;
                }
                let accessor_index = accessor_index_hint;
                accessor_index_hint += 1;
                if json.peek() != Some(b'{') {
                    if !json.skip_value() {
                        return Err("GLB accessor is not an object".to_string());
                    }
                } else {
                    json.at += 1;
                    let mut low: Option<[f32; 3]> = None;
                    let mut high: Option<[f32; 3]> = None;
                    loop {
                        if json.take(b'}') {
                            break;
                        }
                        let Some(field) = json.string() else {
                            return Err("GLB accessor has a bad field".to_string());
                        };
                        if !json.take(b':') {
                            return Err("GLB accessor is missing ':'".to_string());
                        }
                        match field.as_str() {
                            "min" => low = json.array3(),
                            "max" => high = json.array3(),
                            _ => {
                                if !json.skip_value() {
                                    return Err("GLB accessor has a bad value".to_string());
                                }
                            }
                        }
                        if json.take(b',') {
                            continue;
                        }
                        if json.take(b'}') {
                            break;
                        }
                        return Err("GLB accessor fields are malformed".to_string());
                    }
                    if use_all_accessors || position_accessors.contains(&accessor_index) {
                        if let (Some(low), Some(high)) = (low, high) {
                            for axis in 0..3 {
                                min[axis] = min[axis].min(low[axis]);
                                max[axis] = max[axis].max(high[axis]);
                            }
                        }
                    }
                }
                if json.take(b',') {
                    continue;
                }
                if json.take(b']') {
                    break;
                }
                return Err("GLB accessors array is malformed".to_string());
            }
        } else if !json.skip_value() {
            return Err(format!("GLB JSON bad value for `{key}`"));
        }
        if json.take(b',') {
            continue;
        }
        if json.take(b'}') {
            break;
        }
        return Err("GLB JSON top level is malformed".to_string());
    }
    Ok(GunBounds { min, max })
}

fn parse_attachment_nodes(json_bytes: &[u8]) -> Result<BTreeMap<String, AttachmentNode>, String> {
    let mut json = Json::new(json_bytes);
    let mut out = BTreeMap::new();
    if !json.take(b'{') {
        return Err("GLB JSON is not an object".to_string());
    }
    loop {
        if json.take(b'}') {
            break;
        }
        let Some(key) = json.string() else {
            return Err("GLB JSON has a bad key".to_string());
        };
        if !json.take(b':') {
            return Err("GLB JSON is missing ':'".to_string());
        }
        if key == "nodes" {
            if !json.take(b'[') {
                return Err("GLB nodes is not an array".to_string());
            }
            loop {
                if json.take(b']') {
                    break;
                }
                if json.peek() != Some(b'{') {
                    if !json.skip_value() {
                        return Err("GLB node is not an object".to_string());
                    }
                } else {
                    json.at += 1;
                    let mut name: Option<String> = None;
                    let mut node = AttachmentNode::default();
                    loop {
                        if json.take(b'}') {
                            break;
                        }
                        let Some(field) = json.string() else {
                            return Err("GLB node has a bad field".to_string());
                        };
                        if !json.take(b':') {
                            return Err("GLB node is missing ':'".to_string());
                        }
                        match field.as_str() {
                            "name" => name = json.string(),
                            "translation" => {
                                if let Some(v) = json.array::<3>() {
                                    node.translation = v;
                                } else {
                                    return Err("bad translation array in GLB node".to_string());
                                }
                            }
                            "rotation" => {
                                if let Some(v) = json.array::<4>() {
                                    node.rotation = v;
                                } else {
                                    return Err("bad rotation array in GLB node".to_string());
                                }
                            }
                            "scale" => {
                                if let Some(v) = json.array::<3>() {
                                    node.scale = v;
                                } else {
                                    return Err("bad scale array in GLB node".to_string());
                                }
                            }
                            _ => {
                                if !json.skip_value() {
                                    return Err("bad value in GLB node".to_string());
                                }
                            }
                        }
                        if json.take(b',') {
                            continue;
                        }
                        if json.take(b'}') {
                            break;
                        }
                        return Err("GLB node fields are malformed".to_string());
                    }
                    if let Some(name) = name {
                        if let Some(slot) = name.strip_prefix("attach:") {
                            if !slot.is_empty() && node.is_sane() {
                                out.insert(slot.to_string(), node);
                            }
                        }
                    }
                }
                if json.take(b',') {
                    continue;
                }
                if json.take(b']') {
                    break;
                }
                return Err("GLB nodes array is malformed".to_string());
            }
        } else if !json.skip_value() {
            return Err(format!("GLB JSON bad value for `{key}`"));
        }
        if json.take(b',') {
            continue;
        }
        if json.take(b'}') {
            break;
        }
        return Err("GLB JSON top level is malformed".to_string());
    }
    Ok(out)
}

/// Build the per-part placements for fitted items from the model's own nodes.
/// Missing nodes are returned in the skip list so the caller can log them.
pub fn placements_for_items(
    nodes: &BTreeMap<String, AttachmentNode>,
    items: &BTreeMap<String, String>,
) -> (Vec<crate::shape::PartPlacement>, Vec<String>) {
    let mut bounds_min = [f32::INFINITY; 3];
    let mut bounds_max = [f32::NEG_INFINITY; 3];
    for node in nodes.values() {
        for axis in 0..3 {
            bounds_min[axis] = bounds_min[axis].min(node.translation[axis]);
            bounds_max[axis] = bounds_max[axis].max(node.translation[axis]);
        }
    }
    for axis in 0..3 {
        if !bounds_min[axis].is_finite() || bounds_max[axis] <= bounds_min[axis] {
            bounds_min[axis] = -0.5;
            bounds_max[axis] = 0.5;
        }
    }
    let bounds = GunBounds {
        min: bounds_min,
        max: bounds_max,
    };
    crate::shape::place_parts(&bounds, nodes, items)
}

/// Folder with one high-detail GLB per modelled attachment part, named by
/// the part id from `config.toml` (for example `muzzle.suppressor.glb`).
pub fn part_model_dir(root: &Path) -> PathBuf {
    root.join("assets").join("models")
}

/// The shipped path of one part model. The filename is the part id plus
/// `.glb`, the same layout `assets/models/index.json` lists.
pub fn part_model_path(root: &Path, item: &str) -> PathBuf {
    part_model_dir(root).join(format!("{item}.glb"))
}

/// True when the install has part GLBs in `assets/models` (not only the
/// optional `guns` folder). Tests without an asset folder keep the old game
/// model fallback path; an active install uses the part GLB or code shape.
pub fn part_models_present(root: &Path) -> bool {
    let Ok(entries) = fs::read_dir(part_model_dir(root)) else {
        return false;
    };
    entries.filter_map(|entry| entry.ok()).any(|entry| {
        entry.file_type().map(|kind| kind.is_file()).unwrap_or(false)
            && entry
                .path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("glb"))
    })
}

/// Load one part GLB at runtime and return its geometry bounds. Missing,
/// corrupt or empty files return a plain reason for the code-shape fallback.
pub fn load_part_model_bounds(root: &Path, item: &str) -> Result<GunBounds, String> {
    let path = part_model_path(root, item);
    if !path.is_file() {
        return Err(format!("model file missing: {}", path.display()));
    }
    let data = fs::read(&path).map_err(|error| format!("read failed: {error}"))?;
    let info = validate_glb_bytes(&data)?;
    let json_bytes = &data[20..20 + info.json_len as usize];
    let bounds = parse_bounds(json_bytes)?;
    if !bounds.is_sane() {
        return Err("GLB has no valid POSITION bounds".to_string());
    }
    Ok(bounds)
}

/// The optional override path. Default installs do not ship gun GLBs.
pub fn override_model_path(root: &Path, family: &str) -> Option<PathBuf> {
    let path = model_path(root, family)?;
    path.is_file().then_some(path)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn glb_with_json(json: &str) -> Vec<u8> {
        let mut text = json.as_bytes().to_vec();
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        let total = 12 + 8 + text.len();
        let mut out = Vec::new();
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
        out.extend_from_slice(&text);
        out
    }

    #[test]
    fn reads_node_position_scale_and_bounds_from_glb() {
        let json = r#"{"asset":{"version":"2.0"},"nodes":[{"mesh":0,"name":"body:upper"},{"name":"attach:muzzle","translation":[0.442,0.006,0.0],"scale":[1.0,1.0,1.0]},{"name":"attach:optic","translation":[0.01,0.0305,0.0],"scale":[0.5,0.5,0.5]}],"accessors":[{"min":[-0.15,-0.062,-0.023],"max":[0.462,0.045,0.023]}]}"#;
        let nodes = parse_attachment_nodes(&glb_with_json(json)[20..]).unwrap();
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes["muzzle"].translation, [0.442, 0.006, 0.0]);
        assert_eq!(nodes["optic"].scale, [0.5, 0.5, 0.5]);
        assert!(!nodes.contains_key("magazine"));
        let bounds = parse_bounds(&glb_with_json(json)[20..]).unwrap();
        assert!(bounds.is_sane());
        assert_eq!(bounds.length(), 0.612);

        let mut items = BTreeMap::new();
        items.insert("muzzle".to_string(), "muzzle.suppressor".to_string());
        items.insert("magazine".to_string(), "magazine.extended".to_string());
        let (placements, missing) = placements_for_items(&nodes, &items);
        assert_eq!(placements.len(), 2);
        assert!(placements.iter().any(|p| p.slot == "muzzle"));
        assert_eq!(missing.len(), 1);
    }

    #[test]
    fn bounds_use_only_position_accessors() {
        let json = r#"{"asset":{"version":"2.0"},"meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1}}]}],"accessors":[{"min":[-1.0,0.0,0.0],"max":[1.0,1.0,1.0]},{"min":[-100.0,-100.0,-100.0],"max":[100.0,100.0,100.0]}]}"#;
        let bounds = parse_bounds(&glb_with_json(json)[20..]).unwrap();
        assert!(bounds.is_sane());
        assert_eq!(bounds.length(), 2.0);
    }

    #[test]
    fn deeply_nested_json_is_rejected_without_stack_overflow() {
        let nested = "[".repeat(5000) + &"]".repeat(5000);
        let json = format!(r#"{{"asset":{{"version":"2.0"}},"extra":{nested}}}"#);
        let data = glb_with_json(&json);
        let bounds = parse_bounds(&data[20..]);
        assert!(bounds.is_err(), "deep nested JSON was accepted");
        assert!(parse_attachment_nodes(&data[20..]).is_err());
    }

    #[test]
    fn rejects_truncated_or_corrupt_chunk_tables() {
        let json = r#"{"asset":{"version":"2.0"}}"#;
        let mut data = glb_with_json(json);
        let json_len = u32::from_le_bytes([data[12], data[13], data[14], data[15]]) as usize;
        let bin = [1u8, 2, 3, 4];
        data.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        data.extend_from_slice(&0x004E_4942u32.to_le_bytes());
        data.extend_from_slice(&bin);
        let total = data.len() as u32;
        data[8..12].copy_from_slice(&total.to_le_bytes());
        assert_eq!(validate_glb_bytes(&data).unwrap().json_len as usize, json_len);

        // Declared length matches the truncated file, but the BIN chunk is short.
        let mut truncated = data[..data.len() - 2].to_vec();
        let total = truncated.len() as u32;
        truncated[8..12].copy_from_slice(&total.to_le_bytes());
        assert!(validate_glb_bytes(&truncated).is_err());

        let mut trailing = data.clone();
        trailing.extend_from_slice(&[0u8; 3]);
        let total = trailing.len() as u32;
        trailing[8..12].copy_from_slice(&total.to_le_bytes());
        assert!(validate_glb_bytes(&trailing).is_err());
    }
}
