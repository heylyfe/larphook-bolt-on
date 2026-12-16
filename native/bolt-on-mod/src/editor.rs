// SPDX-License-Identifier: GPL-3.0-or-later
//! The in-mod Bolt-On attachment editor: state, placement, layout and hit
//! testing. The Windows panel draws this state with GDI; every other platform
//! and the tests drive the same pure code.
//!
//! The editor uses the runtime's own part-to-model binding
//! (`model_key::resolve_attachment_model`) and the runtime's own placement
//! (`shape::place_parts` + `shape::fit_part_model`) so a part picked here and
//! the part spawned in game agree. Picking a part writes `config.toml` at once.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::catalogue::{Item, CONFLICTS, ITEMS, SLOTS};
use crate::config::{
    self, family_allows, item_by_id, plan_for_items, LoadoutConfig, Plan,
};
use crate::glb::{AttachmentNode, GunModel};
use crate::model_key::{self, NamedModel};
use crate::shape::{self, GunBounds, PartPlacement, ShapeKind};
use crate::weapon::STAT_NAMES;

pub const WINDOW_TITLE: &str = "Bolt-On attachments";
pub const SLOT_LABELS: [&str; 9] = [
    "Muzzle",
    "Barrel",
    "Optic",
    "Underbarrel",
    "Magazine",
    "Stock",
    "Ammo",
    "Charm",
    "Paint",
];
pub const STAT_LABELS: [&str; 12] = [
    "Damage",
    "Fire rate",
    "Recoil",
    "Spread",
    "Range",
    "ADS",
    "Reload",
    "Noise",
    "Capacity",
    "Move",
    "Zoom",
    "Penetration",
];

/// Where the gun preview geometry came from. The settings screen cannot reach
/// the game's renderer, so the preview is a side view drawn from these numbers
/// and says so in the panel and the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewSource {
    /// Real gun bounding box from `LookupModelByKey` on the held gun.
    GameBounds,
    /// Optional user GLB override, which the runtime also uses.
    OverrideGlb,
    /// The game has not supplied a held gun box yet.
    Missing,
}

impl PreviewSource {
    pub fn label(self) -> &'static str {
        match self {
            PreviewSource::GameBounds => "real gun box from LookupModelByKey (side view)",
            PreviewSource::OverrideGlb => "optional GLB override (side view)",
            PreviewSource::Missing => "no gun model box from the game yet",
        }
    }

    pub fn is_real_game_model(self) -> bool {
        matches!(self, PreviewSource::GameBounds)
    }
}

/// The held gun the editor previews and fits parts to.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorGun {
    pub family: String,
    pub name: String,
    pub model_key: Option<u64>,
    pub bounds: Option<GunBounds>,
    pub nodes: BTreeMap<String, AttachmentNode>,
    pub source: PreviewSource,
    pub override_path: Option<PathBuf>,
}

impl EditorGun {
    pub fn new(
        family: impl Into<String>,
        name: impl Into<String>,
        model_key: Option<u64>,
        model: Option<GunModel>,
        source: PreviewSource,
        override_path: Option<PathBuf>,
    ) -> Self {
        let (bounds, nodes) = match model {
            Some(model) => (Some(model.bounds), model.nodes),
            None => (None, BTreeMap::new()),
        };
        Self {
            family: family.into(),
            name: name.into(),
            model_key,
            bounds,
            nodes,
            source,
            override_path,
        }
    }
}

/// One recipe model as the editor draws it, with the same fitted local
/// offset/rotation/scale as the runtime spawns.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewModel {
    pub name: String,
    pub key: u64,
    pub kind: ShapeKind,
    pub offset: [f32; 3],
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub tint: [f32; 4],
}

/// One fitted part as the editor draws it. `min`/`max` are gun-local bounds:
/// for a real game model they are the model's own bounds scaled and moved so
/// its mounting face touches `anchor`; for a code shape they are the code
/// shape box placed at the same anchor. `models` holds each fitted recipe
/// model, so the preview draws every recipe piece at its local offset.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewPart {
    pub slot: String,
    pub item: String,
    pub kind: ShapeKind,
    pub model_name: Option<String>,
    pub model_key: Option<u64>,
    pub model_bounds: Option<GunBounds>,
    pub anchor: [f32; 3],
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub fell_back: bool,
    pub models: Vec<PreviewModel>,
}

