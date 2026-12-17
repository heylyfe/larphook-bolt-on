// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared per-slot fit scale limits. The runtime reads this table in
//! `shape::slot_scale_limits`; the offline parts viewer parses the same file so
//! its clamp controls cannot drift from the mod.

/// `(slot, low, high)` in slot order. `DEFAULT_SCALE_LIMITS` covers unknown slots.
pub const SLOT_SCALE_LIMITS: &[(&str, f32, f32)] = &[
    ("muzzle", 0.25, 2.5),
    ("barrel", 0.25, 3.0),
    ("optic", 0.25, 2.5),
    ("underbarrel", 0.25, 2.5),
    ("laser", 0.25, 2.5),
    ("magazine", 0.25, 2.5),
    ("stock", 0.25, 3.0),
    ("ammo", 0.30, 3.0),
    ("charm", 0.30, 4.0),
    ("paint", 0.25, 3.0),
    ("bipod", 0.25, 2.5),
    ("bayonet", 0.25, 2.5),
    ("flashlight", 0.25, 2.5),
    ("grenade_launcher", 0.25, 2.5),
];

pub const DEFAULT_SCALE_LIMITS: (f32, f32) = (0.25, 2.5);
