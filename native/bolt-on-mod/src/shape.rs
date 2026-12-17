// SPDX-License-Identifier: GPL-3.0-or-later
//! Placement from a gun's own bounding box and `attach:<slot>` nodes, plus the
//! code-shape fallback for a part with no game model.
//!
//! A modeled part is scaled from its game model's own box and the gun box so
//! its mounting face touches the slot bone and it meets the gun with no gap or
//! float; rotation stays in the bone frame. A fallback part uses one of five
//! simple shapes (tube, box, ring, stick, block) sized from the gun box and
//! placed at the node or box edge.

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunBounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl GunBounds {
    pub fn is_sane(&self) -> bool {
        self.min.iter().all(|v| v.is_finite())
            && self.max.iter().all(|v| v.is_finite())
            && (0..3).all(|axis| self.max[axis] > self.min[axis])
    }

    pub fn length(&self) -> f32 {
        self.max[0] - self.min[0]
    }

    pub fn height(&self) -> f32 {
        self.max[1] - self.min[1]
    }

    pub fn width(&self) -> f32 {
        self.max[2] - self.min[2]
    }

    pub fn center(&self) -> [f32; 3] {
        [
            (self.min[0] + self.max[0]) / 2.0,
            (self.min[1] + self.max[1]) / 2.0,
            (self.min[2] + self.max[2]) / 2.0,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Tube,
    Box,
    Ring,
    Stick,
    Block,
}

impl ShapeKind {
    pub fn name(self) -> &'static str {
        match self {
            ShapeKind::Tube => "tube",
            ShapeKind::Box => "box",
            ShapeKind::Ring => "ring",
            ShapeKind::Stick => "stick",
            ShapeKind::Block => "block",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeSpec {
    pub kind: ShapeKind,
    /// Part proportions against the gun box (length, height, width).
    pub length: f32,
    pub height: f32,
    pub width: f32,
}

/// Pick a simple shape for a fitted part. The part id comes from `config.toml`.
pub fn shape_for_item(item: &str, slot: &str) -> ShapeSpec {
    let spec = |kind, length, height, width| ShapeSpec {
        kind,
        length,
        height,
        width,
    };
    match item {
        "muzzle.suppressor" => spec(ShapeKind::Tube, 0.34, 0.16, 0.16),
        "muzzle.oilcan" => spec(ShapeKind::Tube, 0.40, 0.20, 0.20),
        "muzzle.brake" => spec(ShapeKind::Box, 0.18, 0.16, 0.18),
        "muzzle.compensator" => spec(ShapeKind::Box, 0.20, 0.16, 0.18),
        "muzzle.flashhider" => spec(ShapeKind::Ring, 0.16, 0.18, 0.18),
        "barrel.long" => spec(ShapeKind::Tube, 0.28, 0.12, 0.12),
        "barrel.short" => spec(ShapeKind::Tube, 0.18, 0.12, 0.12),
        "barrel.heavy" | "barrel.match" => spec(ShapeKind::Tube, 0.22, 0.16, 0.16),
        "barrel.light" => spec(ShapeKind::Tube, 0.20, 0.10, 0.10),
        "underbarrel.angled" | "underbarrel.vertical" => {
            spec(ShapeKind::Stick, 0.10, 0.34, 0.12)
        }
        "underbarrel.bipod" => spec(ShapeKind::Stick, 0.10, 0.28, 0.18),
        "underbarrel.laser" | "underbarrel.flashlight" => {
            spec(ShapeKind::Box, 0.12, 0.12, 0.12)
        }
        "underbarrel.sling" => spec(ShapeKind::Ring, 0.10, 0.16, 0.06),
        "laser.dbla" => spec(ShapeKind::Box, 0.14, 0.12, 0.12),
        "bipod.harris" => spec(ShapeKind::Stick, 0.10, 0.30, 0.18),
        "bayonet.blade" => spec(ShapeKind::Stick, 0.24, 0.08, 0.06),
        "flashlight.torch" => spec(ShapeKind::Box, 0.14, 0.12, 0.12),
        "grenade_launcher.m203" => spec(ShapeKind::Tube, 0.24, 0.14, 0.12),
        "magazine.extended" => spec(ShapeKind::Block, 0.16, 0.42, 0.16),
        "magazine.drum" => spec(ShapeKind::Block, 0.24, 0.34, 0.22),
        "magazine.quickdraw" => spec(ShapeKind::Block, 0.14, 0.30, 0.14),
        "magazine.taped" => spec(ShapeKind::Block, 0.18, 0.40, 0.18),
        "magazine.belt" => spec(ShapeKind::Block, 0.22, 0.36, 0.20),
        "optic.scope4x" | "optic.scope8x" | "optic.thermal" => {
            spec(ShapeKind::Tube, 0.30, 0.16, 0.16)
        }
        "charm.paracord" | "charm.dogtag" | "charm.medal" | "charm.shell" => {
            spec(ShapeKind::Ring, 0.05, 0.14, 0.06)
        }
        _ => match slot {
            "muzzle" => spec(ShapeKind::Tube, 0.28, 0.15, 0.15),
            "barrel" => spec(ShapeKind::Tube, 0.22, 0.12, 0.12),
            "optic" => spec(ShapeKind::Box, 0.22, 0.16, 0.16),
            "underbarrel" => spec(ShapeKind::Stick, 0.10, 0.30, 0.12),
            "laser" => spec(ShapeKind::Box, 0.14, 0.12, 0.12),
            "bipod" => spec(ShapeKind::Stick, 0.10, 0.30, 0.18),
            "bayonet" => spec(ShapeKind::Stick, 0.24, 0.08, 0.06),
            "flashlight" => spec(ShapeKind::Box, 0.14, 0.12, 0.12),
            "grenade_launcher" => spec(ShapeKind::Tube, 0.24, 0.14, 0.12),
            "magazine" => spec(ShapeKind::Block, 0.15, 0.36, 0.15),
            "stock" => spec(ShapeKind::Stick, 0.28, 0.30, 0.18),
            "ammo" => spec(ShapeKind::Box, 0.12, 0.14, 0.12),
            "charm" => spec(ShapeKind::Ring, 0.05, 0.12, 0.06),
            _ => spec(ShapeKind::Box, 0.20, 0.20, 0.20),
        },
    }
}

/// A placed part shape or game model. `translation` is the geometric centre
/// in gun-local space and `anchor` is the node or box edge. For a game model,
/// `local_origin` is where the model origin goes relative to its slot bone
/// (the mounting face touches the bone), `scale` is the model scale from its
/// own bounds and the gun box, and `rotation` is applied in the bone frame.
/// One recipe model plus its raw game-model bounds, ready to fit as a group.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeModelBounds {
    pub name: String,
    pub key: u64,
    pub offset: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: f32,
    pub tint: [f32; 4],
    pub bounds: GunBounds,
}

/// One recipe model after the whole recipe is fitted to the gun. The local
/// origin, rotation and scale are relative to the slot bone, so runtime,
/// editor preview and self-check all place this exact transform.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedRecipeModel {
    pub name: String,
    pub key: u64,
    pub offset: [f32; 3],
    pub rotation: [f32; 4],
    pub local_origin: [f32; 3],
    pub scale: [f32; 3],
    pub tint: [f32; 4],
    pub bounds: GunBounds,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PartPlacement {
    pub slot: String,
    pub item: String,
    pub kind: ShapeKind,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub size: [f32; 3],
    pub anchor: [f32; 3],
    pub fell_back: bool,
    pub model_name: Option<String>,
    pub model_key: Option<u64>,
    pub scale: [f32; 3],
    pub local_origin: [f32; 3],
    /// Every fitted game model of this part, in recipe order. A single-model
    /// part has one entry here with zero offset, identity rotation and scale 1.
    pub recipe: Vec<PlacedRecipeModel>,
}

impl PartPlacement {
    /// The face that touches the gun.
    pub fn contact(&self) -> [f32; 3] {
        self.anchor
    }

    pub fn min(&self) -> [f32; 3] {
        [
            self.translation[0] - self.size[0] / 2.0,
            self.translation[1] - self.size[1] / 2.0,
            self.translation[2] - self.size[2] / 2.0,
        ]
    }

    pub fn max(&self) -> [f32; 3] {
        [
            self.translation[0] + self.size[0] / 2.0,
            self.translation[1] + self.size[1] / 2.0,
            self.translation[2] + self.size[2] / 2.0,
        ]
    }
}

/// Compute a place for one slot from a box edge when the gun has no node.
pub fn fallback_anchor(bounds: &GunBounds, slot: &str) -> [f32; 3] {
    let centre = bounds.center();
    let length = bounds.length();
    let half_width = bounds.width() / 2.0;
    match slot {
        "muzzle" => [bounds.max[0], centre[1], centre[2]],
        "barrel" => [bounds.max[0] - length * 0.18, centre[1], centre[2]],
        "optic" => [centre[0], bounds.max[1], centre[2]],
        "underbarrel" => [centre[0] + length * 0.12, bounds.min[1], centre[2]],
        "laser" => [centre[0] + length * 0.07, bounds.min[1], centre[2]],
        "bipod" => [centre[0] + length * 0.10, bounds.min[1], centre[2]],
        "bayonet" => [centre[0] + length * 0.28, bounds.min[1], centre[2]],
        "flashlight" => [centre[0] + length * 0.16, bounds.min[1], centre[2]],
        "grenade_launcher" => [centre[0] + length * 0.20, bounds.min[1], centre[2]],
        "magazine" => [centre[0], bounds.min[1], centre[2]],
        "stock" => [bounds.min[0], centre[1], centre[2]],
        "ammo" => [centre[0] - length * 0.08, bounds.min[1], centre[2] + half_width],
        "charm" => [centre[0] - length * 0.22, bounds.min[1], centre[2] + half_width],
        _ => [centre[0], bounds.max[1], centre[2]],
    }
}

/// Place every fitted item from the gun box and the `attach:<slot>` nodes.
/// Returns the placements and the list of `slot=item` entries that used a box
/// edge fallback because their node was missing.
pub fn place_parts(
    bounds: &GunBounds,
    nodes: &BTreeMap<String, crate::glb::AttachmentNode>,
    items: &BTreeMap<String, String>,
) -> (Vec<PartPlacement>, Vec<String>) {
    let mut placements = Vec::new();
    let mut fallbacks = Vec::new();
    let length = bounds.length();
    let height = bounds.height();
    let width = bounds.width();
    for (slot, item) in items {
        if item.ends_with(".none") || item.ends_with(".standard") || item.ends_with(".irons") {
            continue;
        }
        let (anchor, node_scale, fell_back) = match nodes.get(slot) {
            Some(node) if node.is_sane() => (node.translation, node.scale, false),
            _ => (fallback_anchor(bounds, slot), [1.0, 1.0, 1.0], true),
        };
        if fell_back {
            fallbacks.push(format!("{slot}={item}"));
        }
        let spec = shape_for_item(item, slot);
        let scale = [
            node_scale[0].abs().max(0.001),
            node_scale[1].abs().max(0.001),
            node_scale[2].abs().max(0.001),
        ];
        let size = [
            (length * spec.length * scale[0]).max(0.001),
            (height * spec.height * scale[1]).max(0.001),
            (width * spec.width * scale[2]).max(0.001),
        ];
        let mut center = anchor;
        match slot.as_str() {
            "muzzle" | "barrel" => center[0] = anchor[0] + size[0] / 2.0,
            "stock" => center[0] = anchor[0] - size[0] / 2.0,
            "optic" | "paint" => center[1] = anchor[1] + size[1] / 2.0,
            "underbarrel" | "laser" | "magazine" | "ammo" | "charm" | "bipod"
            | "flashlight" | "grenade_launcher" => {
                center[1] = anchor[1] - size[1] / 2.0
            }
            "bayonet" => {
                center[0] = anchor[0] + size[0] / 2.0;
                center[1] = anchor[1] - size[1] / 2.0;
            }
            _ => {}
        }
        // The depth axis uses the node centre unless the slot hangs to a side.
        if matches!(slot.as_str(), "ammo" | "charm") {
            center[2] = anchor[2];
        }
        placements.push(PartPlacement {
            slot: slot.clone(),
            item: item.clone(),
            kind: spec.kind,
            translation: center,
            rotation: [0.0, 0.0, 0.0, 1.0],
            size,
            anchor,
            fell_back,
            model_name: None,
            model_key: None,
            scale: [1.0, 1.0, 1.0],
            local_origin: [center[0] - anchor[0], center[1] - anchor[1], center[2] - anchor[2]],
            recipe: Vec::new(),
        });
    }
    (placements, fallbacks)
}

/// Compose two unit quaternions `[x, y, z, w]`: the result applies `right`
/// first, then `left`.
pub fn multiply_quaternions(left: [f32; 4], right: [f32; 4]) -> [f32; 4] {
    [
        left[3] * right[0] + left[0] * right[3] + left[1] * right[2] - left[2] * right[1],
        left[3] * right[1] - left[0] * right[2] + left[1] * right[3] + left[2] * right[0],
        left[3] * right[2] + left[0] * right[1] - left[1] * right[0] + left[2] * right[3],
        left[3] * right[3] - left[0] * right[0] - left[1] * right[1] - left[2] * right[2],
    ]
}

/// Columns of the rotation matrix for a unit quaternion `[x, y, z, w]`.
/// Column 0 is the image of the part x axis, column 1 of y, column 2 of z.
pub fn rotation_axes(rotation: [f32; 4]) -> [[f32; 3]; 3] {
    let [mut x, mut y, mut z, mut w] = rotation;
    let length = (x * x + y * y + z * z + w * w).sqrt();
    if !length.is_finite() || length < 1e-8 {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    x /= length;
    y /= length;
    z /= length;
    w /= length;
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + z * w),
            2.0 * (x * z - y * w),
        ],
        [
            2.0 * (x * y - z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z + x * w),
        ],
        [
            2.0 * (x * z + y * w),
            2.0 * (y * z - x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ]
}

/// Rotate one vector by a unit quaternion `[x, y, z, w]`.
pub fn rotate_vector(rotation: [f32; 4], vector: [f32; 3]) -> [f32; 3] {
    let axes = rotation_axes(rotation);
    [
        axes[0][0] * vector[0] + axes[1][0] * vector[1] + axes[2][0] * vector[2],
        axes[0][1] * vector[0] + axes[1][1] * vector[1] + axes[2][1] * vector[2],
        axes[0][2] * vector[0] + axes[1][2] * vector[1] + axes[2][2] * vector[2],
    ]
}

fn matrix_determinant(rows: [[f32; 3]; 3]) -> f32 {
    rows[0][0] * (rows[1][1] * rows[2][2] - rows[1][2] * rows[2][1])
        - rows[0][1] * (rows[1][0] * rows[2][2] - rows[1][2] * rows[2][0])
        + rows[0][2] * (rows[1][0] * rows[2][1] - rows[1][1] * rows[2][0])
}

fn quaternion_from_matrix(rows: [[f32; 3]; 3]) -> [f32; 4] {
    let trace = rows[0][0] + rows[1][1] + rows[2][2];
    let (mut x, mut y, mut z, mut w);
    if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        w = 0.25 * s;
        x = (rows[2][1] - rows[1][2]) / s;
        y = (rows[0][2] - rows[2][0]) / s;
        z = (rows[1][0] - rows[0][1]) / s;
    } else if rows[0][0] > rows[1][1] && rows[0][0] > rows[2][2] {
        let s = (1.0 + rows[0][0] - rows[1][1] - rows[2][2]).sqrt() * 2.0;
        w = (rows[2][1] - rows[1][2]) / s;
        x = 0.25 * s;
        y = (rows[0][1] + rows[1][0]) / s;
        z = (rows[0][2] + rows[2][0]) / s;
    } else if rows[1][1] > rows[2][2] {
        let s = (1.0 + rows[1][1] - rows[0][0] - rows[2][2]).sqrt() * 2.0;
        w = (rows[0][2] - rows[2][0]) / s;
        x = (rows[0][1] + rows[1][0]) / s;
        y = 0.25 * s;
        z = (rows[1][2] + rows[2][1]) / s;
    } else {
        let s = (1.0 + rows[2][2] - rows[0][0] - rows[1][1]).sqrt() * 2.0;
        w = (rows[1][0] - rows[0][1]) / s;
        x = (rows[0][2] + rows[2][0]) / s;
        y = (rows[1][2] + rows[2][1]) / s;
        z = 0.25 * s;
    }
    let length = (x * x + y * y + z * z + w * w).sqrt();
    if length.is_finite() && length > 1e-8 {
        x /= length;
        y /= length;
        z /= length;
        w /= length;
    } else {
        return [0.0, 0.0, 0.0, 1.0];
    }
    [x, y, z, w]
}

/// One rotation rule per slot from the model's own box. It maps the longest
/// axis forward (+X), the next up (+Y), and the shortest to width (+Z), while
/// keeping vertical magazine and underbarrel parts on the down axis and
/// hanging charms from their top edge. The result is always a proper rotation.
pub fn slot_rotation(slot: &str, part: &GunBounds) -> [f32; 4] {
    let spans = [
        (part.max[0] - part.min[0]).abs().max(1e-6),
        (part.max[1] - part.min[1]).abs().max(1e-6),
        (part.max[2] - part.min[2]).abs().max(1e-6),
    ];
    let mut order = [0usize, 1, 2];
    order.sort_by(|&a, &b| {
        spans[b]
            .partial_cmp(&spans[a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    let (src_x, src_y, src_z) = match slot {
        "charm" => (order[2], order[0], order[1]),
        "underbarrel" | "bipod" | "magazine" if spans[1] >= spans[0].max(spans[2]) => {
            let (horizontal, depth) = if spans[0] >= spans[2] { (0, 2) } else { (2, 0) };
            (horizontal, 1, depth)
        }
        _ => (order[0], order[1], order[2]),
    };
    let mut rows = [[0.0f32; 3]; 3];
    rows[0][src_x] = 1.0;
    rows[1][src_y] = 1.0;
    rows[2][src_z] = 1.0;
    if matrix_determinant(rows) < 0.0 {
        rows[2][src_z] = -1.0;
    }
    quaternion_from_matrix(rows)
}

/// Bounds of a part after rotating it into the slot frame.
pub fn rotated_bounds(part: &GunBounds, rotation: [f32; 4]) -> GunBounds {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for &x in &[part.min[0], part.max[0]] {
        for &y in &[part.min[1], part.max[1]] {
            for &z in &[part.min[2], part.max[2]] {
                let point = rotate_vector(rotation, [x, y, z]);
                for axis in 0..3 {
                    min[axis] = min[axis].min(point[axis]);
                    max[axis] = max[axis].max(point[axis]);
                }
            }
        }
    }
    GunBounds { min, max }
}

/// Target part size per slot from the gun's own box (length, height, width).
pub fn slot_target_size(slot: &str, gun_size: [f32; 3]) -> [f32; 3] {
    let length = gun_size[0].abs().max(0.001);
    let height = gun_size[1].abs().max(0.001);
    let width = gun_size[2].abs().max(0.001);
    match slot {
        "muzzle" => [0.30 * length, 0.26 * height, 0.85 * width],
        "barrel" => [0.34 * length, 0.20 * height, 0.75 * width],
        "stock" => [0.34 * length, 0.36 * height, 0.85 * width],
        "optic" => [0.28 * length, 0.24 * height, 0.85 * width],
        "underbarrel" => [0.20 * length, 0.28 * height, 0.85 * width],
        "laser" => [0.16 * length, 0.24 * height, 0.75 * width],
        "bipod" => [0.16 * length, 0.28 * height, 0.80 * width],
        "bayonet" => [0.26 * length, 0.14 * height, 0.55 * width],
        "flashlight" => [0.14 * length, 0.22 * height, 0.70 * width],
        "grenade_launcher" => [0.24 * length, 0.30 * height, 0.85 * width],
        "magazine" => [0.18 * length, 0.36 * height, 0.85 * width],
        "ammo" => [0.14 * length, 0.16 * height, 0.60 * width],
        "charm" => [0.08 * length, 0.18 * height, 0.50 * width],
        _ => [0.22 * length, 0.22 * height, 0.22 * width],
    }
}

/// Per-slot uniform fit scale limits. The raw rule scales the model to the
/// slot target size; these clamps stop an unusually small or large model from
/// coming out tiny or huge on any gun while keeping its own proportions.
pub fn slot_scale_limits(slot: &str) -> (f32, f32) {
    crate::fit_limits::SLOT_SCALE_LIMITS
        .iter()
        .find(|(name, _, _)| *name == slot)
        .map(|(_, low, high)| (*low, *high))
        .unwrap_or(crate::fit_limits::DEFAULT_SCALE_LIMITS)
}

/// Fit one part model to the gun box using the slot's geometry rule. The
/// model face toward the gun touches the slot bone at local zero; the cross
/// axes stay centred. The uniform scale is clamped to the slot's limits before
/// the mounting face is placed, so the face stays flush. Returns an error when
/// the bounds cannot give a sensible finite scale, so the caller can log it and
/// keep the code shape.
struct FitTransform {
    rotation: [f32; 4],
    scale: [f32; 3],
    local_origin: [f32; 3],
    size: [f32; 3],
}

fn compute_fit(
    placement: &PartPlacement,
    gun: &GunBounds,
    part: &GunBounds,
) -> Result<FitTransform, String> {
    if !gun.is_sane() || !part.is_sane() {
        return Err("model bounds are not finite or have zero size".to_string());
    }
    let gun_size = [
        gun.length().abs().max(0.001),
        gun.height().abs().max(0.001),
        gun.width().abs().max(0.001),
    ];
    let rotation = slot_rotation(&placement.slot, part);
    let rotated = rotated_bounds(part, rotation);
    let rotated_size = [
        (rotated.max[0] - rotated.min[0]).abs().max(0.001),
        (rotated.max[1] - rotated.min[1]).abs().max(0.001),
        (rotated.max[2] - rotated.min[2]).abs().max(0.001),
    ];
    let target = slot_target_size(&placement.slot, gun_size);
    let raw_uniform = (0..3)
        .map(|axis| target[axis] / rotated_size[axis])
        .fold(f32::INFINITY, f32::min);
    if !raw_uniform.is_finite() || raw_uniform <= 0.0 {
        return Err(format!(
            "part bounds {:.3} x {:.3} x {:.3} cannot be scaled sensibly to the gun box",
            rotated_size[0], rotated_size[1], rotated_size[2]
        ));
    }
    let (min_scale, max_scale) = slot_scale_limits(&placement.slot);
    let uniform = raw_uniform.clamp(min_scale, max_scale);
    let scale = [uniform, uniform, uniform];
    let center = [
        (rotated.min[0] + rotated.max[0]) / 2.0 * scale[0],
        (rotated.min[1] + rotated.max[1]) / 2.0 * scale[1],
        (rotated.min[2] + rotated.max[2]) / 2.0 * scale[2],
    ];
    let mut origin = [-center[0], -center[1], -center[2]];
    match placement.slot.as_str() {
        "muzzle" | "barrel" => origin[0] = -rotated.min[0] * scale[0],
        "stock" => origin[0] = -rotated.max[0] * scale[0],
        "optic" | "paint" => origin[1] = -rotated.min[1] * scale[1],
        "underbarrel" | "laser" | "magazine" | "ammo" | "charm" | "bipod" | "flashlight"
        | "grenade_launcher" => origin[1] = -rotated.max[1] * scale[1],
        "bayonet" => {
            origin[0] = -rotated.min[0] * scale[0];
            origin[1] = -rotated.max[1] * scale[1];
        }
        _ => {}
    }
    Ok(FitTransform {
        rotation,
        scale,
        local_origin: origin,
        size: [
            rotated_size[0] * scale[0],
            rotated_size[1] * scale[1],
            rotated_size[2] * scale[2],
        ],
    })
}

pub fn fit_part_model_checked(
    placement: &mut PartPlacement,
    gun: &GunBounds,
    part: &GunBounds,
    model_name: String,
    model_key: u64,
) -> Result<(), String> {
    let fit = compute_fit(placement, gun, part)?;
    placement.size = fit.size;
    placement.scale = fit.scale;
    placement.local_origin = fit.local_origin;
    placement.rotation = fit.rotation;
    placement.model_name = Some(model_name.clone());
    placement.model_key = Some(model_key);
    placement.fell_back = false;
    placement.recipe = vec![PlacedRecipeModel {
        name: model_name,
        key: model_key,
        offset: [0.0, 0.0, 0.0],
        rotation: fit.rotation,
        local_origin: fit.local_origin,
        scale: fit.scale,
        tint: crate::model_key::default_tint(),
        bounds: *part,
    }];
    Ok(())
}

/// Fit a whole recipe as one part: each model's own box is first moved by its
/// local offset, rotation and scale in recipe space, the combined bounds are
/// fitted with the same slot rule and clamp as a single model, then every
/// model gets its local transform so the whole recipe face stays flush.
pub fn fit_part_recipe_checked(
    placement: &mut PartPlacement,
    gun: &GunBounds,
    pieces: &[RecipeModelBounds],
) -> Result<(), String> {
    if pieces.is_empty() {
        return Err("recipe has no models".to_string());
    }
    if pieces.len() > crate::model_key::MAX_RECIPE_MODELS {
        return Err(format!(
            "recipe has {} models; the limit is {}",
            pieces.len(),
            crate::model_key::MAX_RECIPE_MODELS
        ));
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for piece in pieces {
        if !piece.bounds.is_sane()
            || !piece.offset.iter().all(|value| value.is_finite())
            || !piece.rotation.iter().all(|value| value.is_finite())
            || !piece.scale.is_finite()
            || piece.scale <= 0.0
        {
            return Err("recipe model has invalid bounds or local transform".to_string());
        }
        let rotated = rotated_bounds(&piece.bounds, piece.rotation);
        for axis in 0..3 {
            let low = rotated.min[axis] * piece.scale + piece.offset[axis];
            let high = rotated.max[axis] * piece.scale + piece.offset[axis];
            min[axis] = min[axis].min(low);
            max[axis] = max[axis].max(high);
        }
    }
    let composite = GunBounds { min, max };
    if !composite.is_sane() {
        return Err("recipe combined bounds are not finite or have zero size".to_string());
    }
    let fit = compute_fit(placement, gun, &composite)?;
    placement.size = fit.size;
    placement.scale = fit.scale;
    placement.local_origin = fit.local_origin;
    placement.rotation = fit.rotation;
    let first = &pieces[0];
    placement.model_name = Some(first.name.clone());
    placement.model_key = Some(first.key);
    placement.fell_back = false;
    let uniform = fit.scale[0];
    let mut recipe = Vec::with_capacity(pieces.len());
    for piece in pieces {
        let rotated_offset = rotate_vector(fit.rotation, piece.offset);
        let local_origin = [
            fit.local_origin[0] + uniform * rotated_offset[0],
            fit.local_origin[1] + uniform * rotated_offset[1],
            fit.local_origin[2] + uniform * rotated_offset[2],
        ];
        let mut rotation = multiply_quaternions(fit.rotation, piece.rotation);
        let length = (rotation[0] * rotation[0]
            + rotation[1] * rotation[1]
            + rotation[2] * rotation[2]
            + rotation[3] * rotation[3])
            .sqrt();
        if length > 1e-8 && length.is_finite() {
            rotation = [
                rotation[0] / length,
                rotation[1] / length,
                rotation[2] / length,
                rotation[3] / length,
            ];
        } else {
            rotation = fit.rotation;
        }
        recipe.push(PlacedRecipeModel {
            name: piece.name.clone(),
            key: piece.key,
            offset: piece.offset,
            rotation,
            local_origin,
            scale: [uniform * piece.scale; 3],
            tint: piece.tint,
            bounds: piece.bounds,
        });
    }
    placement.recipe = recipe;
    Ok(())
}

/// Fit one game model to the gun box. Keeps the old infallible call shape for
/// callers that do not need an explicit error; invalid bounds leave the code
/// shape in place.
pub fn fit_part_model(
    placement: &mut PartPlacement,
    gun: &GunBounds,
    part: &GunBounds,
    model_name: String,
    model_key: u64,
) {
    let _ = fit_part_model_checked(placement, gun, part, model_name, model_key);
}

/// Preview or self-check bounds of one fitted recipe model in gun-local
/// space relative to the slot anchor.
pub fn placed_model_bounds(placement: &PartPlacement, piece: &PlacedRecipeModel) -> GunBounds {
    let rotated = rotated_bounds(&piece.bounds, piece.rotation);
    let origin = [
        placement.anchor[0] + piece.local_origin[0],
        placement.anchor[1] + piece.local_origin[1],
        placement.anchor[2] + piece.local_origin[2],
    ];
    GunBounds {
        min: [
            origin[0] + rotated.min[0] * piece.scale[0],
            origin[1] + rotated.min[1] * piece.scale[1],
            origin[2] + rotated.min[2] * piece.scale[2],
        ],
        max: [
            origin[0] + rotated.max[0] * piece.scale[0],
            origin[1] + rotated.max[1] * piece.scale[1],
            origin[2] + rotated.max[2] * piece.scale[2],
        ],
    }
}

/// The mounting-face point of a game model relative to its slot bone.
/// It must be zero on the placement axis so the model touches the gun, and
/// zero on the cross axes so the part stays centred.
pub fn model_contact_local(placement: &PartPlacement, part: &GunBounds) -> [f32; 3] {
    let rotated = rotated_bounds(part, placement.rotation);
    let center = [
        (rotated.min[0] + rotated.max[0]) / 2.0,
        (rotated.min[1] + rotated.max[1]) / 2.0,
        (rotated.min[2] + rotated.max[2]) / 2.0,
    ];
    let mut point = [
        placement.local_origin[0] + center[0] * placement.scale[0],
        placement.local_origin[1] + center[1] * placement.scale[1],
        placement.local_origin[2] + center[2] * placement.scale[2],
    ];
    match placement.slot.as_str() {
        "muzzle" | "barrel" => {
            point[0] = placement.local_origin[0] + rotated.min[0] * placement.scale[0]
        }
        "stock" => point[0] = placement.local_origin[0] + rotated.max[0] * placement.scale[0],
        "optic" | "paint" => {
            point[1] = placement.local_origin[1] + rotated.min[1] * placement.scale[1]
        }
        "underbarrel" | "laser" | "magazine" | "ammo" | "charm" | "bipod" | "flashlight"
        | "grenade_launcher" => {
            point[1] = placement.local_origin[1] + rotated.max[1] * placement.scale[1]
        }
        "bayonet" => {
            point[0] = placement.local_origin[0] + rotated.min[0] * placement.scale[0];
            point[1] = placement.local_origin[1] + rotated.max[1] * placement.scale[1];
        }
        _ => {}
    }
    point
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShapeMesh {
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

/// Build a small mesh for a placed shape, centred on (0, 0, 0). The host may
/// lift it by `translation`; the vertices stay in local shape space.
pub fn build_mesh(kind: ShapeKind, size: [f32; 3]) -> ShapeMesh {
    let [lx, ly, lz] = [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0];
    let mut mesh = ShapeMesh::default();
    match kind {
        ShapeKind::Box | ShapeKind::Stick | ShapeKind::Block => {
            for &(x, y, z) in &[
                (-lx, -ly, -lz),
                (lx, -ly, -lz),
                (lx, ly, -lz),
                (-lx, ly, -lz),
                (-lx, -ly, lz),
                (lx, -ly, lz),
                (lx, ly, lz),
                (-lx, ly, lz),
            ] {
                mesh.vertices.push([x, y, z]);
            }
            mesh.indices = vec![
                0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7,
                2, 7, 6, 3, 0, 4, 3, 4, 7,
            ];
        }
        ShapeKind::Tube | ShapeKind::Ring => {
            let segments = 8usize;
            let inner = if kind == ShapeKind::Ring { 0.55 } else { 0.0 };
            let radius_y = ly;
            let radius_z = lz;
            for ring in 0..=segments {
                let angle = 2.0 * std::f32::consts::PI * ring as f32 / segments as f32;
                let (sin, cos) = angle.sin_cos();
                let outer_y = radius_y * cos;
                let outer_z = radius_z * sin;
                mesh.vertices.push([-lx, outer_y, outer_z]);
                mesh.vertices.push([lx, outer_y, outer_z]);
                if kind == ShapeKind::Ring {
                    mesh.vertices.push([-lx, outer_y * inner, outer_z * inner]);
                    mesh.vertices.push([lx, outer_y * inner, outer_z * inner]);
                }
            }
            for ring in 0..segments {
                let a = ring * if kind == ShapeKind::Ring { 4 } else { 2 };
                let b = (ring + 1) * if kind == ShapeKind::Ring { 4 } else { 2 };
                let (a, b) = (a as u32, b as u32);
                if kind == ShapeKind::Tube {
                    mesh.indices.extend_from_slice(&[a, b, b + 1, a, b + 1, a + 1]);
                } else {
                    mesh.indices.extend_from_slice(&[
                        a, b, b + 2, a, b + 2, a + 2, a + 1, a + 3, b + 3, a + 1, b + 3, b + 1,
                    ]);
                }
            }
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glb::AttachmentNode;

    fn node(x: f32, y: f32, z: f32) -> AttachmentNode {
        AttachmentNode {
            translation: [x, y, z],
            ..AttachmentNode::default()
        }
    }

    #[test]
    fn shapes_fit_gun_boxes_of_two_sizes_with_no_gap() {
        for (name, bounds) in [
            (
                "small",
                GunBounds {
                    min: [-0.25, -0.08, -0.03],
                    max: [0.35, 0.08, 0.03],
                },
            ),
            (
                "large",
                GunBounds {
                    min: [-0.60, -0.15, -0.05],
                    max: [0.80, 0.15, 0.05],
                },
            ),
        ] {
            let mut nodes = BTreeMap::new();
            nodes.insert("muzzle".to_string(), node(bounds.max[0] - 0.01, 0.0, 0.0));
            nodes.insert("underbarrel".to_string(), node(0.0, bounds.min[1], 0.0));
            nodes.insert("magazine".to_string(), node(0.0, bounds.min[1], 0.0));
            let mut items = BTreeMap::new();
            items.insert("muzzle".to_string(), "muzzle.suppressor".to_string());
            items.insert("underbarrel".to_string(), "underbarrel.vertical".to_string());
            items.insert("magazine".to_string(), "magazine.extended".to_string());
            let (placed, fallbacks) = place_parts(&bounds, &nodes, &items);
            assert!(fallbacks.is_empty(), "{name}: {fallbacks:?}");
            assert_eq!(placed.len(), 3);
            let muzzle = placed.iter().find(|p| p.slot == "muzzle").unwrap();
            assert_eq!(muzzle.kind, ShapeKind::Tube);
            assert!((muzzle.min()[0] - muzzle.anchor[0]).abs() < 1e-5, "{name}: muzzle gap");
            assert!(muzzle.size[0] > 0.05);
            let grip = placed.iter().find(|p| p.slot == "underbarrel").unwrap();
            assert_eq!(grip.kind, ShapeKind::Stick);
            assert!((grip.max()[1] - grip.anchor[1]).abs() < 1e-5, "{name}: grip gap");
            let mag = placed.iter().find(|p| p.slot == "magazine").unwrap();
            assert_eq!(mag.kind, ShapeKind::Block);
            assert!((mag.max()[1] - mag.anchor[1]).abs() < 1e-5, "{name}: mag gap");
            let mesh = build_mesh(muzzle.kind, muzzle.size);
            assert!(!mesh.vertices.is_empty());
            assert!(!mesh.indices.is_empty());
        }
    }

    #[test]
    fn game_model_fits_two_gun_boxes_with_zero_gap_and_bone_rotation() {
        for bounds in [
            GunBounds {
                min: [-0.25, -0.08, -0.03],
                max: [0.35, 0.08, 0.03],
            },
            GunBounds {
                min: [-0.60, -0.15, -0.05],
                max: [0.80, 0.15, 0.05],
            },
        ] {
            let mut items = BTreeMap::new();
            items.insert("muzzle".to_string(), "muzzle.suppressor".to_string());
            let (mut placed, _) = place_parts(&bounds, &BTreeMap::new(), &items);
            let part = GunBounds {
                min: [-0.12, -0.03, -0.03],
                max: [0.13, 0.03, 0.03],
            };
            fit_part_model(
                &mut placed[0],
                &bounds,
                &part,
                "w_at_pi_suppressor_01".to_string(),
                model_key_sample(),
            );
            let contact = model_contact_local(&placed[0], &part);
            assert!(contact[0].abs() < 1e-5, "muzzle gap {contact:?}");
            assert!(contact[1].abs() < 1e-5, "muzzle height gap {contact:?}");
            assert!(contact[2].abs() < 1e-5, "muzzle depth gap {contact:?}");
            assert_eq!(placed[0].model_name.as_deref(), Some("w_at_pi_suppressor_01"));
            assert!(placed[0].scale[0] > 0.0);
            // Rotation stays local to the bone; no world rotation is stored.
            assert_eq!(placed[0].rotation, [0.0, 0.0, 0.0, 1.0]);
            let small = bounds.length();
            let world_size = (part.length()) * placed[0].scale[0];
            assert!(world_size > 0.0 && world_size <= small);
            // Moving the gun box changes the scale, not the contact face.
        }
        let small = GunBounds {
            min: [-0.25, -0.08, -0.03],
            max: [0.35, 0.08, 0.03],
        };
        let large = GunBounds {
            min: [-0.60, -0.15, -0.05],
            max: [0.80, 0.15, 0.05],
        };
        let part = GunBounds {
            min: [-0.12, -0.03, -0.03],
            max: [0.13, 0.03, 0.03],
        };
        let fit = |gun: &GunBounds| {
            let mut items = BTreeMap::new();
            items.insert("muzzle".to_string(), "muzzle.suppressor".to_string());
            let (mut placed, _) = place_parts(gun, &BTreeMap::new(), &items);
            fit_part_model(
                &mut placed[0],
                gun,
                &part,
                "w_at_pi_suppressor_01".to_string(),
                model_key_sample(),
            );
            placed[0].scale
        };
        let small_scale = fit(&small);
        let large_scale = fit(&large);
        assert!(large_scale[0] > small_scale[0]);
    }

    fn model_key_sample() -> u64 {
        crate::model_key::model_key64("w_at_pi_suppressor_01")
    }

    #[test]
    fn scale_clamp_holds_at_both_ends_and_keeps_mount_face_flush() {
        let gun = GunBounds {
            min: [-0.50, -0.10, -0.04],
            max: [0.50, 0.10, 0.04],
        };
        let huge = GunBounds {
            min: [-100.0, -20.0, -20.0],
            max: [100.0, 20.0, 20.0],
        };
        let tiny = GunBounds {
            min: [-0.0001, -0.00002, -0.00002],
            max: [0.0001, 0.00002, 0.00002],
        };
        for (slot, item) in [
            ("muzzle", "muzzle.suppressor"),
            ("barrel", "barrel.long"),
            ("optic", "optic.scope4x"),
            ("underbarrel", "underbarrel.vertical"),
            ("magazine", "magazine.extended"),
            ("stock", "stock.heavy"),
            ("ammo", "ammo.ap"),
            ("charm", "charm.paracord"),
            ("paint", "paint.olive"),
        ] {
            let mut items = BTreeMap::new();
            items.insert(slot.to_string(), item.to_string());
            let (mut placed, _) = place_parts(&gun, &BTreeMap::new(), &items);
            let placement = &mut placed[0];
            let (min_scale, max_scale) = slot_scale_limits(slot);
            assert!(min_scale > 0.0 && max_scale > min_scale, "{slot}");

            fit_part_model_checked(
                placement,
                &gun,
                &huge,
                "huge".to_string(),
                1,
            )
            .unwrap();
            assert!(
                (placement.scale[0] - min_scale).abs() < 1e-6,
                "{slot}: huge model scale {} did not clamp to {min_scale}",
                placement.scale[0]
            );
            let contact = model_contact_local(placement, &huge);
            assert!(
                contact.iter().all(|value| value.abs() < 1e-4),
                "{slot}: huge model gap {contact:?}"
            );

            fit_part_model_checked(
                placement,
                &gun,
                &tiny,
                "tiny".to_string(),
                2,
            )
            .unwrap();
            assert!(
                (placement.scale[0] - max_scale).abs() < 1e-6,
                "{slot}: tiny model scale {} did not clamp to {max_scale}",
                placement.scale[0]
            );
            let contact = model_contact_local(placement, &tiny);
            assert!(
                contact.iter().all(|value| value.abs() < 1e-4),
                "{slot}: tiny model gap {contact:?}"
            );
        }
    }

    #[test]
    fn missing_node_uses_box_edge_fallback() {
        let bounds = GunBounds {
            min: [-0.5, -0.1, -0.04],
            max: [0.6, 0.1, 0.04],
        };
        let mut items = BTreeMap::new();
        items.insert("muzzle".to_string(), "muzzle.brake".to_string());
        items.insert("underbarrel".to_string(), "underbarrel.vertical".to_string());
        let (placed, fallbacks) = place_parts(&bounds, &BTreeMap::new(), &items);
        assert_eq!(fallbacks.len(), 2);
        let brake = placed.iter().find(|p| p.slot == "muzzle").unwrap();
        assert_eq!(brake.kind, ShapeKind::Box);
        assert!(brake.fell_back);
        assert_eq!(brake.anchor, [bounds.max[0], 0.0, 0.0]);
        let hider = shape_for_item("muzzle.flashhider", "muzzle");
        assert_eq!(hider.kind, ShapeKind::Ring);
    }

    #[test]
    fn one_row_recipe_fits_exactly_like_the_old_single_model() {
        let gun = GunBounds {
            min: [-0.15, -0.062, -0.023],
            max: [0.462, 0.045, 0.023],
        };
        let part = GunBounds {
            min: [-0.12, -0.03, -0.03],
            max: [0.13, 0.03, 0.03],
        };
        let mut items = BTreeMap::new();
        items.insert("barrel".to_string(), "barrel.long".to_string());
        let (mut single, _) = place_parts(&gun, &BTreeMap::new(), &items);
        fit_part_model_checked(
            &mut single[0],
            &gun,
            &part,
            "w_at_sr_suppressor_02".to_string(),
            42,
        )
        .unwrap();
        let (mut recipe, _) = place_parts(&gun, &BTreeMap::new(), &items);
        fit_part_recipe_checked(
            &mut recipe[0],
            &gun,
            &[RecipeModelBounds {
                name: "w_at_sr_suppressor_02".to_string(),
                key: 42,
                offset: [0.0, 0.0, 0.0],
                rotation: crate::model_key::identity_rotation(),
                scale: 1.0,
                tint: crate::model_key::default_tint(),
                bounds: part,
            }],
        )
        .unwrap();
        assert_eq!(single[0].size, recipe[0].size);
        assert_eq!(single[0].scale, recipe[0].scale);
        assert_eq!(single[0].local_origin, recipe[0].local_origin);
        assert_eq!(single[0].rotation, recipe[0].rotation);
        assert_eq!(single[0].model_key, recipe[0].model_key);
        assert_eq!(single[0].model_name, recipe[0].model_name);
        assert_eq!(recipe[0].recipe.len(), 1);
        assert_eq!(recipe[0].recipe[0].local_origin, recipe[0].local_origin);
        assert_eq!(recipe[0].recipe[0].rotation, recipe[0].rotation);
        assert_eq!(recipe[0].recipe[0].scale, recipe[0].scale);
        assert_eq!(recipe[0].recipe[0].tint, crate::model_key::default_tint());
    }

    #[test]
    fn recipe_offsets_rotations_scale_and_tint_are_applied_to_each_model() {
        let gun = GunBounds {
            min: [-0.15, -0.062, -0.023],
            max: [0.462, 0.045, 0.023],
        };
        let mut items = BTreeMap::new();
        items.insert("barrel".to_string(), "barrel.long".to_string());
        let (mut placed, _) = place_parts(&gun, &BTreeMap::new(), &items);
        let placement = &mut placed[0];
        let tube = GunBounds {
            min: [-0.15, -0.02, -0.02],
            max: [0.15, 0.02, 0.02],
        };
        let collar = GunBounds {
            min: [-0.02, -0.03, -0.03],
            max: [0.02, 0.03, 0.03],
        };
        let rotation = [
            0.0,
            0.0,
            std::f32::consts::FRAC_1_SQRT_2,
            std::f32::consts::FRAC_1_SQRT_2,
        ];
        let pieces = [
            RecipeModelBounds {
                name: "tube".to_string(),
                key: 1,
                offset: [0.10, 0.0, 0.0],
                rotation: crate::model_key::identity_rotation(),
                scale: 1.0,
                tint: [0.3, 0.3, 0.3, 1.0],
                bounds: tube,
            },
            RecipeModelBounds {
                name: "collar".to_string(),
                key: 2,
                offset: [0.22, 0.05, 0.0],
                rotation,
                scale: 0.5,
                tint: [0.7, 0.1, 0.1, 1.0],
                bounds: collar,
            },
        ];
        fit_part_recipe_checked(placement, &gun, &pieces).unwrap();
        assert_eq!(placement.recipe.len(), 2);
        let uniform = placement.scale[0];
        assert!(uniform > 0.0);
        assert_eq!(placement.recipe[0].offset, [0.10, 0.0, 0.0]);
        assert_eq!(placement.recipe[0].scale, [uniform; 3]);
        assert_eq!(placement.recipe[0].tint, [0.3, 0.3, 0.3, 1.0]);
        let expected_origin_0 = [
            placement.local_origin[0] + uniform * 0.10,
            placement.local_origin[1],
            placement.local_origin[2],
        ];
        for (axis, value) in placement.recipe[0].local_origin.iter().enumerate() {
            assert!(
                (*value - expected_origin_0[axis]).abs() < 1e-5,
                "tube offset {axis}"
            );
        }
        let expected_offset_1 = rotate_vector(placement.rotation, [0.22, 0.05, 0.0]);
        for (axis, value) in placement.recipe[1].local_origin.iter().enumerate() {
            let expected = placement.local_origin[axis] + uniform * expected_offset_1[axis];
            assert!(
                (*value - expected).abs() < 1e-5,
                "collar offset {axis}: {value} vs {expected}"
            );
        }
        let combined = multiply_quaternions(placement.rotation, rotation);
        for (axis, value) in placement.recipe[1].rotation.iter().enumerate() {
            assert!(
                (*value - combined[axis]).abs() < 1e-4,
                "collar rotation {axis}"
            );
        }
        assert_eq!(placement.recipe[1].scale, [uniform * 0.5; 3]);
        assert_eq!(placement.recipe[1].tint, [0.7, 0.1, 0.1, 1.0]);
        // The combined recipe mounts flush at the anchor.
        let mut min_x = f32::INFINITY;
        for piece in &placement.recipe {
            let bounds = placed_model_bounds(placement, piece);
            min_x = min_x.min(bounds.min[0]);
        }
        assert!(
            (min_x - placement.anchor[0]).abs() < 1e-4,
            "recipe mount face gap: {min_x} vs {}",
            placement.anchor[0]
        );
    }

    #[test]
    fn recipe_fit_and_parse_enforce_the_fixed_model_cap() {
        let gun = GunBounds {
            min: [-0.15, -0.062, -0.023],
            max: [0.462, 0.045, 0.023],
        };
        let mut items = BTreeMap::new();
        items.insert("barrel".to_string(), "barrel.long".to_string());
        let (mut placed, _) = place_parts(&gun, &BTreeMap::new(), &items);
        let bounds = GunBounds {
            min: [-0.02, -0.02, -0.02],
            max: [0.02, 0.02, 0.02],
        };
        let pieces: Vec<RecipeModelBounds> = (0..crate::model_key::MAX_RECIPE_MODELS + 1)
            .map(|index| RecipeModelBounds {
                name: format!("m{index}"),
                key: index as u64,
                offset: [0.0, 0.0, 0.0],
                rotation: crate::model_key::identity_rotation(),
                scale: 1.0,
                tint: crate::model_key::default_tint(),
                bounds,
            })
            .collect();
        let error = fit_part_recipe_checked(&mut placed[0], &gun, &pieces).unwrap_err();
        assert!(error.contains("limit is 6"), "{error}");
    }
}