impl PreviewPart {
    pub fn uses_game_model(&self) -> bool {
        self.model_name.is_some() && self.model_key.is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorAction {
    SelectSlot(usize),
    PickItem(String),
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionOutcome {
    NoChange,
    Changed,
    Close,
}

#[derive(Clone, Debug)]
pub struct EditorSession {
    pub config_path: Option<PathBuf>,
    pub config: LoadoutConfig,
    pub gun: EditorGun,
    pub models: Vec<NamedModel>,
    pub table: BTreeMap<String, String>,
    pub part_bounds: BTreeMap<u64, GunBounds>,
    pub selected_slot: usize,
    pub notice: Option<String>,
}

impl EditorSession {
    pub fn new(
        mut config: LoadoutConfig,
        config_path: Option<PathBuf>,
        gun: EditorGun,
        models: Vec<NamedModel>,
        table: BTreeMap<String, String>,
        part_bounds: BTreeMap<u64, GunBounds>,
    ) -> Self {
        // Stock parts belong to the slot by default and are not written back.
        config
            .items
            .retain(|_, id| !config::is_stock_item(id) && item_by_id(id).is_some());
        Self {
            config_path,
            config,
            gun,
            models,
            table,
            part_bounds,
            selected_slot: 0,
            notice: None,
        }
    }

    pub fn selected_slot(&self) -> &'static str {
        SLOTS[self.selected_slot.min(SLOTS.len() - 1)]
    }

    pub fn select_slot(&mut self, index: usize) -> bool {
        if index < SLOTS.len() {
            self.selected_slot = index;
            true
        } else {
            false
        }
    }

    pub fn select_slot_name(&mut self, slot: &str) -> bool {
        match config::slot_index(slot) {
            Some(index) => self.select_slot(index),
            None => false,
        }
    }

    pub fn selected_item_id(&self, slot: &str) -> Option<&str> {
        match self.config.items.get(slot) {
            Some(id) => Some(id.as_str()),
            None => default_item_id(slot),
        }
    }

    pub fn selected_item(&self) -> Option<&'static Item> {
        self.selected_item_id(self.selected_slot())
            .and_then(item_by_id)
    }

    pub fn item_selected(&self, id: &str) -> bool {
        let Some(item) = item_by_id(id) else {
            return false;
        };
        self.selected_item_id(item.slot) == Some(id)
    }

    /// Why a part cannot be picked for this config family/loadout, if it
    /// cannot. Stock parts and valid parts return `None`.
    pub fn item_blocked(&self, id: &str) -> Option<String> {
        let item = item_by_id(id)?;
        if !family_allows(item.slot, &self.config.family) {
            return Some(format!("Does not fit {}", self.config.family));
        }
        for (a, b) in CONFLICTS {
            let other = if id == *a {
                *b
            } else if id == *b {
                *a
            } else {
                continue;
            };
            let other_slot = item_by_id(other).map(|entry| entry.slot).unwrap_or("");
            if self
                .config
                .items
                .get(other_slot)
                .is_some_and(|current| current == other)
            {
                return Some(format!("Conflicts with {}", pretty_item_name(other)));
            }
        }
        None
    }

    pub fn slot_items(&self, slot: &str) -> Vec<&'static Item> {
        ITEMS.iter().filter(|item| item.slot == slot).collect()
    }

    /// Current plan: same numbers, rounding and price as `config.toml`.
    pub fn plan(&self) -> Plan {
        plan_for_items(&self.config.items, self.config.rounds).unwrap_or(Plan {
            stats: {
                let mut stats = [100.0f32; 12];
                stats[10] = 1.0;
                stats[11] = 1.0;
                stats
            },
            price: 0,
            rounds: None,
        })
    }

    pub fn price(&self) -> i64 {
        self.plan().price
    }

