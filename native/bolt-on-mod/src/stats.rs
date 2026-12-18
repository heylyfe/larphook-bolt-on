// SPDX-License-Identifier: GPL-3.0-or-later
//! The four menu stats (out of 10) and hidden raw damage per shot, plus the
//! verified `CWeaponInfo` accuracy-block values the game actually reads.
//!
//! Runtime memory facts (GTA VI 1.0.2.1):
//! - weapon definition lookup at RVA `0x0081790` (Kerosene, verified in game);
//! - `CWeaponInfo = [def + 0x28]`;
//! - accuracy stats block = `[CWeaponInfo + 0x68]` (Kerosene, verified in game);
//! - `+0x24` AccuracySpread, `+0x50` RecoilAccuracyMax,
//!   `+0x54` RecoilErrorTime, `+0x58` RecoilRecoveryRate,
//!   `+0x5C` bloom per shot (all `f32`, writable);
//! - weapon data block = `[CWeaponInfo + 0x10]` (public 1.0.2.1 Cheat Engine
//!   table `GTA6_VIctory_v2.0.CT`, which walks the weapon catalog and writes
//!   `+0x0B0` Damage and `+0x0B8` minimum damage for one-shot bullets);
//! - `+0x0B0` raw damage per shot, `+0x0B8` minimum raw damage (both `f32`).
//!
//! The four menu stat rows (Damage, Accuracy, Handling, Range out of 10) are
//! still not found at runtime. They come from item-catalog stat rows, not from
//! the accuracy or weapon data blocks, and no public 1.0.2.1 source gives a
//! verified runtime address for them. Those bars are modelled and shown in the
//! editor, but only the verified accuracy block and raw damage are written to
//! game memory.

use std::collections::BTreeMap;

use crate::weapon::{AccuracyBlock, GameStats};

/// One part's effect on the game-facing stats. Optics, charm and paint are
/// always zero. Values are in menu-bar points (0-10 scale).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GameEffect {
    pub damage: f32,
    pub accuracy: f32,
    pub handling: f32,
    pub range: f32,
}

impl GameEffect {
    pub const ZERO: Self = Self {
        damage: 0.0,
        accuracy: 0.0,
        handling: 0.0,
        range: 0.0,
    };

    pub fn plus(self, other: Self) -> Self {
        Self {
            damage: self.damage + other.damage,
            accuracy: self.accuracy + other.accuracy,
            handling: self.handling + other.handling,
            range: self.range + other.range,
        }
    }
}

/// One tunable field in the `[part_effects]` table. The four menu fields use
/// the 0-10 bar points shown in the editor and F10 readout. The plan fields
/// use the percentage changes written to the weapon plan; `plan_damage` and
/// `plan_range` map to the plan's `damage` and `range`, `zoom` and `pen` are
/// absolute values. Only non-optic slots have menu effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectField {
    Damage,
    Accuracy,
    Handling,
    Range,
    PlanDamage,
    Ads,
    Move,
    Noise,
    Recoil,
    PlanRange,
    Spread,
    Reload,
    Capacity,
    Zoom,
    Pen,
}

impl EffectField {
    pub const ALL: [EffectField; 15] = [
        EffectField::Damage,
        EffectField::Accuracy,
        EffectField::Handling,
        EffectField::Range,
        EffectField::PlanDamage,
        EffectField::Ads,
        EffectField::Move,
        EffectField::Noise,
        EffectField::Recoil,
        EffectField::PlanRange,
        EffectField::Spread,
        EffectField::Reload,
        EffectField::Capacity,
        EffectField::Zoom,
        EffectField::Pen,
    ];

    pub fn name(self) -> &'static str {
        match self {
            EffectField::Damage => "damage",
            EffectField::Accuracy => "accuracy",
            EffectField::Handling => "handling",
            EffectField::Range => "range",
            EffectField::PlanDamage => "plan_damage",
            EffectField::Ads => "ads",
            EffectField::Move => "move",
            EffectField::Noise => "noise",
            EffectField::Recoil => "recoil",
            EffectField::PlanRange => "plan_range",
            EffectField::Spread => "spread",
            EffectField::Reload => "reload",
            EffectField::Capacity => "capacity",
            EffectField::Zoom => "zoom",
            EffectField::Pen => "pen",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let lower = text.trim().to_ascii_lowercase();
        Self::ALL
            .iter()
            .copied()
            .find(|field| field.name() == lower)
    }

