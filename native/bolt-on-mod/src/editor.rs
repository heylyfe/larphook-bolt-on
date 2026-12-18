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
use crate::config::{self, item_by_id, plan_with_effects, LoadoutConfig, Plan};
use crate::glb::{AttachmentNode, GunModel};
use crate::model_key::{self, NamedModel};
use crate::photo;
pub use crate::photo::{PhotoBackground, PhotoLayout, PhotoState, PHOTO_KEY_HINTS};
use crate::photo::{PHOTO_PAN_STEP, PHOTO_ZOOM_STEP};
use crate::shape::{self, GunBounds, PartPlacement, ShapeKind};
use crate::stats;
use crate::user_settings::Extras;
use crate::weapon::STAT_NAMES;

pub const WINDOW_TITLE: &str = "Bolt-On attachments";
pub const KEY_HINTS: &str =
    "Up/Down: slot  ·  Left/Right: part  ·  Enter: stage  ·  Backspace: remove  ·  C: compare  ·  P: photo  ·  L: card  ·  Esc: close";
pub const COMPARE_KEY_HINTS: &str =
    "C: back to editor  ·  Click a source on each side  ·  Esc: back";

/// Short editor header status for `settings.ini` state.
pub fn settings_status_line(mod_enabled: bool, gun_allowed: bool) -> String {
    let mod_text = if mod_enabled {
        "Mod ON (F8 off)"
    } else {
        "Mod OFF (F8 on)"
    };
    let gun_text = if gun_allowed {
        "gun allowed"
    } else {
        "gun blocked by settings.ini"
    };
    format!("{mod_text}  ·  {gun_text}")
}
pub const NO_BOX_NOTE: &str = "No model box yet: marker in slot place";
pub const WINDOW_PREFERRED_WIDTH: i32 = 1200;
pub const WINDOW_PREFERRED_HEIGHT: i32 = 680;
pub const SLOT_LABELS: [&str; 14] = [
    "Muzzle",
    "Barrel",
    "Optic",
    "Underbarrel",
    "Laser",
    "Magazine",
    "Stock",
    "Ammo",
    "Charm",
    "Paint",
    "Bipod",
    "Bayonet",
    "Flashlight",
    "Launcher",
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
    /// Exact class id from `config.toml` `[guns]` when the held gun matched.
    pub class: Option<String>,
    /// Exact supported slot names from `[gun_slots]` when the gun matched.
    /// `None` falls back to the broad family slot rule.
    pub supported_slots: Option<Vec<String>>,
    /// False only when no held gun and no last-known gun are available.
    pub detected: bool,
    /// True when this is the last-known gun fallback after no gun is held.
    pub last_known: bool,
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
            class: None,
            supported_slots: None,
            detected: true,
            last_known: false,
        }
    }

    /// Attach the matched `[guns]` class and exact slot list.
    pub fn with_gun_class(
        mut self,
        class: Option<String>,
        supported_slots: Option<Vec<String>>,
    ) -> Self {
        self.class = class;
        self.supported_slots = supported_slots;
        self
    }

    /// Mark whether this is a live held gun, a last-known fallback, or no gun.
    pub fn with_detection(mut self, detected: bool, last_known: bool) -> Self {
        self.detected = detected;
        self.last_known = last_known;
        self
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
    pub box_missing: bool,
    pub models: Vec<PreviewModel>,
}