    /// One line in the same shape as the runtime's config log line.
    pub fn plan_line(&self) -> String {
        let plan = self.plan();
        let mut parts = Vec::new();
        for (index, name) in STAT_NAMES.iter().enumerate() {
            let value = plan.stats[index];
            if *name == "zoom" || *name == "pen" {
                parts.push(format!("{name} {value:.2}"));
            } else {
                parts.push(format!("{name} {:.0}", value.round()));
            }
        }
        if let Some(rounds) = plan.rounds {
            parts.push(format!("rounds {rounds}"));
        }
        parts.push(format!("price {}", plan.price));
        parts.join("  ")
    }

    pub fn stat_value_text(&self, index: usize) -> String {
        let value = self.plan().stats[index];
        if index == 10 || index == 11 {
            format!("{value:.2}")
        } else {
            format!("{:.0}", value.round())
        }
    }

    /// Pick a part for its slot, check fit/conflict, write `config.toml`, and
    /// only then update the live session. On any failure the old loadout stays.
    pub fn pick_item(&mut self, id: &str) -> Result<(), String> {
        let Some(item) = item_by_id(id) else {
            let why = format!("No part named `{id}`");
            self.notice = Some(why.clone());
            return Err(why);
        };
        if let Some(why) = self.item_blocked(id) {
            self.notice = Some(why.clone());
            return Err(why);
        }
        let Some(path) = self.config_path.clone() else {
            let why = "config.toml path is not available; cannot save".to_string();
            self.notice = Some(why.clone());
            return Err(why);
        };
        let mut candidate = self.config.items.clone();
        if config::is_stock_item(id) {
            candidate.remove(item.slot);
        } else {
            candidate.insert(item.slot.to_string(), id.to_string());
        }
        if let Err(why) = config::save_items_to_config(&path, &candidate) {
            self.notice = Some(why.clone());
            return Err(why);
        }
        self.config.items = candidate;
        self.notice = Some(format!(
            "Saved {} = {} to config.toml",
            item.slot, item.id
        ));
        Ok(())
    }

    pub fn handle_action(&mut self, action: EditorAction) -> ActionOutcome {
        match action {
            EditorAction::SelectSlot(index) => {
                self.select_slot(index);
                ActionOutcome::NoChange
            }
            EditorAction::PickItem(id) => {
                if self.pick_item(&id).is_ok() {
                    ActionOutcome::Changed
                } else {
                    ActionOutcome::NoChange
                }
            }
            EditorAction::Close => ActionOutcome::Close,
        }
    }

    /// Fit the current parts exactly like the runtime's model swap path.
    pub fn placements(&self) -> Vec<PartPlacement> {
        let Some(bounds) = self.gun.bounds.filter(|bounds| bounds.is_sane()) else {
            return Vec::new();
        };
        let (mut placements, _) = shape::place_parts(&bounds, &self.gun.nodes, &self.config.items);
        for placement in &mut placements {
            let resolved = model_key::resolve_attachment_recipe_choice(
                &placement.slot,
                &placement.item,
                &self.models,
                &self.table,
            );
            let Some(choice) = resolved else {
                continue;
            };
            let first = &choice.models[0];
            let mut pieces = Vec::with_capacity(choice.models.len());
            let mut missing = false;
            for model in &choice.models {
                match self.part_bounds.get(&model.key).copied() {
                    Some(part) if part.is_sane() => pieces.push(shape::RecipeModelBounds {
                        name: model.name.clone(),
                        key: model.key,
                        offset: model.offset,
                        rotation: model.rotation,
                        scale: model.scale,
                        tint: model.tint,
                        bounds: part,
                    }),
                    _ => {
                        missing = true;
                        break;
                    }
                }
            }
            if !missing && pieces.len() == choice.models.len() {
                match shape::fit_part_recipe_checked(placement, &bounds, &pieces) {
                    Ok(()) => {}
                    Err(_) => {
                        placement.model_name = Some(first.name.clone());
                        placement.model_key = Some(first.key);
                        placement.recipe.clear();
                        placement.fell_back = false;
                    }
                }
            } else {
                // Same safe single-model fallback as the runtime when a recipe
                // model box is not available from the host yet.
                let first_bounds = self.part_bounds.get(&first.key).copied();
                match first_bounds {
                    Some(part) if part.is_sane() => {
                        if shape::fit_part_model_checked(
                            placement,
                            &bounds,
                            &part,
                            first.name.clone(),
                            first.key,
                        )
                        .is_err()
                        {
                            placement.model_name = Some(first.name.clone());
                            placement.model_key = Some(first.key);
                            placement.recipe.clear();
                            placement.fell_back = false;
                        }
                    }
                    _ => {
                        placement.model_name = Some(first.name.clone());
                        placement.model_key = Some(first.key);
                        placement.recipe.clear();
                        placement.fell_back = false;
                    }
                }
            }
        }
        placements
    }

