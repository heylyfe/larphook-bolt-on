// SPDX-License-Identifier: GPL-3.0-or-later
//! Attachment object pose and matrix helpers.
//!
//! BBC-mods verifies the `CEntity` basis columns at `+0x40` (right), `+0x50`
//! (forward), `+0x60` (up) and the RAGE 9 sector-packed world position at
//! `+0x70`. `SetEntityMatrixFast` takes the same four columns as a 32-byte
//! aligned `Mat34VPacked`.
//!
//! The matrix sanity check reads all four columns. The three basis `w` lanes
//! must read `0, 0, 0`. In RAGE 9 the fourth lane is the packed sector word,
//! not `1`, so the position is unpacked and checked as a finite world point
//! instead of comparing its bit pattern to `1.0`.

use crate::host::GunPose;
use crate::shape::PartPlacement;

/// RAGE 9 sector size for packed world positions, from BBC-mods `math.rs`.
pub const SECTOR: f32 = 32.0;

/// The matrix layout taken by `SetEntityMatrixFast` in BBC-mods.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C, align(32))]
pub struct EntityMatrix {
    pub right: [f32; 4],
    pub forward: [f32; 4],
    pub up: [f32; 4],
    pub position: [u32; 4],
}

/// Jenkins one-at-a-time 32-bit hash, the same function BBC-mods uses for
/// bone tags such as `attach:muzzle`.
pub fn joaat32(text: &str) -> u32 {
    let mut hash = 0u32;
    for byte in text.bytes() {
        hash = hash.wrapping_add(byte.to_ascii_lowercase() as u32);
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 6;
    }
    hash = hash.wrapping_add(hash << 3);
    hash ^= hash >> 11;
    hash.wrapping_add(hash << 15)
}

/// Pack a world position the way RAGE 9 stores it in an entity matrix.
pub fn pack_world_pos(position: [f32; 3]) -> [u32; 4] {
    let sx = (position[0] / SECTOR).floor() as i32;
    let sy = (position[1] / SECTOR).floor() as i32;
    let lx = position[0] - (sx as f32) * SECTOR;
    let ly = position[1] - (sy as f32) * SECTOR;
    let packed_sec = ((sx as i16 as u16) as u32) | (((sy as i16 as u16) as u32) << 16);
    [
        lx.to_bits(),
        ly.to_bits(),
        position[2].to_bits(),
        packed_sec,
    ]
}

/// Unpack a RAGE 9 sector-packed world position.
pub fn unpack_world_pos(position: [u32; 4]) -> [f32; 3] {
    let lx = f32::from_bits(position[0]);
    let ly = f32::from_bits(position[1]);
    let z = f32::from_bits(position[2]);
    let sx = (position[3] & 0xFFFF) as i16 as f32;
    let sy = (position[3] >> 16) as i16 as f32;
    [lx + sx * SECTOR, ly + sy * SECTOR, z]
}

/// Put a fitted part on its slot bone. The offset and the part's normalising
/// rotation are both applied in the bone basis, so the part follows the bone
/// rotation (not world identity) and the scale stays on its own axes.
pub fn place_on_bone(bone: &GunPose, placement: &PartPlacement) -> GunPose {
    place_local_on_bone(
        bone,
        placement.local_origin,
        placement.rotation,
        placement.scale,
    )
}

/// Put one recipe model on its slot bone from its final local transform.
pub fn place_local_on_bone(
    bone: &GunPose,
    local: [f32; 3],
    rotation: [f32; 4],
    scale: [f32; 3],
) -> GunPose {
    let position = [
        bone.position[0]
            + bone.right[0] * local[0]
            + bone.forward[0] * local[1]
            + bone.up[0] * local[2],
        bone.position[1]
            + bone.right[1] * local[0]
            + bone.forward[1] * local[1]
            + bone.up[1] * local[2],
        bone.position[2]
            + bone.right[2] * local[0]
            + bone.forward[2] * local[1]
            + bone.up[2] * local[2],
    ];
    let axes = crate::shape::rotation_axes(rotation);
    let transform = |vector: [f32; 3]| {
        [
            bone.right[0] * vector[0] + bone.forward[0] * vector[1] + bone.up[0] * vector[2],
            bone.right[1] * vector[0] + bone.forward[1] * vector[1] + bone.up[1] * vector[2],
            bone.right[2] * vector[0] + bone.forward[2] * vector[1] + bone.up[2] * vector[2],
        ]
    };
    GunPose {
        right: transform(axes[0]),
        forward: transform(axes[1]),
        up: transform(axes[2]),
        position,
        scale,
    }
}