    pub fn is_menu(self) -> bool {
        matches!(
            self,
            EffectField::Damage
                | EffectField::Accuracy
                | EffectField::Handling
                | EffectField::Range
        )
    }

    pub fn is_absolute(self) -> bool {
        matches!(self, EffectField::Zoom | EffectField::Pen)
    }

    /// Map a plan field name to its tunable field. The catalogue uses
    /// `damage` and `range` for plan stats; the table names those
    /// `plan_damage` and `plan_range` so they do not look like menu bars.
    pub fn from_plan_stat(name: &str) -> Option<Self> {
        match name {
            "damage" => Some(EffectField::PlanDamage),
            "ads" => Some(EffectField::Ads),
            "move" => Some(EffectField::Move),
            "noise" => Some(EffectField::Noise),
            "recoil" => Some(EffectField::Recoil),
            "range" => Some(EffectField::PlanRange),
            "spread" => Some(EffectField::Spread),
            "reload" => Some(EffectField::Reload),
            "capacity" => Some(EffectField::Capacity),
            "zoom" => Some(EffectField::Zoom),
            "pen" => Some(EffectField::Pen),
            _ => None,
        }
    }

    pub fn plan_stat_name(self) -> Option<&'static str> {
        match self {
            EffectField::PlanDamage => Some("damage"),
            EffectField::Ads => Some("ads"),
            EffectField::Move => Some("move"),
            EffectField::Noise => Some("noise"),
            EffectField::Recoil => Some("recoil"),
            EffectField::PlanRange => Some("range"),
            EffectField::Spread => Some("spread"),
            EffectField::Reload => Some("reload"),
            EffectField::Capacity => Some("capacity"),
            EffectField::Zoom => Some("zoom"),
            EffectField::Pen => Some("pen"),
            _ => None,
        }
    }

    /// Clamp a tuned value to the same safe ranges used by the stat write:
    /// menu bars at most one full 0-10 bar, plan percent fields within a
    /// broad finite change, zoom through the camera limit and pen in 0-100.
    pub fn clamp_value(self, value: f32) -> f32 {
        if !value.is_finite() {
            return match self {
                EffectField::Zoom | EffectField::Pen => 1.0,
                _ => 0.0,
            };
        }
        match self {
            EffectField::Damage
            | EffectField::Accuracy
            | EffectField::Handling
            | EffectField::Range => value.clamp(-10.0, 10.0),
            EffectField::Zoom => crate::optics::clamp_zoom(value),
            EffectField::Pen => value.clamp(0.0, 100.0),
            _ => value.clamp(-1000.0, 1000.0),
        }
    }
}

/// Per-part overrides from `settings.ini` `[part_effects]`. Missing parts and
/// missing fields fall back to the built-in tables, so an empty table and an
/// old `settings.ini` behave exactly like the defaults.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartEffects {
    overrides: BTreeMap<String, BTreeMap<EffectField, f32>>,
}

impl PartEffects {
    pub fn is_empty(&self) -> bool {
        self.overrides.is_empty()
    }

    pub fn field_count(&self) -> usize {
        self.overrides.values().map(|fields| fields.len()).sum()
    }

    pub fn set(&mut self, id: &str, field: EffectField, value: f32) {
        self.overrides
            .entry(id.trim().to_ascii_lowercase())
            .or_default()
            .insert(field, field.clamp_value(value));
    }

    /// Drop one tuned field so it falls back to the built-in default again.
    pub fn remove(&mut self, id: &str, field: EffectField) {
        let key = id.trim().to_ascii_lowercase();
        if let Some(fields) = self.overrides.get_mut(&key) {
            fields.remove(&field);
            if fields.is_empty() {
                self.overrides.remove(&key);
            }
        }
    }

    pub fn get(&self, id: &str, field: EffectField) -> Option<f32> {
        self.overrides
            .get(&id.trim().to_ascii_lowercase())
            .and_then(|fields| fields.get(&field).copied())
    }