    pub fn preview_parts(&self) -> Vec<PreviewPart> {
        self.placements()
            .into_iter()
            .map(|placement| preview_part(&placement, &self.part_bounds))
            .collect()
    }

    /// Gun box plus every fitted part, so the whole gun and all parts stay
    /// inside the preview panel.
    pub fn preview_bounds(&self) -> Option<GunBounds> {
        let gun = self.gun.bounds.filter(|bounds| bounds.is_sane())?;
        let mut min = gun.min;
        let mut max = gun.max;
        for part in self.preview_parts() {
            for axis in 0..3 {
                let low = part.min[axis].min(gun.min[axis]);
                let high = part.max[axis].max(gun.max[axis]);
                if low.is_finite() && high.is_finite() {
                    min[axis] = min[axis].min(low);
                    max[axis] = max[axis].max(high);
                }
            }
        }
        Some(GunBounds { min, max })
    }

    /// Detail line for the selected slot: the real model binding or the code
    /// shape fallback, the same one the runtime logs.
    pub fn selected_detail(&self) -> String {
        let slot = self.selected_slot();
        let Some(id) = self.selected_item_id(slot) else {
            return "Stock (no part fitted)".to_string();
        };
        if config::is_stock_item(id) {
            return format!("{} · stock", pretty_item_name(id));
        }
        match model_key::resolve_attachment_recipe_choice(slot, id, &self.models, &self.table) {
            Some(choice) if choice.models.len() > 1 => {
                let first = &choice.models[0];
                format!(
                    "{} · game model {} 0x{:016X} (recipe {} models: {})",
                    pretty_item_name(id),
                    first.name,
                    first.key,
                    choice.models.len(),
                    choice
                        .models
                        .iter()
                        .map(|model| format!("{} 0x{:016X}", model.name, model.key))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
            Some(choice) => {
                let found = &choice.models[0];
                format!(
                    "{} · game model {} 0x{:016X}",
                    pretty_item_name(id),
                    found.name,
                    found.key
                )
            }
            None => {
                let kind = shape::shape_for_item(id, slot).kind;
                format!(
                    "{} · code shape {} (no game model)",
                    pretty_item_name(id),
                    kind.name()
                )
            }
        }
    }
}

fn preview_model_kind(name: &str, single_fallback: Option<ShapeKind>) -> ShapeKind {
    if let Some(kind) = single_fallback {
        return kind;
    }
    let lower = name.to_ascii_lowercase();
    if lower.contains("suppressor")
        || lower.contains("scope")
        || lower.contains("muzzle")
        || lower.contains("choke")
        || lower.contains("torch")
        || lower.contains("flashlight")
    {
        ShapeKind::Tube
    } else if lower.contains("grip") || lower.contains("vertgrip") || lower.contains("angledgrip") {
        ShapeKind::Stick
    } else if lower.contains("magpull") {
        ShapeKind::Ring
    } else {
        ShapeKind::Block
    }
}

fn preview_part(placement: &PartPlacement, part_bounds: &BTreeMap<u64, GunBounds>) -> PreviewPart {
    let model_box = placement
        .model_key
        .and_then(|key| part_bounds.get(&key).copied())
        .filter(|bounds| bounds.is_sane())
        .or_else(|| {
            placement
                .recipe
                .first()
                .map(|piece| piece.bounds)
                .filter(|bounds| bounds.is_sane())
        });
    let mut models = Vec::new();
    let single = placement.recipe.len() == 1;
    for piece in &placement.recipe {
        let bounds = shape::placed_model_bounds(placement, piece);
        if bounds.is_sane() {
            models.push(PreviewModel {
                name: piece.name.clone(),
                key: piece.key,
                kind: preview_model_kind(&piece.name, single.then_some(placement.kind)),
                offset: piece.offset,
                min: bounds.min,
                max: bounds.max,
                tint: piece.tint,
            });
        }
    }
    let (min, max) = if !models.is_empty() {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for model in &models {
            for axis in 0..3 {
                min[axis] = min[axis].min(model.min[axis]);
                max[axis] = max[axis].max(model.max[axis]);
            }
        }
        if min.iter().chain(max.iter()).all(|value| value.is_finite())
            && (0..3).all(|axis| max[axis] > min[axis])
        {
            (min, max)
        } else {
            (placement.min(), placement.max())
        }
    } else {
        match (placement.model_name.as_ref(), placement.model_key, model_box) {
            (Some(_), Some(_), Some(part)) => {
                let rotated = shape::rotated_bounds(&part, placement.rotation);
                let origin = [
                    placement.anchor[0] + placement.local_origin[0],
                    placement.anchor[1] + placement.local_origin[1],
                    placement.anchor[2] + placement.local_origin[2],
                ];
                let min = [
                    origin[0] + rotated.min[0] * placement.scale[0],
                    origin[1] + rotated.min[1] * placement.scale[1],
                    origin[2] + rotated.min[2] * placement.scale[2],
                ];
                let max = [
                    origin[0] + rotated.max[0] * placement.scale[0],
                    origin[1] + rotated.max[1] * placement.scale[1],
                    origin[2] + rotated.max[2] * placement.scale[2],
                ];
                if min.iter().chain(max.iter()).all(|value| value.is_finite())
                    && (0..3).all(|axis| max[axis] > min[axis])
                {
                    (min, max)
                } else {
                    (placement.min(), placement.max())
                }
            }
            _ => (placement.min(), placement.max()),
        }
    };
    PreviewPart {
        slot: placement.slot.clone(),
        item: placement.item.clone(),
        kind: placement.kind,
        model_name: placement.model_name.clone(),
        model_key: placement.model_key,
        model_bounds: model_box,
        anchor: placement.anchor,
        min,
        max,
        fell_back: placement.fell_back,
        models,
    }
}

pub fn default_item_id(slot: &str) -> Option<&'static str> {
    ITEMS
        .iter()
        .find(|item| item.slot == slot && config::is_stock_item(item.id))
        .map(|item| item.id)
}

pub fn pretty_slot(slot: &str) -> &'static str {
    SLOTS
        .iter()
        .position(|name| *name == slot)
        .map(|index| SLOT_LABELS[index])
        .unwrap_or("Slot")
}

