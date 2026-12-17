// SPDX-License-Identifier: GPL-3.0-or-later
//! The weapon state the mod reads, changes and restores.

pub const SLOT_NAME_MAX: usize = 32;
pub const SLOT_COUNT: usize = crate::catalogue::SLOTS.len();
pub const STAT_COUNT: usize = 12;
pub const STAT_NAMES: [&str; STAT_COUNT] = [
    "damage", "rate", "recoil", "spread", "range", "ads", "reload", "noise", "capacity", "move",
    "zoom", "pen",
];

pub const WEAPON_EQUIPPED: u32 = 1;
pub const WEAPON_SLOTS_VALID: u32 = 2;
pub const WEAPON_STATS_VALID: u32 = 4;

/// The four menu stats (0-10 scale) and hidden raw damage per shot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GameStats {
    pub damage: f32,
    pub accuracy: f32,
    pub handling: f32,
    pub range: f32,
    pub raw_damage: f32,
}

impl GameStats {
    pub const fn new(
        damage: f32,
        accuracy: f32,
        handling: f32,
        range: f32,
        raw_damage: f32,
    ) -> Self {
        Self {
            damage,
            accuracy,
            handling,
            range,
            raw_damage,
        }
    }
}

impl Default for GameStats {
    fn default() -> Self {
        Self::new(5.0, 5.0, 5.0, 5.0, 25.0)
    }
}

/// Verified floats in the game's `CWeaponInfo` accuracy stats block.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AccuracyBlock {
    pub accuracy_spread: f32,
    pub recoil_accuracy_max: f32,
    pub recoil_error_time: f32,
    pub recoil_recovery_rate: f32,
    pub bloom_per_shot: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponState {
    pub weapon_id: u32,
    pub flags: u32,
    pub rounds: u32,
    pub slots: [[u8; SLOT_NAME_MAX]; SLOT_COUNT],
    pub stats: [f32; STAT_COUNT],
    pub game: GameStats,
    pub accuracy_block: AccuracyBlock,
    /// Minimum raw damage (`+0x0B8` in the weapon data block), when the game
    /// exposes a non-zero value. Zero means the field is absent or unused.
    pub raw_damage_min: f32,
}

impl Default for WeaponState {
    fn default() -> Self {
        let mut stats = [100.0f32; STAT_COUNT];
        stats[10] = 1.0;
        stats[11] = 1.0;
        Self {
            weapon_id: 0,
            flags: 0,
            rounds: 0,
            slots: [[0u8; SLOT_NAME_MAX]; SLOT_COUNT],
            stats,
            game: GameStats::default(),
            accuracy_block: AccuracyBlock::default(),
            raw_damage_min: 0.0,
        }
    }
}

impl WeaponState {
    /// A stock weapon: every percent stat is 100, zoom and armour piercing are 1.
    pub fn stock(weapon_id: u32, rounds: u32) -> Self {
        Self {
            weapon_id,
            flags: WEAPON_EQUIPPED | WEAPON_SLOTS_VALID | WEAPON_STATS_VALID,
            rounds,
            ..Self::default()
        }
    }

    pub fn slot_text(&self, index: usize) -> String {
        let bytes = &self.slots[index];
        let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        String::from_utf8_lossy(&bytes[..len]).into_owned()
    }

    pub fn set_slot_text(&mut self, index: usize, text: &str) {
        self.slots[index] = [0u8; SLOT_NAME_MAX];
        let bytes = text.as_bytes();
        let len = bytes.len().min(SLOT_NAME_MAX - 1);
        self.slots[index][..len].copy_from_slice(&bytes[..len]);
    }
}