    pub fn overrides(&self, id: &str) -> impl Iterator<Item = (EffectField, f32)> + '_ {
        let key = id.trim().to_ascii_lowercase();
        self.overrides
            .get(&key)
            .into_iter()
            .flat_map(|fields| fields.iter().map(|(field, value)| (*field, *value)))
    }

    /// Built-in menu effect with any tuned fields applied.
    pub fn menu_effect(&self, id: &str) -> GameEffect {
        let base = item_effect(id);
        GameEffect {
            damage: self
                .get(id, EffectField::Damage)
                .unwrap_or(base.damage),
            accuracy: self
                .get(id, EffectField::Accuracy)
                .unwrap_or(base.accuracy),
            handling: self
                .get(id, EffectField::Handling)
                .unwrap_or(base.handling),
            range: self.get(id, EffectField::Range).unwrap_or(base.range),
        }
    }

    /// Tuned value for one catalogue plan field, or the built-in value when
    /// the field is not in the table.
    pub fn plan_value(&self, id: &str, stat_name: &str, default: f32) -> f32 {
        EffectField::from_plan_stat(stat_name)
            .and_then(|field| self.get(id, field))
            .unwrap_or(default)
    }
}

/// Built-in per-part menu effects. Edit the defaults in `stats.rs`, or tune
/// them at runtime in `settings.ini` `[part_effects]`.
pub fn item_effect(id: &str) -> GameEffect {
    let e = |damage, accuracy, handling, range| GameEffect {
        damage,
        accuracy,
        handling,
        range,
    };
    match id {
        // Muzzle
        "muzzle.suppressor" => e(-0.3, 0.3, -0.4, -0.8),
        "muzzle.oilcan" => e(-0.2, 0.1, -0.2, -1.2),
        "muzzle.compensator" => e(0.0, 0.8, -0.2, 0.0),
        "muzzle.brake" => e(0.0, 0.6, -0.4, -0.2),
        "muzzle.flashhider" => e(0.0, 0.4, 0.0, 0.0),
        "muzzle.choke" => e(0.0, 0.4, -0.3, 0.6),
        // Barrel
        "barrel.long" => e(0.3, 0.5, -1.0, 1.6),
        "barrel.short" => e(-0.2, -0.6, 1.2, -1.2),
        "barrel.heavy" => e(0.0, 1.0, -1.1, 0.2),
        "barrel.light" => e(0.0, -0.4, 0.9, -0.2),
        "barrel.match" => e(0.0, 1.1, -0.4, 0.8),
        // Underbarrel
        "underbarrel.angled" => e(0.0, 0.5, 0.4, 0.0),
        "underbarrel.vertical" => e(0.0, 0.8, -0.3, 0.0),
        "underbarrel.bipod" => e(0.0, 0.4, -1.0, 0.3),
        "underbarrel.laser" => e(0.0, 0.5, 0.0, 0.0),
        "underbarrel.flashlight" => e(0.0, 0.0, -0.1, 0.0),
        "underbarrel.sling" => e(0.0, 0.0, 0.6, 0.0),
        // Laser
        "laser.dbla" => e(0.0, 0.6, -0.1, 0.0),
        // Dedicated bipod, bayonet, flashlight and grenade launcher slots
        "bipod.harris" => e(0.0, 0.8, 0.3, 0.0),
        "bayonet.blade" => e(0.0, 0.0, -0.2, 0.0),
        "flashlight.torch" => e(0.0, 0.0, -0.1, 0.0),
        "grenade_launcher.m203" => e(0.0, 0.0, -1.2, 0.0),
        // Magazine
        "magazine.extended" => e(0.0, 0.0, -0.2, 0.0),
        "magazine.drum" => e(0.0, -0.3, -1.5, 0.0),
        "magazine.quickdraw" => e(0.0, 0.0, 0.4, 0.0),
        "magazine.taped" => e(0.0, -0.2, -0.5, 0.0),
        "magazine.belt" => e(0.0, -0.3, -0.7, 0.0),
        // Stock
        "stock.heavy" => e(0.0, 1.0, -1.2, 0.0),
        "stock.light" => e(0.0, -0.5, 1.0, 0.0),
        "stock.folding" => e(0.0, -0.3, 0.7, 0.0),
        "stock.riser" => e(0.0, 0.6, -0.2, 0.4),
        "stock.skeleton" => e(0.0, -0.2, 0.8, 0.0),
        // Ammo
        "ammo.ap" => e(-0.4, 0.0, -0.2, 0.8),
        "ammo.hollow" => e(0.7, 0.0, -0.1, -0.6),
        "ammo.tracer" => e(-0.1, 0.4, 0.0, 0.2),
        "ammo.rubber" => e(-2.5, 0.0, 0.6, -0.5),
        "ammo.subsonic" => e(-0.2, 0.2, -0.2, -1.0),
        // Stock parts, optics, charm and paint change no stats.
        _ => GameEffect::ZERO,
    }
}