pub fn pretty_item_name(id: &str) -> &'static str {
    match id {
        "muzzle.none" => "Bare muzzle",
        "muzzle.suppressor" => "Suppressor",
        "muzzle.oilcan" => "Oil-can suppressor",
        "muzzle.compensator" => "Compensator",
        "muzzle.brake" => "Muzzle brake",
        "muzzle.flashhider" => "Flash hider",
        "muzzle.choke" => "Shotgun choke",
        "barrel.none" => "Stock barrel",
        "barrel.long" => "Long barrel",
        "barrel.short" => "Short barrel",
        "barrel.heavy" => "Heavy barrel",
        "barrel.light" => "Light barrel",
        "barrel.match" => "Match barrel",
        "optic.irons" => "Iron sights",
        "optic.reddot" => "Red dot",
        "optic.holo" => "Holographic",
        "optic.prism2x" => "Prism 2x",
        "optic.scope4x" => "Scope 4x",
        "optic.scope8x" => "Scope 8x",
        "optic.thermal" => "Thermal scope",
        "optic.nightvision" => "Night vision",
        "optic.canted" => "Canted sight",
        "optic.micro" => "Micro sight",
        "underbarrel.none" => "None",
        "underbarrel.angled" => "Angled grip",
        "underbarrel.vertical" => "Vertical grip",
        "underbarrel.bipod" => "Bipod",
        "underbarrel.laser" => "Laser sight",
        "underbarrel.flashlight" => "Flashlight",
        "underbarrel.sling" => "Sling",
        "magazine.standard" => "Standard magazine",
        "magazine.extended" => "Extended magazine",
        "magazine.drum" => "Drum magazine",
        "magazine.quickdraw" => "Quickdraw magazine",
        "magazine.taped" => "Taped magazine",
        "magazine.belt" => "Belt magazine",
        "stock.standard" => "Standard stock",
        "stock.heavy" => "Heavy stock",
        "stock.light" => "Light stock",
        "stock.folding" => "Folding stock",
        "stock.riser" => "Riser stock",
        "stock.skeleton" => "Skeleton stock",
        "ammo.standard" => "Standard ammo",
        "ammo.ap" => "Armour piercing",
        "ammo.hollow" => "Hollow point",
        "ammo.tracer" => "Tracer rounds",
        "ammo.rubber" => "Rubber rounds",
        "ammo.subsonic" => "Subsonic ammo",
        "charm.brass-olive" => "Brass olive",
        "charm.spent-case" => "Spent case",
        "charm.paracord" => "Paracord wrap",
        "charm.dogtag" => "Dog tag",
        "charm.medal" => "Lucky medal",
        "charm.shell" => "Spare shell",
        "paint.olive" => "Olive paint",
        "paint.worn" => "Worn paint",
        "paint.ranger" => "Ranger green",
        "paint.desert" => "Desert tan",
        "paint.night" => "Night blue",
        "paint.rust" => "Rust patch",
        _ => "Part",
    }
}