impl PreviewPart {
    pub fn uses_game_model(&self) -> bool {
        self.model_name.is_some() && self.model_key.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorKey {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Backspace,
    Compare,
    Photo,
    Card,
    Save,
    Background,
    ZoomIn,
    ZoomOut,
    Escape,
}

impl EditorKey {
    /// True for keys that should repeat while held: navigation and photo
    /// pan/zoom. Toggles, saves, staging and Escape run once per press.
    pub fn repeats_when_held(self) -> bool {
        matches!(
            self,
            EditorKey::Up
                | EditorKey::Down
                | EditorKey::Left
                | EditorKey::Right
                | EditorKey::ZoomIn
                | EditorKey::ZoomOut
        )
    }
}

/// One side of the side-by-side compare view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareSource {
    Stock,
    Current,
    LastCompared,
}

impl CompareSource {
    pub const ALL: [CompareSource; 3] = [
        CompareSource::Stock,
        CompareSource::Current,
        CompareSource::LastCompared,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CompareSource::Stock => "Stock",
            CompareSource::Current => "Current build",
            CompareSource::LastCompared => "Last compared",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareSide {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorAction {
    SelectSlot(usize),
    PickItem(String),
    CompareToggle,
    PhotoToggle,
    SaveLoadoutCard,
    CompareSource(CompareSide, CompareSource),
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionOutcome {
    NoChange,
    Changed,
    Close,
}

/// Runtime settings and loadout pushed into an open editor on F3 reload or a
/// loadout change. Navigation, compare and photo state stay with the session.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorReload {
    pub config: LoadoutConfig,
    pub keys: config::EditorKeys,
    pub part_effects: stats::PartEffects,
    pub extras: Extras,
    pub mod_enabled: bool,
    pub gun_allowed: bool,
    pub only_listed: bool,
    pub table: BTreeMap<String, String>,
}

/// Scale a pixel size for a Win32 DPI value, keeping 96 DPI unchanged.
pub fn scale_for_dpi(px: i32, dpi: u32) -> i32 {
    if px <= 0 {
        return px;
    }
    let dpi = dpi.max(96) as i64;
    ((px as i64 * dpi + 48) / 96) as i32
}

#[derive(Clone, Debug)]
pub struct EditorSession {
    pub keys: config::EditorKeys,
    pub config_path: Option<PathBuf>,
    pub config: LoadoutConfig,
    pub part_effects: stats::PartEffects,
    pub settings_path: Option<PathBuf>,
    pub gun: EditorGun,
    pub models: Vec<NamedModel>,
    pub table: BTreeMap<String, String>,
    pub part_bounds: BTreeMap<u64, GunBounds>,
    pub selected_slot: usize,
    pub focused_part: usize,
    pub notice: Option<String>,
    pub mod_enabled: bool,
    pub gun_allowed: bool,
    pub only_listed: bool,
    pub extras: Extras,
    pub compare_open: bool,
    pub compare_left: CompareSource,
    pub compare_right: CompareSource,
    pub last_compared: Option<BTreeMap<String, String>>,
    pub photo: PhotoState,
    pub screenshot_dir: Option<PathBuf>,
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
            keys: config::EditorKeys::default(),
            config_path,
            config,
            part_effects: stats::PartEffects::default(),
            settings_path: None,
            gun,
            models,
            table,
            part_bounds,
            selected_slot: 0,
            focused_part: 0,
            notice: None,
            mod_enabled: true,
            gun_allowed: true,
            only_listed: false,
            extras: Extras::default(),
            compare_open: false,
            compare_left: CompareSource::Stock,
            compare_right: CompareSource::Current,
            last_compared: None,
            photo: PhotoState::default(),
            screenshot_dir: None,
        }
    }

    pub fn status_line(&self) -> String {
        settings_status_line(self.mod_enabled, self.gun_allowed)
    }

    /// Apply a runtime reload (F3, F9 or a set change) while the editor stays
    /// open. The selected slot, focused part, compare snapshot and photo view
    /// are kept; disabled extras still close photo mode cleanly.
    pub fn apply_reload(&mut self, reload: EditorReload) -> bool {
        let mut config = reload.config;
        config
            .items
            .retain(|_, id| !config::is_stock_item(id) && item_by_id(id).is_some());
        let changed = self.config != config
            || self.keys != reload.keys
            || self.part_effects != reload.part_effects
            || self.extras != reload.extras
            || self.mod_enabled != reload.mod_enabled
            || self.gun_allowed != reload.gun_allowed
            || self.only_listed != reload.only_listed
            || self.table != reload.table;
        self.config = config;
        self.keys = reload.keys;
        self.part_effects = reload.part_effects;
        self.mod_enabled = reload.mod_enabled;
        self.gun_allowed = reload.gun_allowed;
        self.only_listed = reload.only_listed;
        self.table = reload.table;
        self.apply_extras(reload.extras);
        let count = self.slot_items(self.selected_slot()).len();
        if count == 0 {
            self.focused_part = 0;
        } else if self.focused_part >= count {
            self.focused_part = count - 1;
        }
        changed
    }

    /// Refresh the held gun while the editor stays open, keeping the current
    /// slot and panel state. Fit rules and preview follow the new gun at once.
    pub fn apply_gun(&mut self, gun: EditorGun, gun_allowed: bool) {
        if self.gun == gun && self.gun_allowed == gun_allowed {
            return;
        }
        self.gun = gun;
        self.gun_allowed = gun_allowed;
        let slot = self.selected_slot;
        self.select_slot(slot);
        if self.photo.open {
            self.photo.reset_framing();
        }
    }

    /// Whether the held gun (or last-known fallback) supports this slot.
    pub fn gun_supports_slot(&self, slot: &str) -> bool {
        if !self.gun.detected {
            return false;
        }
        config::slot_fits_gun(slot, &self.gun.family, self.gun.supported_slots.as_deref())
    }

    /// Short gun label for fit messages.
    pub fn gun_fit_label(&self) -> String {
        if !self.gun.detected {
            return "No gun detected".to_string();
        }
        if let Some(class) = self.gun.class.as_deref() {
            return class.to_string();
        }
        if self.gun.family.trim().is_empty() {
            "this gun".to_string()
        } else {
            self.gun.family.clone()
        }
    }

    /// Keep only items that fit the held gun and pass the gun allow switch.
    pub fn fit_items(&self, items: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        if !self.gun.detected || !self.gun_allowed {
            return BTreeMap::new();
        }
        config::filter_for_gun(items, &self.gun.family, self.gun.supported_slots.as_deref()).0
    }

    /// Current build with every non-fitting selection ignored.
    pub fn fitted_items(&self) -> BTreeMap<String, String> {
        self.fit_items(&self.config.items)
    }

    /// Apply `[extras]` switches live. Turning photo mode off closes photo mode
    /// cleanly so the editor never stays in a half state.
    pub fn apply_extras(&mut self, extras: Extras) {
        let had_card = self.extras.loadout_card;
        self.extras = extras;
        if !self.extras.photo_mode {
            self.close_photo();
        }
        let clear_notice = self.notice.as_deref().is_some_and(|notice| {
            let lower = notice.to_ascii_lowercase();
            had_card && !extras.loadout_card && lower.contains("loadout card")
        });
        if clear_notice {
            self.notice = None;
        }
    }

    /// On-screen key hints with disabled extras left out.
    pub fn key_hints(&self) -> String {
        let mut text =
            "Up/Down: slot  ·  Left/Right: part  ·  Enter: stage  ·  Backspace: remove"
                .to_string();
        text.push_str("  ·  C: compare");
        if self.extras.photo_mode {
            text.push_str("  ·  P: photo");
        }
        if self.extras.loadout_card {
            text.push_str("  ·  L: card");
        }
        text.push_str("  ·  Esc: close");
        text
    }

    pub fn selected_slot(&self) -> &'static str {
        SLOTS[self.selected_slot.min(SLOTS.len() - 1)]
    }

    pub fn select_slot(&mut self, index: usize) -> bool {
        if index < SLOTS.len() {
            self.selected_slot = index;
            let slot = SLOTS[index];
            let current = self.selected_item_id(slot).map(str::to_string);
            let count = ITEMS.iter().filter(|item| item.slot == slot).count();
            self.focused_part = current
                .and_then(|id| {
                    ITEMS
                        .iter()
                        .filter(|item| item.slot == slot)
                        .position(|item| item.id == id)
                })
                .unwrap_or(0)
                .min(count.saturating_sub(1));
            true
        } else {
            false
        }
    }

    pub fn focused_index(&self) -> usize {
        let slot = self.selected_slot();
        let count = ITEMS.iter().filter(|item| item.slot == slot).count();
        if count == 0 {
            0
        } else {
            self.focused_part.min(count - 1)
        }
    }

    pub fn focused_item(&self) -> Option<&'static Item> {
        let slot = self.selected_slot();
        ITEMS
            .iter()
            .filter(|item| item.slot == slot)
            .nth(self.focused_index())
    }