/// Sum the effects of every fitted item with `settings.ini` tuning applied.
pub fn effects_for_items_with(
    items: &BTreeMap<String, String>,
    part_effects: &PartEffects,
) -> GameEffect {
    let mut total = GameEffect::ZERO;
    for id in items.values() {
        total = total.plus(part_effects.menu_effect(id));
    }
    total
}

/// Sum the built-in effects of every fitted item. Stock item ids have zero
/// effects.
pub fn effects_for_items(items: &BTreeMap<String, String>) -> GameEffect {
    effects_for_items_with(items, &PartEffects::default())
}

/// Add an effect to a stock gun: bars clamp to 0..10, raw damage scales with
/// the damage delta (4% per bar point) and stays at least 1.
pub fn apply_effect(stock: GameStats, effect: GameEffect) -> GameStats {
    let finite_or = |value: f32, fallback: f32| {
        if value.is_finite() {
            value
        } else {
            fallback
        }
    };
    let stock_damage = finite_or(stock.damage, 0.0);
    let damage = (stock_damage + finite_or(effect.damage, 0.0)).clamp(0.0, 10.0);
    let accuracy = (finite_or(stock.accuracy, 0.0) + finite_or(effect.accuracy, 0.0)).clamp(0.0, 10.0);
    let handling = (finite_or(stock.handling, 0.0) + finite_or(effect.handling, 0.0)).clamp(0.0, 10.0);
    let range = (finite_or(stock.range, 0.0) + finite_or(effect.range, 0.0)).clamp(0.0, 10.0);
    let base_raw = finite_or(stock.raw_damage, 1.0).max(0.0);
    let raw_damage = (base_raw * (1.0 + (damage - stock_damage) * 0.04)).clamp(1.0, 50000.0);
    GameStats {
        damage,
        accuracy,
        handling,
        range,
        raw_damage,
    }
}

fn scale_value(value: f32, factor: f32, low: f32, high: f32) -> f32 {
    if value == 0.0 || !value.is_finite() || !factor.is_finite() {
        0.0
    } else {
        (value * factor).clamp(low, high)
    }
}

/// Scale the verified accuracy block for an accuracy-bar change. Only the
/// three fields verified in game are changed (`AccuracySpread`,
/// `RecoilAccuracyMax`, `bloom per shot`); `RecoilErrorTime` and
/// `RecoilRecoveryRate` stay at their baseline values.
pub fn scale_accuracy_block(base: AccuracyBlock, accuracy_delta: f32) -> AccuracyBlock {
    let d = if accuracy_delta.is_finite() {
        accuracy_delta.clamp(-3.0, 3.0)
    } else {
        0.0
    };
    let keep = |value: f32| if value.is_finite() { value } else { 0.0 };
    AccuracyBlock {
        accuracy_spread: scale_value(base.accuracy_spread, 1.0 - 0.08 * d, 0.05, 64.0),
        recoil_accuracy_max: scale_value(base.recoil_accuracy_max, 1.0 - 0.06 * d, 0.05, 64.0),
        recoil_error_time: keep(base.recoil_error_time),
        recoil_recovery_rate: keep(base.recoil_recovery_rate),
        bloom_per_shot: scale_value(base.bloom_per_shot, 1.0 - 0.07 * d, 0.01, 64.0),
    }
}

/// Scale the optional minimum raw damage (`+0x0B8`) by the same factor as the
/// main raw damage (`+0x0B0`). Invalid baselines become zero instead of
/// propagating negative or non-finite values.
pub fn scale_raw_damage_min(base_min: f32, base_raw: f32, new_raw: f32) -> f32 {
    if !base_min.is_finite() || base_min <= 0.0 {
        return 0.0;
    }
    if !base_raw.is_finite() || base_raw <= 0.0 || !new_raw.is_finite() {
        return base_min.clamp(0.0, 50000.0);
    }
    (base_min * (new_raw / base_raw)).clamp(0.0, 50000.0)
}