pub fn short_field_name(field: &str) -> &'static str {
    match field {
        "damage" => "DMG",
        "rate" => "RATE",
        "recoil" => "REC",
        "spread" => "SPR",
        "range" => "RNG",
        "ads" => "ADS",
        "reload" => "RLD",
        "noise" => "NOISE",
        "capacity" => "CAP",
        "move" => "MOVE",
        "zoom" => "ZOOM",
        "pen" => "PEN",
        _ => "STAT",
    }
}

/// Short effect line for a picker card. Absolute zoom/pen fields show their
/// new value; the rest show the signed change.
pub fn item_effect_summary(item: &Item) -> String {
    if item.effect.is_empty() {
        return if config::is_stock_item(item.id) {
            "Stock part".to_string()
        } else {
            "Cosmetic · no stat change".to_string()
        };
    }
    let mut parts = Vec::new();
    for (field, value) in item.effect {
        let absolute = *field == "zoom" || *field == "pen";
        if absolute {
            parts.push(format!("{} {:.2}", short_field_name(field), value));
        } else if *value != 0.0 {
            parts.push(format!(
                "{} {}{:.0}",
                short_field_name(field),
                if *value > 0.0 { "+" } else { "" },
                value
            ));
        }
    }
    let shown: Vec<&str> = parts.iter().take(3).map(String::as_str).collect();
    if parts.len() > 3 {
        format!("{} +{}", shown.join(" · "), parts.len() - 3)
    } else {
        shown.join(" · ")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }

    pub fn inset(&self, by: f32) -> Self {
        Self::new(
            self.x + by,
            self.y + by,
            (self.w - by * 2.0).max(0.0),
            (self.h - by * 2.0).max(0.0),
        )
    }
}

/// Screen rectangles shared by the painter and by hit testing. Everything is
/// laid out around the centre preview: four slot cards on the left, five on
/// the right, the stat strip under the gun and the part picker at the bottom.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorLayout {
    pub width: f32,
    pub height: f32,
    pub header: Rect,
    pub close: Rect,
    pub preview: Rect,
    pub stats: Rect,
    pub price: Rect,
    pub items_panel: Rect,
    pub slot_cards: Vec<(usize, Rect)>,
    pub item_cards: Vec<(String, Rect)>,
}

