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
            "underbarrel" | "magazine" | "ammo" | "charm" => {
                center[1] = anchor[1] - size[1] / 2.0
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
        });
    }
    (placements, fallbacks)
}

/// Fit one game model to the gun box. The model face toward the gun touches
/// the slot bone at local zero; the cross axes stay centred. The uniform scale
/// uses the part model's own bounds and the gun box (no code-shape size is
/// used on the game-model path). Rotation is left as identity in the bone
/// frame: the runtime applies the slot bone basis, not the world basis.
pub fn fit_part_model(
    placement: &mut PartPlacement,
    gun: &GunBounds,
    part: &GunBounds,
    model_name: String,
    model_key: u64,
) {
    let gun_size = [
        gun.length().abs().max(0.001),
        gun.height().abs().max(0.001),
        gun.width().abs().max(0.001),
    ];
    let part_size = [
        part.length().abs().max(0.001),
        part.height().abs().max(0.001),
        part.width().abs().max(0.001),
    ];
    let gun_volume = gun_size[0] * gun_size[1] * gun_size[2];
    let part_volume = part_size[0] * part_size[1] * part_size[2];
    let fit = (gun_volume / part_volume).cbrt() * 0.45;
    let max_fit = (0..3)
        .map(|axis| gun_size[axis] / part_size[axis])
        .fold(f32::INFINITY, f32::min)
        * 0.90;
    let uniform = fit.min(max_fit).clamp(0.001, 1000.0);
    let scale = [uniform, uniform, uniform];
    let part_center = part.center();
    let mut origin = [
        -part_center[0] * scale[0],
        -part_center[1] * scale[1],
        -part_center[2] * scale[2],
    ];
    match placement.slot.as_str() {
        "muzzle" | "barrel" => origin[0] = -part.min[0] * scale[0],
        "stock" => origin[0] = -part.max[0] * scale[0],
        "optic" | "paint" => origin[1] = -part.min[1] * scale[1],
        "underbarrel" | "magazine" | "ammo" | "charm" => {
            origin[1] = -part.max[1] * scale[1]
        }
        _ => {}
    }
    placement.size = [
        part_size[0] * scale[0],
        part_size[1] * scale[1],
        part_size[2] * scale[2],
    ];
    placement.scale = scale;
    placement.local_origin = origin;
    placement.rotation = [0.0, 0.0, 0.0, 1.0];
    placement.model_name = Some(model_name);
    placement.model_key = Some(model_key);
    placement.fell_back = false;
}

/// The mounting-face point of a game model relative to its slot bone.
/// It must be zero on the placement axis so the model touches the gun.
pub fn model_contact_local(placement: &PartPlacement, part: &GunBounds) -> [f32; 3] {
    let center = part.center();
    let mut point = [
        placement.local_origin[0] + center[0] * placement.scale[0],
        placement.local_origin[1] + center[1] * placement.scale[1],
        placement.local_origin[2] + center[2] * placement.scale[2],
    ];
    match placement.slot.as_str() {
        "muzzle" | "barrel" => {
            point[0] = placement.local_origin[0] + part.min[0] * placement.scale[0]
        }
        "stock" => point[0] = placement.local_origin[0] + part.max[0] * placement.scale[0],
        "optic" | "paint" => {
            point[1] = placement.local_origin[1] + part.min[1] * placement.scale[1]
        }
        "underbarrel" | "magazine" | "ammo" | "charm" => {
            point[1] = placement.local_origin[1] + part.max[1] * placement.scale[1]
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
}