/// Neutral stock values for one known gun from the 1.0.2.1 weapon catalog.
/// Bars are 0-10; raw damage is the catalog hit value (Hillinger Heathen 30,
/// Kozlov KZ-59 20, Duke 556 25).
pub fn stock_for_hash(hash: u32) -> Option<GameStats> {
    match hash {
        0x1CDD_313E => Some(GameStats::new(5.0, 6.2, 5.8, 6.2, 30.0)),
        0x5DD5_E66D => Some(GameStats::new(5.4, 5.2, 5.2, 6.5, 20.0)),
        0x298D_4E30 => Some(GameStats::new(5.0, 6.0, 5.8, 6.2, 25.0)),
        _ => None,
    }
}

/// Known stock values by weapon name. Returns `None` for guns that are not
/// in the weapon database; callers that must not guess use this lookup.
pub fn known_stock_for_name(name: &str) -> Option<GameStats> {
    let lower = name.to_ascii_lowercase();
    if lower.contains("heathen") {
        Some(GameStats::new(5.0, 6.2, 5.8, 6.2, 30.0))
    } else if lower.contains("kz-59") || lower.contains("kz 59") {
        Some(GameStats::new(5.4, 5.2, 5.2, 6.5, 20.0))
    } else if lower.contains("duke 556") || lower.contains("duke-556") {
        Some(GameStats::new(5.0, 6.0, 5.8, 6.2, 25.0))
    } else {
        None
    }
}

/// Stock stats by weapon name for the editor. Unknown guns use a neutral
/// placeholder (5/5/5/5, raw 25) and are noted as such in `docs/GUIDE.md#stats-and-part-effects`.
pub fn stock_for_name(name: &str, family: &str) -> GameStats {
    known_stock_for_name(name).unwrap_or_else(|| match family {
        "pistol" => GameStats::new(4.8, 5.0, 6.5, 4.8, 22.0),
        "smg" => GameStats::new(4.4, 4.8, 6.2, 4.4, 18.0),
        "sniper" => GameStats::new(7.0, 7.2, 3.8, 7.5, 70.0),
        "lmg" => GameStats::new(5.5, 4.2, 4.0, 5.8, 40.0),
        "shotgun" => GameStats::new(6.8, 4.0, 5.0, 3.2, 20.0),
        _ => GameStats::new(5.0, 5.0, 5.2, 6.0, 25.0),
    })
}

/// Primary stock lookup for runtime: exact hash first, then the gun name.
pub fn stock_for_game(hash: u32, name: &str) -> GameStats {
    stock_for_hash(hash).unwrap_or_else(|| stock_for_name(name, "rifle"))
}

/// Exact stock lookup for the F10 readout. Returns `None` when the gun is not
/// in the weapon database, so the readout can log that plainly.
pub fn stock_for_known_game(hash: u32, name: &str) -> Option<GameStats> {
    stock_for_hash(hash).or_else(|| known_stock_for_name(name))
}

fn readout_line(label: &str, stock: f32, fitted: f32) -> String {
    let clean = |value: f32| if value.is_finite() { value } else { 0.0 };
    let stock = clean(stock);
    let fitted = clean(fitted);
    let mut diff = fitted - stock;
    if diff == 0.0 {
        diff = 0.0;
    }
    let sign = if diff >= 0.0 { "+" } else { "" };
    format!("{label}: stock {stock:.2}, fitted {fitted:.2}, diff {sign}{diff:.2}")
}