impl EditorLayout {
    pub fn compute(width: f32, height: f32, session: &EditorSession) -> Self {
        let width = width.max(760.0);
        let height = height.max(600.0);
        let margin = 18.0f32;
        let header = Rect::new(margin, margin, width - margin * 2.0, 42.0);
        let close = Rect::new(header.right() - 76.0, header.y + 7.0, 68.0, 28.0);
        let items_h = (height * 0.19).clamp(132.0, 162.0);
        let items_panel = Rect::new(
            margin,
            height - margin - items_h,
            width - margin * 2.0,
            items_h,
        );
        let stats_h = 72.0;
        let stats = Rect::new(
            margin,
            items_panel.y - 8.0 - stats_h,
            width - margin * 2.0,
            stats_h,
        );
        let price = Rect::new(stats.right() - 154.0, stats.y + 8.0, 144.0, stats.h - 16.0);
        let main_y = header.bottom() + 8.0;
        let main_h = (stats.y - 8.0 - main_y).max(240.0);
        let col_w = (width * 0.195).clamp(178.0, 238.0);
        let left_x = margin;
        let right_x = width - margin - col_w;
        let preview_x = left_x + col_w + 12.0;
        let preview = Rect::new(
            preview_x,
            main_y,
            (right_x - 12.0 - preview_x).max(260.0),
            main_h,
        );
        let card_h = 50.0;
        let gap = 8.0;
        let mut slot_cards = Vec::new();
        for index in 0..4 {
            slot_cards.push((
                index,
                Rect::new(
                    left_x,
                    main_y + 6.0 + index as f32 * (card_h + gap),
                    col_w,
                    card_h,
                ),
            ));
        }
        for index in 4..9 {
            slot_cards.push((
                index,
                Rect::new(
                    right_x,
                    main_y + 6.0 + (index - 4) as f32 * (card_h + gap),
                    col_w,
                    card_h,
                ),
            ));
        }
        let pad = 10.0f32;
        let grid_top = items_panel.y + 34.0;
        let grid_h = (items_panel.h - 34.0 - pad).max(60.0);
        let gap_x = 8.0f32;
        let gap_y = 8.0f32;
        let columns = 5usize;
        let card_w = (items_panel.w - pad * 2.0 - gap_x * (columns as f32 - 1.0)) / columns as f32;
        let rows = 2.0f32;
        let card_h = ((grid_h - gap_y * (rows - 1.0)) / rows).max(28.0);
        let slot = session.selected_slot();
        let mut item_cards = Vec::new();
        for (position, item) in session.slot_items(slot).into_iter().enumerate() {
            let col = position % columns;
            let row = position / columns;
            if row >= 2 {
                break;
            }
            let rect = Rect::new(
                items_panel.x + pad + col as f32 * (card_w + gap_x),
                grid_top + row as f32 * (card_h + gap_y),
                card_w,
                card_h,
            );
            item_cards.push((item.id.to_string(), rect));
        }
        Self {
            width,
            height,
            header,
            close,
            preview,
            stats,
            price,
            items_panel,
            slot_cards,
            item_cards,
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<EditorAction> {
        if self.close.contains(x, y) {
            return Some(EditorAction::Close);
        }
        for (slot, rect) in &self.slot_cards {
            if rect.contains(x, y) {
                return Some(EditorAction::SelectSlot(*slot));
            }
        }
        for (id, rect) in &self.item_cards {
            if rect.contains(x, y) {
                return Some(EditorAction::PickItem(id.clone()));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_keeps_the_gun_in_the_centre_and_slots_around_it() {
        let config = config::parse_config(
            "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
        )
        .unwrap();
        let gun = EditorGun::new(
            "rifle",
            "Test rifle",
            None,
            None,
            PreviewSource::Missing,
            None,
        );
        let session = EditorSession::new(
            config,
            None,
            gun,
            model_key::game_model_catalog(),
            BTreeMap::new(),
            BTreeMap::new(),
        );
        let layout = EditorLayout::compute(1200.0, 820.0, &session);
        assert!(layout.preview.x > layout.slot_cards[0].1.right());
        assert!(layout.preview.right() < layout.slot_cards[4].1.x);
        assert_eq!(layout.slot_cards.len(), 9);
        let slot = layout.slot_cards[0].1;
        assert_eq!(
            layout.hit_test(slot.x + 2.0, slot.y + 2.0),
            Some(EditorAction::SelectSlot(0))
        );
        let item = &layout.item_cards[0].1;
        assert_eq!(
            layout.hit_test(item.x + 2.0, item.y + 2.0),
            Some(EditorAction::PickItem(
                layout.item_cards[0].0.clone()
            ))
        );
        assert_eq!(
            layout.hit_test(layout.close.x + 1.0, layout.close.y + 1.0),
            Some(EditorAction::Close)
        );
    }
}