/// One small plain function: convert a bone position, rotation basis and
/// part scale into the packed matrix `SetEntityMatrixFast` takes.
pub fn matrix_from_bone(pose: &GunPose) -> EntityMatrix {
    EntityMatrix {
        right: [
            pose.right[0] * pose.scale[0],
            pose.right[1] * pose.scale[0],
            pose.right[2] * pose.scale[0],
            0.0,
        ],
        forward: [
            pose.forward[0] * pose.scale[1],
            pose.forward[1] * pose.scale[1],
            pose.forward[2] * pose.scale[1],
            0.0,
        ],
        up: [
            pose.up[0] * pose.scale[2],
            pose.up[1] * pose.scale[2],
            pose.up[2] * pose.scale[2],
            0.0,
        ],
        position: pack_world_pos(pose.position),
    }
}

/// Check a pose is finite, has unit-length basis columns and is orthogonal
/// enough to be a real entity rotation. Scale must be finite and positive.
pub fn pose_is_sane(pose: &GunPose) -> bool {
    if !pose
        .right
        .iter()
        .chain(pose.forward.iter())
        .chain(pose.up.iter())
        .chain(pose.position.iter())
        .chain(pose.scale.iter())
        .all(|v| v.is_finite())
        || pose.scale.iter().any(|v| *v <= 0.0)
    {
        return false;
    }
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |v: [f32; 3]| (dot(v, v) - 1.0).abs() < 0.1;
    unit(pose.right)
        && unit(pose.forward)
        && unit(pose.up)
        && dot(pose.right, pose.forward).abs() < 0.1
        && dot(pose.right, pose.up).abs() < 0.1
        && dot(pose.forward, pose.up).abs() < 0.1
}

/// Read four raw entity matrix columns. The first three basis `w` lanes must
/// read `0`; the fourth column is unpacked as a sector-packed position.
pub fn pose_from_columns(columns: [[f32; 4]; 4]) -> Option<GunPose> {
    if columns[0][3] != 0.0 || columns[1][3] != 0.0 || columns[2][3] != 0.0 {
        return None;
    }
    let packed = [
        columns[3][0].to_bits(),
        columns[3][1].to_bits(),
        columns[3][2].to_bits(),
        columns[3][3].to_bits(),
    ];
    let pose = GunPose {
        right: [columns[0][0], columns[0][1], columns[0][2]],
        forward: [columns[1][0], columns[1][1], columns[1][2]],
        up: [columns[2][0], columns[2][1], columns[2][2]],
        position: unpack_world_pos(packed),
        scale: [1.0, 1.0, 1.0],
    };
    pose_is_sane(&pose).then_some(pose)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known_pose() -> GunPose {
        GunPose {
            right: [1.0, 0.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            up: [0.0, -1.0, 0.0],
            position: [12.25, -4.5, 1.75],
            scale: [1.0, 1.0, 1.0],
        }
    }

    #[test]
    fn matrix_from_known_bone_matches_packed_layout() {
        let pose = known_pose();
        let matrix = matrix_from_bone(&pose);
        assert_eq!(matrix.right, [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(matrix.forward, [0.0, 0.0, 1.0, 0.0]);
        assert_eq!(matrix.up, [0.0, -1.0, 0.0, 0.0]);
        assert_eq!(matrix.position, pack_world_pos(pose.position));
        let back = unpack_world_pos(matrix.position);
        for (axis, value) in back.iter().enumerate() {
            assert!((*value - pose.position[axis]).abs() < 1e-4);
        }
        assert!(pose_is_sane(&pose));
    }

    #[test]
    fn four_column_check_rejects_bad_basis_and_reads_packed_position() {
        let pose = known_pose();
        let p = pack_world_pos(pose.position);
        let columns = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0, 0.0],
            [
                f32::from_bits(p[0]),
                f32::from_bits(p[1]),
                f32::from_bits(p[2]),
                f32::from_bits(p[3]),
            ],
        ];
        let parsed = pose_from_columns(columns).unwrap();
        assert_eq!(parsed, pose);

        let mut bad = columns;
        bad[0][3] = 1.0;
        assert!(pose_from_columns(bad).is_none());

        let mut not_unit = pose;
        not_unit.up = [0.0, -2.0, 0.0];
        assert!(!pose_is_sane(&not_unit));
    }
}