/// One compact F10 log block: gun name, per-slot build, the four menu stats,
/// hidden raw and minimum raw damage and the fitted optic zoom. Stock and
/// fitted menu values come from the same `apply_effect` calculation as the
/// editor stats panel; the caller supplies only the log text.
#[allow(clippy::too_many_arguments)]
pub fn readout_block(
    gun_name: &str,
    build: &str,
    stock: GameStats,
    fitted: GameStats,
    min_raw_stock: f32,
    min_raw_fitted: f32,
    optic_zoom: Option<f32>,
) -> String {
    let zoom = match optic_zoom {
        Some(value) if value.is_finite() => format!("{value:.2}"),
        _ => "none".to_string(),
    };
    let lines = vec![
        format!("stats readout: {gun_name}"),
        format!("build: {build}"),
        "menu stats (0-10):".to_string(),
        format!("  {}", readout_line("Damage", stock.damage, fitted.damage)),
        format!("  {}", readout_line("Accuracy", stock.accuracy, fitted.accuracy)),
        format!("  {}", readout_line("Handling", stock.handling, fitted.handling)),
        format!("  {}", readout_line("Range", stock.range, fitted.range)),
        "raw damage per shot:".to_string(),
        format!("  {}", readout_line("Raw damage", stock.raw_damage, fitted.raw_damage)),
        format!("  {}", readout_line("Min raw damage", min_raw_stock, min_raw_fitted)),
        format!("optic zoom: {zoom}"),
    ];
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_barrel_helps_range_and_accuracy_and_hurts_handling() {
        let stock = GameStats::new(5.0, 6.0, 5.8, 6.2, 25.0);
        let longer = apply_effect(stock, item_effect("barrel.long"));
        assert!(longer.range > stock.range);
        assert!(longer.accuracy > stock.accuracy);
        assert!(longer.handling < stock.handling);
        assert!(longer.raw_damage > stock.raw_damage);
        assert!(longer.raw_damage < 40.0);
    }

    #[test]
    fn new_slot_items_have_builtin_menu_effects_and_defaults() {
        let expected = [
            ("bipod.harris", 0.0, 0.8, 0.3, 0.0),
            ("bayonet.blade", 0.0, 0.0, -0.2, 0.0),
            ("flashlight.torch", 0.0, 0.0, -0.1, 0.0),
            ("grenade_launcher.m203", 0.0, 0.0, -1.2, 0.0),
        ];
        let defaults = PartEffects::default();
        for (id, damage, accuracy, handling, range) in expected {
            let effect = item_effect(id);
            assert_eq!(
                effect,
                GameEffect {
                    damage,
                    accuracy,
                    handling,
                    range
                },
                "{id} builtin menu effect"
            );
            assert_eq!(defaults.menu_effect(id), effect, "{id} default menu effect");
        }
        for id in [
            "bipod.none",
            "bayonet.none",
            "flashlight.none",
            "grenade_launcher.none",
        ] {
            assert_eq!(item_effect(id), GameEffect::ZERO, "{id} stock item");
        }
        let items = BTreeMap::from([
            ("bipod".to_string(), "bipod.harris".to_string()),
            ("bayonet".to_string(), "bayonet.blade".to_string()),
            (
                "flashlight".to_string(),
                "flashlight.torch".to_string(),
            ),
            (
                "grenade_launcher".to_string(),
                "grenade_launcher.m203".to_string(),
            ),
        ]);
        let combined = effects_for_items(&items);
        assert_eq!(combined.damage, 0.0);
        assert!((combined.accuracy - 0.8).abs() < 1e-6);
        assert!((combined.handling + 1.2).abs() < 1e-6);
        assert_eq!(combined.range, 0.0);
    }

    #[test]
    fn optics_do_not_change_stats() {
        let items = BTreeMap::from([
            ("optic".to_string(), "optic.scope8x".to_string()),
            ("charm".to_string(), "charm.none".to_string()),
        ]);
        assert_eq!(effects_for_items(&items), GameEffect::ZERO);
    }

    #[test]
    fn bars_clamp_to_zero_and_ten() {
        let stock = GameStats::new(0.5, 9.8, 0.5, 9.8, 20.0);
        let changed = apply_effect(stock, GameEffect::default().plus(item_effect("ammo.rubber")));
        assert!(changed.damage >= 0.0 && changed.damage <= 10.0);
        assert!(changed.range >= 0.0 && changed.raw_damage >= 1.0);
        let boosted = apply_effect(stock, item_effect("barrel.long"));
        assert_eq!(boosted.range, 10.0);
        assert_eq!(boosted.accuracy, 10.0);
    }

    #[test]
    fn accuracy_block_scales_from_baseline_and_clamps() {
        let base = AccuracyBlock {
            accuracy_spread: 2.5,
            recoil_accuracy_max: 1.0,
            recoil_error_time: 0.0,
            recoil_recovery_rate: 1.0,
            bloom_per_shot: 0.175,
        };
        let better = scale_accuracy_block(base, 1.0);
        assert!(better.accuracy_spread < base.accuracy_spread);
        assert!(better.recoil_accuracy_max < base.recoil_accuracy_max);
        assert!(better.bloom_per_shot < base.bloom_per_shot);
        assert_eq!(better.recoil_error_time, base.recoil_error_time);
        assert_eq!(better.recoil_recovery_rate, base.recoil_recovery_rate);
        let worse = scale_accuracy_block(base, -1.0);
        assert!(worse.accuracy_spread > base.accuracy_spread);
        let extreme = scale_accuracy_block(base, -100.0);
        assert!(extreme.accuracy_spread.is_finite() && extreme.accuracy_spread > 0.0);
    }

    #[test]
    fn catalog_baselines_match_known_guns() {
        let heathen = stock_for_hash(0x1CDD_313E).unwrap();
        assert_eq!((heathen.damage, heathen.accuracy), (5.0, 6.2));
        assert_eq!(heathen.raw_damage, 30.0);
        let kz = stock_for_hash(0x5DD5_E66D).unwrap();
        assert_eq!(kz.raw_damage, 20.0);
        assert_eq!(stock_for_name("Duke 556", "rifle").raw_damage, 25.0);
    }

    #[test]
    fn raw_damage_min_scales_with_raw_damage() {
        let scaled = scale_raw_damage_min(12.0, 25.0, 25.7);
        assert!((scaled - 12.336).abs() < 0.001);
        assert_eq!(scale_raw_damage_min(0.0, 25.0, 25.7), 0.0);
        assert_eq!(scale_raw_damage_min(12.0, 0.0, 25.7), 12.0);
        assert_eq!(scale_raw_damage_min(12.0, 25.0, f32::NAN), 12.0);
        assert_eq!(scale_raw_damage_min(-4.0, 25.0, 25.7), 0.0);
        assert_eq!(scale_raw_damage_min(f32::NAN, 25.0, 25.7), 0.0);
    }

    #[test]
    fn non_finite_inputs_stay_finite_and_non_negative() {
        let stock = GameStats::new(f32::NAN, 5.0, 5.0, 5.0, 25.0);
        let effect = GameEffect {
            damage: f32::NAN,
            accuracy: 1.0,
            handling: f32::INFINITY,
            range: 0.0,
        };
        let out = apply_effect(stock, effect);
        assert!(out.damage.is_finite() && out.accuracy.is_finite());
        assert!(out.handling.is_finite() && out.raw_damage.is_finite());
        let scaled = scale_accuracy_block(
            AccuracyBlock {
                accuracy_spread: f32::NAN,
                recoil_accuracy_max: 1.0,
                recoil_error_time: f32::NAN,
                recoil_recovery_rate: 1.0,
                bloom_per_shot: 0.1,
            },
            f32::NAN,
        );
        assert_eq!(scaled.accuracy_spread, 0.0);
        assert_eq!(scaled.recoil_error_time, 0.0);
        assert!(scaled.bloom_per_shot.is_finite());
    }

    #[test]
    fn zero_effect_keeps_raw_damage() {
        let stock = GameStats::new(5.0, 6.0, 5.8, 6.2, 25.0);
        assert_eq!(apply_effect(stock, GameEffect::ZERO), stock);
    }

    #[test]
    fn high_stock_raw_damage_keeps_game_limit() {
        let stock = GameStats::new(5.0, 6.0, 5.8, 6.2, 1500.0);
        assert_eq!(apply_effect(stock, GameEffect::ZERO).raw_damage, 1500.0);
        let boosted = apply_effect(
            stock,
            GameEffect {
                damage: 1.0,
                ..GameEffect::ZERO
            },
        );
        assert!((boosted.raw_damage - 1560.0).abs() < 0.001);
        let huge = GameStats::new(5.0, 6.0, 5.8, 6.2, 60000.0);
        assert_eq!(apply_effect(huge, GameEffect::ZERO).raw_damage, 50000.0);
    }
}