    pub fn focused_item_id(&self) -> Option<&'static str> {
        self.focused_item().map(|item| item.id)
    }

    pub fn item_focused(&self, id: &str) -> bool {
        self.focused_item_id() == Some(id)
    }

    pub fn move_slot(&mut self, delta: i32) -> bool {
        let count = SLOTS.len() as i32;
        let next = (self.selected_slot as i32 + delta).rem_euclid(count) as usize;
        self.select_slot(next)
    }

    pub fn move_part(&mut self, delta: i32) -> bool {
        let slot = self.selected_slot();
        let items: Vec<&'static Item> = ITEMS.iter().filter(|item| item.slot == slot).collect();
        if items.is_empty() {
            return false;
        }
        let mut next = self.focused_index();
        for _ in 0..items.len() {
            next = (next as i32 + delta).rem_euclid(items.len() as i32) as usize;
            if self.item_blocked(items[next].id).is_none() {
                self.focused_part = next;
                return true;
            }
        }
        false
    }

    /// Stage the part under the keyboard cursor, saving config.toml.
    pub fn stage_focused(&mut self) -> Result<(), String> {
        let Some(id) = self.focused_item().map(|item| item.id.to_string()) else {
            let why = "No part in this slot".to_string();
            self.notice = Some(why.clone());
            return Err(why);
        };
        self.pick_item(&id)
    }

    /// Remove the chosen slot's part, saving config.toml. Returns true when
    /// the config changed; stock slots stay stock without a write.
    pub fn remove_selected_slot(&mut self) -> Result<bool, String> {
        let slot = self.selected_slot().to_string();
        let Some(path) = self.config_path.clone() else {
            let why = "config.toml path is not available; cannot save".to_string();
            self.notice = Some(why.clone());
            return Err(why);
        };
        if let Some(path) = &self.config_path {
            if let Ok(text) = std::fs::read_to_string(path) {
                if let Ok(parsed) = config::parse_config(&text) {
                    self.config = parsed;
                }
            }
        }
        if let Some(why) = self.slot_blocked_reason(&slot) {
            self.notice = Some(why.clone());
            return Err(why);
        }
        let mut candidate = self.config.items.clone();
        let removed = candidate.remove(&slot);
        if removed.is_none() {
            self.notice = Some(format!("{} is already stock", pretty_slot(&slot)));
            self.focused_part = 0;
            return Ok(false);
        }
        if let Err(why) = config::save_items_to_config(&path, &candidate) {
            self.notice = Some(why.clone());
            return Err(why);
        }
        self.config.items = candidate;
        self.notice = Some(format!("Removed {slot} from config.toml"));
        self.focused_part = 0;
        Ok(true)
    }

    /// Handle one key event. A held key sends repeated key-down messages;
    /// only navigation and photo pan/zoom act on repeats.
    pub fn handle_key_event(&mut self, key: EditorKey, repeat: bool) -> ActionOutcome {
        if repeat && !key.repeats_when_held() {
            return ActionOutcome::NoChange;
        }
        self.handle_key(key)
    }

    pub fn handle_key(&mut self, key: EditorKey) -> ActionOutcome {
        if !self.extras.photo_mode && self.photo.open {
            self.close_photo();
        }
        if self.compare_open {
            return match key {
                EditorKey::Compare | EditorKey::Escape => {
                    self.close_compare();
                    ActionOutcome::NoChange
                }
                _ => ActionOutcome::NoChange,
            };
        }
        if self.photo.open && self.extras.photo_mode {
            return match key {
                EditorKey::Up => {
                    self.photo.pan_by(0.0, -PHOTO_PAN_STEP);
                    ActionOutcome::NoChange
                }
                EditorKey::Down => {
                    self.photo.pan_by(0.0, PHOTO_PAN_STEP);
                    ActionOutcome::NoChange
                }
                EditorKey::Left => {
                    self.photo.pan_by(-PHOTO_PAN_STEP, 0.0);
                    ActionOutcome::NoChange
                }
                EditorKey::Right => {
                    self.photo.pan_by(PHOTO_PAN_STEP, 0.0);
                    ActionOutcome::NoChange
                }
                EditorKey::ZoomIn => {
                    self.photo.zoom_by(PHOTO_ZOOM_STEP);
                    ActionOutcome::NoChange
                }
                EditorKey::ZoomOut => {
                    self.photo.zoom_by(1.0 / PHOTO_ZOOM_STEP);
                    ActionOutcome::NoChange
                }
                EditorKey::Background => {
                    self.photo.cycle_background();
                    ActionOutcome::NoChange
                }
                EditorKey::Enter | EditorKey::Save => {
                    let _ = self.save_photo();
                    ActionOutcome::NoChange
                }
                EditorKey::Escape | EditorKey::Photo => {
                    self.close_photo();
                    ActionOutcome::NoChange
                }
                EditorKey::Backspace | EditorKey::Compare | EditorKey::Card => {
                    ActionOutcome::NoChange
                }
            };
        }
        match key {
            EditorKey::Up => {
                self.move_slot(-1);
                ActionOutcome::NoChange
            }
            EditorKey::Down => {
                self.move_slot(1);
                ActionOutcome::NoChange
            }
            EditorKey::Left => {
                self.move_part(-1);
                ActionOutcome::NoChange
            }
            EditorKey::Right => {
                self.move_part(1);
                ActionOutcome::NoChange
            }
            EditorKey::Enter => match self.stage_focused() {
                Ok(()) => ActionOutcome::Changed,
                Err(_) => ActionOutcome::NoChange,
            },
            EditorKey::Backspace => match self.remove_selected_slot() {
                Ok(true) => ActionOutcome::Changed,
                Ok(false) | Err(_) => ActionOutcome::NoChange,
            },
            EditorKey::Compare => {
                self.toggle_compare();
                ActionOutcome::NoChange
            }
            EditorKey::Photo => {
                if self.extras.photo_mode {
                    self.open_photo();
                }
                ActionOutcome::NoChange
            }
            EditorKey::Card => {
                if self.extras.loadout_card {
                    let _ = self.save_loadout_card();
                }
                ActionOutcome::NoChange
            }
            EditorKey::Save | EditorKey::Background | EditorKey::ZoomIn | EditorKey::ZoomOut => {
                ActionOutcome::NoChange
            }
            EditorKey::Escape => {
                if self.compare_open {
                    self.close_compare();
                    ActionOutcome::NoChange
                } else {
                    ActionOutcome::Close
                }
            }
        }
    }

    /// Map a Win32 virtual-key code to an editor action using the configured
    /// editor keys. Numpad plus/minus stay as zoom aliases for the default
    /// `+`/`-` bindings.
    pub fn editor_key_for_vk(vk: u32, keys: &config::EditorKeys) -> Option<EditorKey> {
        if vk == keys.up {
            Some(EditorKey::Up)
        } else if vk == keys.down {
            Some(EditorKey::Down)
        } else if vk == keys.left {
            Some(EditorKey::Left)
        } else if vk == keys.right {
            Some(EditorKey::Right)
        } else if vk == keys.stage {
            Some(EditorKey::Enter)
        } else if vk == keys.remove {
            Some(EditorKey::Backspace)
        } else if vk == keys.compare {
            Some(EditorKey::Compare)
        } else if vk == keys.photo {
            Some(EditorKey::Photo)
        } else if vk == keys.card {
            Some(EditorKey::Card)
        } else if vk == keys.background {
            Some(EditorKey::Background)
        } else if vk == keys.save {
            Some(EditorKey::Save)
        } else if vk == keys.escape {
            Some(EditorKey::Escape)
        } else if vk == keys.zoom_in || (vk == 0x6B && keys.zoom_in == 0xBB) {
            Some(EditorKey::ZoomIn)
        } else if vk == keys.zoom_out || (vk == 0x6D && keys.zoom_out == 0xBD) {
            Some(EditorKey::ZoomOut)
        } else {
            None
        }
    }

    /// Number/slot shortcuts: 1 to 9 select slots 0 to 8, and 0 selects slot
    /// 9 (Paint).
    pub fn slot_shortcut_for_vk(vk: u32) -> Option<usize> {
        match vk {
            0x30 => Some(9),
            0x31..=0x39 => Some((vk - 0x31) as usize),
            _ => None,
        }
    }

    /// Open the side-by-side compare view. The first open remembers the
    /// current build as the last compared build; later opens keep the build
    /// saved when compare was last closed, so the previous build can be
    /// compared with the new one.
    pub fn open_compare(&mut self) {
        if self.compare_open {
            return;
        }
        self.compare_open = true;
        if self.last_compared.is_none() {
            self.last_compared = Some(self.config.items.clone());
        }
        self.compare_left = CompareSource::Stock;
        self.compare_right = CompareSource::Current;
    }

    pub fn close_compare(&mut self) {
        if !self.compare_open {
            return;
        }
        self.compare_open = false;
        self.last_compared = Some(self.config.items.clone());
    }

    pub fn toggle_compare(&mut self) -> bool {
        if self.compare_open {
            self.close_compare();
            false
        } else {
            self.open_compare();
            true
        }
    }

    /// Open photo mode on the current build. Compare closes first so photo
    /// mode always starts from the normal editor view.
    pub fn open_photo(&mut self) -> bool {
        if !self.extras.photo_mode || self.photo.open {
            return false;
        }
        if self.compare_open {
            self.close_compare();
        }
        self.photo.open = true;
        self.photo.reset_framing();
        self.photo.notice = None;
        true
    }

    pub fn close_photo(&mut self) -> bool {
        if !self.photo.open {
            return false;
        }
        self.photo.open = false;
        self.photo.notice = None;
        true
    }

    pub fn toggle_photo(&mut self) -> bool {
        if self.photo.open {
            self.close_photo();
            false
        } else {
            self.open_photo();
            true
        }
    }

    pub fn photo_projection(&self, rect: Rect) -> Option<PreviewProjection> {
        let view = self.preview_bounds()?;
        Some(photo::photo_projection(view, rect, &self.photo))
    }

    pub fn save_photo(&mut self) -> Result<PathBuf, String> {
        if !self.extras.photo_mode {
            return Err("photo mode is off in settings.ini [extras]".to_string());
        }
        photo::save_photo(self)
    }

    pub fn save_loadout_card(&mut self) -> Result<PathBuf, String> {
        if !self.extras.loadout_card {
            return Err("loadout card is off in settings.ini [extras]".to_string());
        }
        crate::card::save_loadout_card(self)
    }

    pub fn set_compare_source(&mut self, side: CompareSide, source: CompareSource) {
        match side {
            CompareSide::Left => self.compare_left = source,
            CompareSide::Right => self.compare_right = source,
        }
    }

    /// The item map for one compare source. Stock is empty (no parts);
    /// last compared falls back to the current build before the first close.
    /// Non-fitting selections are skipped for the current held gun.
    pub fn compare_items(&self, source: CompareSource) -> BTreeMap<String, String> {
        let raw = match source {
            CompareSource::Stock => None,
            CompareSource::Current => Some(&self.config.items),
            CompareSource::LastCompared => Some(
                self.last_compared.as_ref().unwrap_or(&self.config.items),
            ),
        };
        raw.map(|items| self.fit_items(items)).unwrap_or_default()
    }

    /// Real game-stat rows for both compare sides, in the same order and with
    /// the same calculation as the editor stats panel.
    pub fn compare_stat_rows(
        &self,
        left: CompareSource,
        right: CompareSource,
    ) -> [CompareStatRow; 5] {
        let left_stats = self.stats_for_items(&self.compare_items(left));
        let right_stats = self.stats_for_items(&self.compare_items(right));
        [
            CompareStatRow::bar("Damage", left_stats.damage, right_stats.damage),
            CompareStatRow::bar("Accuracy", left_stats.accuracy, right_stats.accuracy),
            CompareStatRow::bar("Handling", left_stats.handling, right_stats.handling),
            CompareStatRow::bar("Range", left_stats.range, right_stats.range),
            CompareStatRow::raw(
                "Raw damage",
                left_stats.raw_damage,
                right_stats.raw_damage,
            ),
        ]
    }

    /// Fitted part names per slot for one compare side. Stock slots read
    /// "Stock" so both sides show every slot in the same order.
    pub fn compare_slot_names(&self, source: CompareSource) -> Vec<(&'static str, String)> {
        let items = self.compare_items(source);
        SLOTS
            .iter()
            .map(|slot| {
                let name = match items.get(*slot) {
                    Some(id) if !config::is_stock_item(id) => pretty_item_name(id).to_string(),
                    _ => "Stock".to_string(),
                };
                (*slot, name)
            })
            .collect()
    }

    pub fn select_slot_name(&mut self, slot: &str) -> bool {
        match config::slot_index(slot) {
            Some(index) => self.select_slot(index),
            None => false,
        }
    }

    pub fn selected_item_id(&self, slot: &str) -> Option<&str> {
        match self.config.items.get(slot) {
            Some(id) if self.gun.detected && self.gun_allowed && self.gun_supports_slot(slot) => {
                Some(id.as_str())
            }
            _ => default_item_id(slot),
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

    /// Why a slot cannot be changed for the held gun and config.toml, if it
    /// cannot. The same rule drives part grey-out, stage and remove.
    pub fn slot_blocked_reason(&self, slot: &str) -> Option<String> {
        if !self.gun.detected {
            return Some("No gun detected".to_string());
        }
        if !self.gun_allowed {
            return Some("Gun turned off in settings.ini".to_string());
        }
        if !self.gun_supports_slot(slot) {
            let label = self.gun_fit_label();
            return Some(if self.gun.class.is_some() {
                format!("Does not fit this gun ({label})")
            } else {
                format!("Does not fit {label}")
            });
        }
        if !config::family_allows(slot, &self.config.family) {
            return Some(format!(
                "Does not fit config family ({})",
                self.config.family
            ));
        }
        None
    }

    /// Why a part cannot be picked for the held gun and loadout, if it cannot.
    /// Stock parts and valid parts return `None` when the slot fits both the
    /// held gun and the config.toml family.
    pub fn item_blocked(&self, id: &str) -> Option<String> {
        let item = item_by_id(id)?;
        if let Some(why) = self.slot_blocked_reason(item.slot) {
            return Some(why);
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

    /// Current plan with `settings.ini` part tuning applied. Non-fitting
    /// selections are ignored, so price, rounds and bars match what fits.
    pub fn plan(&self) -> Plan {
        let mut config = self.config.clone();
        config.items = self.fitted_items();
        plan_with_effects(&config, &self.part_effects).unwrap_or(Plan {
            stats: {
                let mut stats = [100.0f32; 12];
                stats[10] = 1.0;
                stats[11] = 1.0;
                stats
            },
            price: 0,
            rounds: None,
            game_effect: stats::GameEffect::ZERO,
        })
    }

    /// One row of the game-stat panel: label, stock-plus-fitted value, preview
    /// value with the part under the cursor or mouse applied, and bar maximum
    /// (0 means no bar, used for raw damage).
    pub fn stat_rows(&self, preview_item: Option<&str>) -> [EditorStatRow; 5] {
        let (current, preview) = self.stat_values(preview_item);
        [
            EditorStatRow::bar("Damage", current.damage, preview.damage),
            EditorStatRow::bar("Accuracy", current.accuracy, preview.accuracy),
            EditorStatRow::bar("Handling", current.handling, preview.handling),
            EditorStatRow::bar("Range", current.range, preview.range),
            EditorStatRow::raw("Raw damage", current.raw_damage, preview.raw_damage),
        ]
    }

    /// Current fitted game stats and the preview after applying one fitting
    /// part id. A blocked or non-fitting preview changes nothing.
    pub fn stat_values(&self, preview_item: Option<&str>) -> (crate::weapon::GameStats, crate::weapon::GameStats) {
        let current = self.stats_for_items(&self.config.items);
        let preview = match preview_item {
            Some(id) if self.item_blocked(id).is_none() => {
                let mut items = self.fitted_items();
                if let Some(item) = item_by_id(id) {
                    if config::is_stock_item(id) {
                        items.remove(item.slot);
                    } else {
                        items.insert(item.slot.to_string(), id.to_string());
                    }
                }
                self.stats_for_items(&items)
            }
            _ => current,
        };
        (current, preview)
    }

    fn stats_for_items(&self, items: &BTreeMap<String, String>) -> crate::weapon::GameStats {
        let stock = stats::stock_for_name(&self.gun.name, &self.gun.family);
        let fitted = self.fit_items(items);
        stats::apply_effect(
            stock,
            stats::effects_for_items_with(&fitted, &self.part_effects),
        )
    }

    /// Tuned picker-card effect line for this session's `[part_effects]` table.
    pub fn item_effect_summary(&self, item: &Item) -> String {
        item_effect_summary_with(item, &self.part_effects)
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
        // The window can stay open while F3 reloads config.toml; refresh the
        // items and family before checking conflicts so a save never drops
        // changes made outside the editor.
        if let Some(path) = &self.config_path {
            if let Ok(text) = std::fs::read_to_string(path) {
                if let Ok(parsed) = config::parse_config(&text) {
                    self.config = parsed;
                }
            }
        }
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
        self.notice = Some(format!("Saved {} = {} to config.toml", item.slot, item.id));
        self.focused_part = self
            .slot_items(item.slot)
            .iter()
            .position(|candidate| candidate.id == item.id)
            .unwrap_or(0);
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
            EditorAction::CompareToggle => {
                self.toggle_compare();
                ActionOutcome::NoChange
            }
            EditorAction::PhotoToggle => {
                if self.extras.photo_mode {
                    self.toggle_photo();
                }
                ActionOutcome::NoChange
            }
            EditorAction::SaveLoadoutCard => {
                if self.extras.loadout_card {
                    let _ = self.save_loadout_card();
                }
                ActionOutcome::NoChange
            }
            EditorAction::CompareSource(side, source) => {
                self.set_compare_source(side, source);
                ActionOutcome::NoChange
            }
            EditorAction::Close => ActionOutcome::Close,
        }
    }

    /// Fit the current parts exactly like the runtime's model swap path.
    pub fn placements(&self) -> Vec<PartPlacement> {
        self.placements_for_items(&self.config.items)
    }

    /// Fit an arbitrary item map with the same runtime model swap path,
    /// skipping selections that do not fit the held gun.
    pub fn placements_for_items(&self, items: &BTreeMap<String, String>) -> Vec<PartPlacement> {
        let Some(bounds) = self.gun.bounds.filter(|bounds| bounds.is_sane()) else {
            return Vec::new();
        };
        let items = self.fit_items(items);
        let (mut placements, _) = shape::place_parts(&bounds, &self.gun.nodes, &items);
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
        self.preview_parts_for_items(&self.config.items)
    }

    pub fn preview_parts_for_items(&self, items: &BTreeMap<String, String>) -> Vec<PreviewPart> {
        self.placements_for_items(items)
            .into_iter()
            .map(|placement| preview_part(&placement, &self.part_bounds))
            .collect()
    }

    pub fn compare_preview_parts(&self, source: CompareSource) -> Vec<PreviewPart> {
        let items = self.compare_items(source);
        self.preview_parts_for_items(&items)
    }

    /// One plain line for parts that have no model box yet, so the window can
    /// draw a marker in the slot place and say why it is a marker.
    pub fn missing_box_note(&self) -> Option<String> {
        missing_box_note_for_parts(&self.preview_parts())
    }

    pub fn compare_missing_box_note(&self, source: CompareSource) -> Option<String> {
        missing_box_note_for_parts(&self.compare_preview_parts(source))
    }

    /// Gun box plus every fitted part, so the whole gun and all parts stay
    /// inside the preview panel.
    pub fn preview_bounds(&self) -> Option<GunBounds> {
        self.preview_bounds_for_items(&self.config.items)
    }

    pub fn preview_bounds_for_items(&self, items: &BTreeMap<String, String>) -> Option<GunBounds> {
        self.preview_bounds_for_parts(&self.preview_parts_for_items(items))
    }

    /// View box for fitted parts already computed by the caller.
    pub fn preview_bounds_for_parts(&self, parts: &[PreviewPart]) -> Option<GunBounds> {
        let gun = self.gun.bounds.filter(|bounds| bounds.is_sane())?;
        let mut min = gun.min;
        let mut max = gun.max;
        for part in parts {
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

    /// Shared view box for both compare sides: the gun plus every fitted part
    /// on either side, so both guns use the same scale and line up.
    pub fn compare_preview_bounds(
        &self,
        left: CompareSource,
        right: CompareSource,
    ) -> Option<GunBounds> {
        let left_parts = self.compare_preview_parts(left);
        let right_parts = self.compare_preview_parts(right);
        self.compare_preview_bounds_for_parts(&left_parts, &right_parts)
    }

    pub fn compare_preview_bounds_for_parts(
        &self,
        left_parts: &[PreviewPart],
        right_parts: &[PreviewPart],
    ) -> Option<GunBounds> {
        let gun = self.gun.bounds.filter(|bounds| bounds.is_sane())?;
        let mut min = gun.min;
        let mut max = gun.max;
        for parts in [left_parts, right_parts] {
            for part in parts {
                for axis in 0..3 {
                    let low = part.min[axis].min(gun.min[axis]);
                    let high = part.max[axis].max(gun.max[axis]);
                    if low.is_finite() && high.is_finite() {
                        min[axis] = min[axis].min(low);
                        max[axis] = max[axis].max(high);
                    }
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

/// One plain line for parts that have no model box yet, so the window can
/// draw a marker in the slot place and say why it is a marker.
pub fn missing_box_note_for_parts(parts: &[PreviewPart]) -> Option<String> {
    let missing: Vec<String> = parts
        .iter()
        .filter(|part| part.box_missing)
        .map(|part| {
            format!(
                "{} {}",
                pretty_slot(&part.slot),
                pretty_item_name(&part.item)
            )
        })
        .collect();
    if missing.is_empty() {
        None
    } else {
        Some(format!("{NO_BOX_NOTE}: {}", missing.join(", ")))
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
    let box_missing = placement.model_name.is_some() && model_box.is_none();
    let mut models = Vec::new();
    let single = placement.recipe.len() == 1;
    if !box_missing {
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
    }
    let (min, max) = if box_missing {
        (placement.anchor, placement.anchor)
    } else if !models.is_empty() {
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
        match (
            placement.model_name.as_ref(),
            placement.model_key,
            model_box,
        ) {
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
        box_missing,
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
        "laser.none" => "No laser",
        "laser.dbla" => "DBLA laser",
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
        "bipod.none" => "No bipod",
        "bipod.harris" => "Harris bipod",
        "bayonet.none" => "No bayonet",
        "bayonet.blade" => "Bayonet blade",
        "flashlight.none" => "No flashlight",
        "flashlight.torch" => "Rail flashlight",
        "grenade_launcher.none" => "No launcher",
        "grenade_launcher.m203" => "M203 launcher",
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

/// Short effect line for a picker card with built-in values.
pub fn item_effect_summary(item: &Item) -> String {
    item_effect_summary_with(item, &stats::PartEffects::default())
}

/// Short effect line for a picker card with `[part_effects]` tuning applied.
/// Absolute zoom/pen fields show their new value; the rest show the signed
/// change.
pub fn item_effect_summary_with(item: &Item, part_effects: &stats::PartEffects) -> String {
    let mut fields: Vec<(&'static str, f32)> = Vec::new();
    for (field, value) in item.effect {
        fields.push((*field, part_effects.plan_value(item.id, field, *value)));
    }
    for (field, value) in part_effects.overrides(item.id) {
        let Some(stat_name) = field.plan_stat_name() else {
            continue;
        };
        if item.effect.iter().any(|(builtin, _)| *builtin == stat_name) {
            continue;
        }
        fields.push((stat_name, value));
    }
    if fields.is_empty() {
        return if config::is_stock_item(item.id) {
            "Stock part".to_string()
        } else {
            "Cosmetic · no stat change".to_string()
        };
    }
    let mut parts = Vec::new();
    for (field, value) in fields {
        let absolute = field == "zoom" || field == "pen";
        if absolute {
            parts.push(format!("{} {:.2}", short_field_name(field), value));
        } else if value != 0.0 {
            parts.push(format!(
                "{} {}{:.0}",
                short_field_name(field),
                if value > 0.0 { "+" } else { "" },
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

/// A screen or work-area rectangle in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl ScreenRect {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width: width.max(1),
            height: height.max(1),
        }
    }

    pub fn right(&self) -> i32 {
        self.x.saturating_add(self.width)
    }

    pub fn bottom(&self) -> i32 {
        self.y.saturating_add(self.height)
    }
}

/// The top-level editor window rectangle. The pure clamp is shared by the
/// Windows window procedure and tests, so small screens and odd restored
/// positions always keep the whole panel on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowRect {
    pub fn fit_to(
        screen: ScreenRect,
        preferred_width: i32,
        preferred_height: i32,
        desired: Option<(i32, i32)>,
    ) -> Self {
        let sw = screen.width.max(1);
        let sh = screen.height.max(1);
        let margin_x = if sw >= 1100 {
            24
        } else if sw >= 500 {
            8
        } else {
            0
        };
        let margin_y = if sh >= 640 {
            20
        } else if sh >= 400 {
            8
        } else {
            0
        };
        let max_w = (sw - margin_x * 2).max(1).min(sw);
        let max_h = (sh - margin_y * 2).max(1).min(sh);
        let width = preferred_width.max(320).min(max_w).max(1);
        let height = preferred_height.max(240).min(max_h).max(1);
        let (x, y) = match desired {
            Some((x, y)) => (x, y),
            None => (
                screen.x.saturating_add((sw - width) / 2),
                screen.y.saturating_add((sh - height) / 2),
            ),
        };
        Self {
            x,
            y,
            width,
            height,
        }
        .clamp_to(screen)
    }

    pub fn clamp_to(self, screen: ScreenRect) -> Self {
        let sw = screen.width.max(1);
        let sh = screen.height.max(1);
        let width = self.width.max(1).min(sw);
        let height = self.height.max(1).min(sh);
        let x = if width >= sw {
            screen.x
        } else {
            self.x.clamp(screen.x, screen.right().saturating_sub(width))
        };
        let y = if height >= sh {
            screen.y
        } else {
            self.y
                .clamp(screen.y, screen.bottom().saturating_sub(height))
        };
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Clamp a window rectangle to the screen unless the window is minimized.
/// A minimized window reports off-screen coordinates and must keep them so
/// Windows can restore it to its old size and position.
pub fn clamp_window_rect(current: WindowRect, screen: ScreenRect, minimized: bool) -> WindowRect {
    if minimized {
        current
    } else {
        current.clamp_to(screen)
    }
}

/// True for the WM_SIZE wparam that means the window was minimized.
pub fn window_size_is_minimized(wparam: usize) -> bool {
    wparam == 1
}

/// A mouse-leave message must not end a photo drag: the window holds mouse
/// capture until button-up, so the drag continues outside the panel.
pub fn mouse_leave_keeps_drag(photo_dragging: bool) -> bool {
    photo_dragging
}

/// Projection shared by the Windows GDI painter and the offscreen screenshot
/// test. Bounds are gun-local metres; rectangles are panel pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewProjection {
    pub scale: f32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub center_x: f32,
    pub center_y: f32,
}

impl PreviewProjection {
    pub fn new(view: GunBounds, preview: Rect) -> Self {
        let pad = 26.0f32;
        let top = 32.0f32;
        let bottom = 30.0f32;
        let avail_w = (preview.w - pad * 2.0).max(20.0);
        let avail_h = (preview.h - top - bottom).max(20.0);
        let span_x = (view.max[0] - view.min[0]).abs().max(0.001);
        let span_y = (view.max[1] - view.min[1]).abs().max(0.001);
        let scale = (avail_w / span_x).min(avail_h / span_y).max(0.0001);
        Self {
            scale,
            origin_x: preview.x + preview.w / 2.0,
            origin_y: preview.y + top + (preview.h - top - bottom) / 2.0,
            center_x: (view.min[0] + view.max[0]) / 2.0,
            center_y: (view.min[1] + view.max[1]) / 2.0,
        }
    }

    pub fn sx(&self, x: f32) -> f32 {
        self.origin_x + (x - self.center_x) * self.scale
    }

    pub fn sy(&self, y: f32) -> f32 {
        self.origin_y - (y - self.center_y) * self.scale
    }

    pub fn point(&self, point: [f32; 3]) -> (f32, f32) {
        (self.sx(point[0]), self.sy(point[1]))
    }

    pub fn rect(&self, min: [f32; 3], max: [f32; 3]) -> Rect {
        let x1 = self.sx(min[0].min(max[0]));
        let x2 = self.sx(min[0].max(max[0]));
        let y1 = self.sy(min[1].min(max[1]));
        let y2 = self.sy(min[1].max(max[1]));
        Rect::new(x1.min(x2), y1.min(y2), (x2 - x1).abs(), (y2 - y1).abs())
    }
}

/// Screen rectangles shared by the painter and by hit testing. This is the
/// Battlefield-style layout: slot list down the left, part list beside it,
/// One row of the game-stat panel shown beside the gun.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorStatRow {
    pub label: &'static str,
    pub current: f32,
    pub preview: f32,
    pub max: f32,
}

impl EditorStatRow {
    fn bar(label: &'static str, current: f32, preview: f32) -> Self {
        Self {
            label,
            current,
            preview,
            max: 10.0,
        }
    }

    fn raw(label: &'static str, current: f32, preview: f32) -> Self {
        Self {
            label,
            current,
            preview,
            max: 0.0,
        }
    }

    pub fn has_bar(&self) -> bool {
        self.max > 0.0
    }

    pub fn delta(&self) -> f32 {
        self.preview - self.current
    }

    pub fn value_text(&self) -> String {
        format!("{:.1}", self.current)
    }

    pub fn delta_text(&self) -> String {
        let delta = self.delta();
        if delta.abs() < 0.05 {
            return String::new();
        }
        format!("{:+.1}", delta)
    }
}

/// One row of the side-by-side compare stats: the left value, the right value
/// and the change from left to right, using the same real stat calculation as
/// the editor stats panel.
#[derive(Clone, Debug, PartialEq)]
pub struct CompareStatRow {
    pub label: &'static str,
    pub left: f32,
    pub right: f32,
    pub max: f32,
}

impl CompareStatRow {
    fn bar(label: &'static str, left: f32, right: f32) -> Self {
        Self {
            label,
            left,
            right,
            max: 10.0,
        }
    }

    fn raw(label: &'static str, left: f32, right: f32) -> Self {
        Self {
            label,
            left,
            right,
            max: 0.0,
        }
    }

    pub fn has_bar(&self) -> bool {
        self.max > 0.0
    }

    pub fn delta(&self) -> f32 {
        self.right - self.left
    }

    pub fn left_text(&self) -> String {
        format!("{:.1}", self.left)
    }

    pub fn right_text(&self) -> String {
        format!("{:.1}", self.right)
    }

    pub fn delta_text(&self) -> String {
        let delta = self.delta();
        if delta.abs() < 0.05 {
            return String::new();
        }
        format!("{:+.1}", delta)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComparePanelLayout {
    pub rect: Rect,
    pub source_buttons: Vec<(CompareSource, Rect)>,
    pub preview: Rect,
    pub stats: Rect,
    pub parts: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompareLayout {
    pub area: Rect,
    pub left: ComparePanelLayout,
    pub right: ComparePanelLayout,
    pub delta: Rect,
}

/// the gun large in the centre/right preview, then stats and key hints.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorLayout {
    pub width: f32,
    pub height: f32,
    pub header: Rect,
    pub close: Rect,
    pub compare_toggle: Rect,
    pub photo_toggle: Rect,
    pub card_button: Rect,
    pub preview: Rect,
    pub stats: Rect,
    pub price: Rect,
    pub items_panel: Rect,
    pub hints: Rect,
    pub slot_cards: Vec<(usize, Rect)>,
    pub item_cards: Vec<(String, Rect)>,
    pub compare: Option<CompareLayout>,
    pub photo: Option<PhotoLayout>,
}

impl EditorLayout {
    pub fn compute(width: f32, height: f32, session: &EditorSession) -> Self {
        let width = width.max(320.0);
        // WindowRect::fit_to can shrink the panel to 240 px high on a small
        // screen; the layout must keep every control inside that height.
        let height = height.max(240.0);
        let margin = if width >= 900.0 {
            14.0f32
        } else if width >= 560.0 {
            10.0
        } else {
            6.0
        };
        let header = Rect::new(margin, margin, width - margin * 2.0, 38.0);
        let close = Rect::new(header.right() - 72.0, header.y + 5.0, 66.0, header.h - 10.0);
        let empty_rect = Rect::new(0.0, 0.0, 0.0, 0.0);
        let button_h = header.h - 10.0;
        let mut controls_right = close.x - 6.0;
        let compare_w = 98.0_f32.min((controls_right - header.x).max(0.0));
        let compare_toggle = Rect::new(
            controls_right - compare_w,
            header.y + 5.0,
            compare_w,
            button_h,
        );
        controls_right = (compare_toggle.x - 6.0).max(header.x);
        let photo_toggle = if session.extras.photo_mode {
            let w = 82.0_f32.min((controls_right - header.x).max(0.0));
            let rect = Rect::new(controls_right - w, header.y + 5.0, w, button_h);
            controls_right = (rect.x - 6.0).max(header.x);
            rect
        } else {
            empty_rect
        };
        let card_button = if session.extras.loadout_card {
            let w = 114.0_f32.min((controls_right - header.x).max(0.0));
            Rect::new(controls_right - w, header.y + 5.0, w, button_h)
        } else {
            empty_rect
        };
        let hints = Rect::new(margin, height - margin - 20.0, width - margin * 2.0, 20.0);
        if session.photo.open && session.extras.photo_mode {
            let empty = Rect::new(0.0, 0.0, 0.0, 0.0);
            return Self {
                width,
                height,
                header: empty,
                close: empty,
                compare_toggle: empty,
                photo_toggle: empty,
                card_button: empty,
                preview: empty,
                stats: empty,
                price: empty,
                items_panel: empty,
                hints: empty,
                slot_cards: Vec::new(),
                item_cards: Vec::new(),
                compare: None,
                photo: Some(PhotoLayout {
                    canvas: Rect::new(0.0, 0.0, width, height),
                    hint: Rect::new(margin, height - margin - 20.0, width - margin * 2.0, 20.0),
                }),
            };
        }
        let content_bottom = hints.y - 6.0;
        let gap = 8.0f32;
        // Fourteen slots fit in two columns of up to seven cards, so every
        // card keeps room for its label, current part and family note.
        let slot_columns = 2usize;
        let slot_count = SLOTS.len();
        let slot_rows = slot_count.div_ceil(slot_columns);
        let (slot_min, items_min) = if width >= 900.0 {
            (112.0, 176.0)
        } else {
            (56.0, 72.0)
        };
        let slot_w = ((width * 0.11).clamp(slot_min, 140.0)).min((width * 0.28).max(48.0));
        let items_w = ((width * 0.20).clamp(items_min, 244.0)).min((width * 0.32).max(56.0));
        let slot_x = margin;
        let slot_column_gap = 4.0f32;
        let slot_area_w = slot_w * slot_columns as f32 + slot_column_gap * (slot_columns as f32 - 1.0);
        let items_x = slot_x + slot_area_w + gap;
        let preview_x = items_x + items_w + gap + 2.0;
        let preview_w = (width - margin - preview_x).max(60.0);
        let main_y = header.bottom() + gap;
        let main_h = (content_bottom - main_y).max(120.0);

        let slot_gap = 4.0f32;
        let slot_card_h = ((main_h - 4.0 - slot_gap * (slot_rows as f32 - 1.0))
            / slot_rows as f32)
            .clamp(16.0, 66.0);
        let mut slot_cards = Vec::new();
        for index in 0..slot_count {
            let column = index / slot_rows;
            let row = index % slot_rows;
            slot_cards.push((
                index,
                Rect::new(
                    slot_x + column as f32 * (slot_w + slot_column_gap),
                    main_y + 2.0 + row as f32 * (slot_card_h + slot_gap),
                    slot_w,
                    slot_card_h,
                ),
            ));
        }

        let items_panel = Rect::new(items_x, main_y, items_w, main_h);
        let pad = 8.0f32;
        let item_gap = 4.0f32;
        let grid_top = items_panel.y + 50.0;
        let grid_h = (items_panel.h - 50.0 - 6.0).max(40.0);
        let slot = session.selected_slot();
        let items = session.slot_items(slot);
        let count = items.len().max(1) as f32;
        let card_h = ((grid_h - item_gap * (count - 1.0)) / count).clamp(4.0, 58.0);
        let total_h = card_h * count + item_gap * (count - 1.0);
        let start_y = grid_top + (grid_h - total_h).max(0.0) / 2.0;
        let mut item_cards = Vec::new();
        for (position, item) in items.into_iter().enumerate() {
            let rect = Rect::new(
                items_panel.x + pad,
                start_y + position as f32 * (card_h + item_gap),
                items_panel.w - pad * 2.0,
                card_h,
            );
            item_cards.push((item.id.to_string(), rect));
        }

        let stats_h = if height < 560.0 { 86.0 } else { 98.0 };
        let stats = Rect::new(preview_x, content_bottom - stats_h, preview_w, stats_h);
        let price_w = (preview_w - 12.0).clamp(48.0, 124.0);
        let price = Rect::new(
            stats.right() - price_w - 8.0,
            stats.y + 6.0,
            price_w,
            stats.h - 12.0,
        );
        let preview = Rect::new(
            preview_x,
            main_y,
            preview_w,
            (stats.y - gap - main_y).max(24.0),
        );
        let compare = if session.compare_open {
            Some(compute_compare_layout(width, margin, header, hints))
        } else {
            None
        };
        Self {
            width,
            height,
            header,
            close,
            compare_toggle,
            photo_toggle,
            card_button,
            preview,
            stats,
            price,
            items_panel,
            hints,
            slot_cards,
            item_cards,
            compare,
            photo: None,
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<EditorAction> {
        if self.photo.is_some() {
            return None;
        }
        if self.close.contains(x, y) {
            return Some(EditorAction::Close);
        }
        if self.compare_toggle.contains(x, y) {
            return Some(EditorAction::CompareToggle);
        }
        if self.photo_toggle.w > 0.0 && self.photo_toggle.contains(x, y) {
            return Some(EditorAction::PhotoToggle);
        }
        if self.card_button.w > 0.0 && self.card_button.contains(x, y) {
            return Some(EditorAction::SaveLoadoutCard);
        }
        if let Some(compare) = &self.compare {
            for (source, rect) in &compare.left.source_buttons {
                if rect.contains(x, y) {
                    return Some(EditorAction::CompareSource(CompareSide::Left, *source));
                }
            }
            for (source, rect) in &compare.right.source_buttons {
                if rect.contains(x, y) {
                    return Some(EditorAction::CompareSource(CompareSide::Right, *source));
                }
            }
            return None;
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

fn compute_compare_layout(
    width: f32,
    margin: f32,
    header: Rect,
    hints: Rect,
) -> CompareLayout {
    let gap = 8.0f32;
    let top = header.bottom() + gap;
    let area = Rect::new(
        margin,
        top,
        width - margin * 2.0,
        (hints.y - 6.0 - top).max(120.0),
    );
    let delta_w = (area.w * 0.06).clamp(36.0, 64.0);
    let panel_w = ((area.w - delta_w - gap * 2.0) / 2.0).max(80.0);
    let left = Rect::new(area.x, area.y, panel_w, area.h);
    let delta = Rect::new(left.right() + gap, area.y, delta_w, area.h);
    let right = Rect::new(delta.right() + gap, area.y, panel_w, area.h);
    CompareLayout {
        area,
        left: compute_compare_panel(left),
        right: compute_compare_panel(right),
        delta,
    }
}

fn compute_compare_panel(rect: Rect) -> ComparePanelLayout {
    let pad = 8.0f32;
    let source_y = rect.y + 6.0;
    let source_h = 24.0f32;
    let button_gap = 4.0f32;
    let button_w = ((rect.w - pad * 2.0 - button_gap * 2.0) / 3.0).max(30.0);
    let mut source_buttons = Vec::new();
    for (index, source) in CompareSource::ALL.iter().enumerate() {
        source_buttons.push((
            *source,
            Rect::new(
                rect.x + pad + index as f32 * (button_w + button_gap),
                source_y,
                button_w,
                source_h,
            ),
        ));
    }
    let body_y = source_y + source_h + 6.0;
    let body_h = (rect.bottom() - 6.0 - body_y).max(60.0);
    let stats_h = (body_h * 0.20).clamp(32.0, 98.0);
    let preview_h = ((body_h - stats_h - 12.0) * 0.48).max(20.0);
    let parts_h = (body_h - preview_h - stats_h - 12.0).max(20.0);
    let preview = Rect::new(rect.x + pad, body_y, rect.w - pad * 2.0, preview_h);
    let stats = Rect::new(
        rect.x + pad,
        preview.bottom() + 6.0,
        rect.w - pad * 2.0,
        stats_h,
    );
    let parts = Rect::new(
        rect.x + pad,
        stats.bottom() + 6.0,
        rect.w - pad * 2.0,
        parts_h,
    );
    ComparePanelLayout {
        rect,
        source_buttons,
        preview,
        stats,
        parts,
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
        let layout = EditorLayout::compute(1200.0, 680.0, &session);
        assert!(layout
            .slot_cards
            .iter()
            .all(|(_, rect)| rect.right() < layout.items_panel.x));
        assert!(layout.items_panel.right() < layout.preview.x);
        assert!(layout.preview.w > layout.items_panel.w * 2.0);
        assert_eq!(layout.slot_cards.len(), 14);
        let mut column_x: Vec<f32> = layout
            .slot_cards
            .iter()
            .map(|(_, rect)| rect.x)
            .collect();
        column_x.sort_by(|a, b| a.partial_cmp(b).unwrap());
        column_x.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        assert_eq!(column_x.len(), 2, "two columns for 14 slot cards");
        assert!(layout.hints.y > layout.preview.bottom());
        let slot = layout.slot_cards[0].1;
        assert_eq!(
            layout.hit_test(slot.x + 2.0, slot.y + 2.0),
            Some(EditorAction::SelectSlot(0))
        );
        let item = &layout.item_cards[0].1;
        assert_eq!(
            layout.hit_test(item.x + 2.0, item.y + 2.0),
            Some(EditorAction::PickItem(layout.item_cards[0].0.clone()))
        );
        assert_eq!(
            layout.hit_test(layout.close.x + 1.0, layout.close.y + 1.0),
            Some(EditorAction::Close)
        );
    }
}
