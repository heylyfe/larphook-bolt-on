//! The mod runtime: applies the loadout through the launcher weapon hooks,
//! plays shot and reload sounds, swaps the model and handles keybind actions.
//! Every missing hook or failed call is logged and skipped; the game keeps
//! running.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::abi::{
    EVENT_RELOAD, EVENT_SHOT, EVENT_WEAPON_CHANGED, NO_WEAPON, STAT_NAMES, UNSUPPORTED,
    WEAPON_EQUIPPED, WEAPON_SLOTS_VALID, WEAPON_STATS_VALID,
};
use crate::config::{
    build_write_state, load_keybinds, parse_and_plan, KeyBinds, LoadedLoadout, ACTION_OPEN_EDITOR,
    ACTION_RELOAD, ACTION_TOGGLE,
};
use crate::host::{Host, LogLevel, SoundChannel};
use crate::sound::{shot_case, SoundBank};

pub const SUPPORTED_GAME_VERSION: &str = "1.3.1";

pub fn game_version_supported(version: &str) -> bool {
    let v = version.trim();
    v == SUPPORTED_GAME_VERSION
        || v.starts_with("1.3.1-")
        || v.starts_with("1.3.1.")
}

pub fn model_for_family(family: &str) -> Option<&'static str> {
    match family {
        "pistol" | "smg" => Some("carbine"),
        "rifle" => Some("rifle"),
        "sniper" | "lmg" | "shotgun" => Some("marksman"),
        _ => None,
    }
}

pub struct Runtime {
    pub root: Option<PathBuf>,
    pub keys_path: Option<PathBuf>,
    pub keys: KeyBinds,
    pub loadout: Option<LoadedLoadout>,
    pub sounds: Option<SoundBank>,
    pub hooks_enabled: bool,
    pub active: bool,
    pub needs_apply: bool,
    pub baselines: BTreeMap<u32, crate::abi::WeaponState>,
    pub applied: BTreeSet<u32>,
    pub swapped: Option<(u32, PathBuf)>,
    pub shot_variant: usize,
    pub reload_variant: usize,
    model_unsupported: bool,
    model_warned: bool,
    sound_unsupported: bool,
    sound_warned: bool,
    write_warned: bool,
    read_warned: bool,
    stats_warned: bool,
    key_prev: [bool; 3],
}

impl Runtime {
    pub fn new(root: Option<PathBuf>, keys_path: Option<PathBuf>, host: &mut dyn Host) -> Runtime {
        host.log(
            LogLevel::Info,
            &format!(
                "Bolt-On native {} registered (ABI {})",
                env!("CARGO_PKG_VERSION"),
                crate::abi::ABI_VERSION
            ),
        );

        let version = host.game_version();
        let supported = version
            .as_deref()
            .map(game_version_supported)
            .unwrap_or(false);
        let hooks_enabled = supported;
        if supported {
            host.log(
                LogLevel::Info,
                &format!(
                    "game version {} supported; hooks on",
                    version.as_deref().unwrap_or_default()
                ),
            );
        } else {
            let detail = match version.as_deref() {
                Some(v) => format!("game version {v} does not match {SUPPORTED_GAME_VERSION}"),
                None => "game version not provided".to_string(),
            };
            host.log(
                LogLevel::Warn,
                &format!("{detail}; hooks off, game keeps running"),
            );
        }

        let keys = load_keybinds(keys_path.as_deref());
        for warning in &keys.warnings {
            host.log(LogLevel::Warn, warning);
        }
        host.log(
            LogLevel::Info,
            &format!(
                "keys: {} (open_editor 0x{:02X}, toggle 0x{:02X}, reload 0x{:02X})",
                if keys.from_file {
                    "keybind file"
                } else {
                    "defaults"
                },
                keys.keys[ACTION_OPEN_EDITOR],
                keys.keys[ACTION_TOGGLE],
                keys.keys[ACTION_RELOAD]
            ),
        );

        let mut loadout = None;
        let mut sounds = None;
        if let Some(root_path) = root.as_deref() {
            let config_path = root_path.join("config.toml");
            match std::fs::read_to_string(&config_path) {
                Ok(text) => match parse_and_plan(&text) {
                    Ok(loaded) => {
                        host.log(LogLevel::Info, &loadout_line(&loaded));
                        loadout = Some(loaded);
                    }
                    Err(why) => host.log(
                        LogLevel::Error,
                        &format!("config.toml: {why}; no loadout applied"),
                    ),
                },
                Err(error) => host.log(
                    LogLevel::Warn,
                    &format!("config.toml not read ({}): {error}", config_path.display()),
                ),
            }
            let bank = SoundBank::load(root_path, None);
            for warning in &bank.warnings {
                host.log(LogLevel::Warn, &format!("sound: {warning}"));
            }
            host.log(
                LogLevel::Info,
                &format!(
                    "sounds: {} layered shot files, {} SideArmSounds files, {} reload files",
                    bank.shot_file_count(),
                    bank.sidearm.len(),
                    bank.reloads.len()
                ),
            );
            sounds = Some(bank);
        } else {
            host.log(
                LogLevel::Warn,
                "asset root not found; loadout, sounds and models are off",
            );
        }

        if hooks_enabled {
            if !host.has_weapon_hook() {
                host.log(
                    LogLevel::Warn,
                    "weapon hook not provided; weapon changes off",
                );
            }
            if !host.has_sound_hook() {
                host.log(LogLevel::Warn, "sound hook not provided; sounds off");
            }
            if !host.has_model_hook() {
                host.log(LogLevel::Warn, "model hook not provided; model swap off");
            }
            if !host.has_event_hook() {
                host.log(
                    LogLevel::Warn,
                    "event hook not provided; shot and reload sounds off",
                );
            }
            if let Some(loaded) = loadout.as_ref() {
                if loaded.config.gun.is_some() {
                    host.log(
                        LogLevel::Info,
                        "config gun id is not checked by the native mod; slot and family rules apply",
                    );
                }
            }
        }

        Runtime {
            root,
            keys_path,
            keys,
            loadout,
            sounds,
            hooks_enabled,
            active: true,
            needs_apply: true,
            baselines: BTreeMap::new(),
            applied: BTreeSet::new(),
            swapped: None,
            shot_variant: 0,
            reload_variant: 0,
            model_unsupported: false,
            model_warned: false,
            sound_unsupported: false,
            sound_warned: false,
            write_warned: false,
            read_warned: false,
            stats_warned: false,
            key_prev: [false; 3],
        }
    }

    /// One runtime step. Call repeatedly from the worker thread.
    pub fn tick(&mut self, host: &mut dyn Host) {
        if self.hooks_enabled && host.has_event_hook() {
            let events = host.poll_events();
            if events & EVENT_SHOT != 0 {
                self.play_shot(host);
            }
            if events & EVENT_RELOAD != 0 {
                self.play_reload(host);
            }
            if events & EVENT_WEAPON_CHANGED != 0 {
                self.needs_apply = true;
                self.swapped = None;
            }
        }
        self.handle_keys(host);
        if self.hooks_enabled && self.active && self.needs_apply {
            self.apply_weapon(host);
        }
    }

    fn handle_keys(&mut self, host: &mut dyn Host) {
        let mut pressed = [false; 3];
        for index in 0..3 {
            let vk = self.keys.keys[index];
            if vk == 0 {
                continue;
            }
            let down = host.key_down(vk);
            pressed[index] = down && !self.key_prev[index];
            self.key_prev[index] = down;
        }
        if pressed[ACTION_OPEN_EDITOR] {
            self.open_editor(host);
        }
        if pressed[ACTION_TOGGLE] {
            self.toggle(host);
        }
        if pressed[ACTION_RELOAD] {
            self.reload(host);
        }
    }

    fn open_editor(&mut self, host: &mut dyn Host) {
        match self.loadout.as_ref() {
            Some(loaded) => {
                host.log(LogLevel::Info, &format!("editor: {}", loadout_line(loaded)));
                host.log(
                    LogLevel::Info,
                    &format!(
                        "editor: keys open_editor=0x{:02X} toggle=0x{:02X} reload=0x{:02X}",
                        self.keys.keys[0], self.keys.keys[1], self.keys.keys[2]
                    ),
                );
            }
            None => host.log(
                LogLevel::Warn,
                "editor: no valid config.toml loadout is loaded",
            ),
        }
    }

    fn toggle(&mut self, host: &mut dyn Host) {
        if self.active {
            self.active = false;
            let ids: Vec<u32> = self.applied.iter().copied().collect();
            for wid in &ids {
                self.restore_weapon(host, *wid);
            }
            host.log(
                LogLevel::Info,
                &format!("toggle: off; restored {} weapon(s)", ids.len()),
            );
        } else {
            self.active = true;
            self.needs_apply = true;
            host.log(LogLevel::Info, "toggle: on");
            if self.hooks_enabled {
                self.apply_weapon(host);
            }
        }
    }

    fn reload(&mut self, host: &mut dyn Host) {
        self.keys = load_keybinds(self.keys_path.as_deref());
        for warning in &self.keys.warnings {
            host.log(LogLevel::Warn, warning);
        }
        host.log(
            LogLevel::Info,
            &format!(
                "reload: keys open_editor=0x{:02X} toggle=0x{:02X} reload=0x{:02X}",
                self.keys.keys[0], self.keys.keys[1], self.keys.keys[2]
            ),
        );
        if let Some(root) = self.root.clone() {
            let config_path = root.join("config.toml");
            match std::fs::read_to_string(&config_path) {
                Ok(text) => match parse_and_plan(&text) {
                    Ok(loaded) => {
                        host.log(LogLevel::Info, &reload_line(&loaded));
                        host.log(LogLevel::Info, &loadout_line(&loaded));
                        self.loadout = Some(loaded);
                        if self.active {
                            self.needs_apply = true;
                            if self.hooks_enabled {
                                self.apply_weapon(host);
                            }
                        }
                    }
                    Err(why) => host.log(
                        LogLevel::Error,
                        &format!("reload: {why}; keeping previous loadout"),
                    ),
                },
                Err(error) => host.log(
                    LogLevel::Error,
                    &format!(
                        "reload: cannot read {}: {error}; keeping previous loadout",
                        config_path.display()
                    ),
                ),
            }
            let bank = SoundBank::load(&root, None);
            for warning in &bank.warnings {
                host.log(LogLevel::Warn, &format!("sound: {warning}"));
            }
            host.log(
                LogLevel::Info,
                &format!(
                    "reload: sounds {} layered, {} SideArmSounds, {} reload",
                    bank.shot_file_count(),
                    bank.sidearm.len(),
                    bank.reloads.len()
                ),
            );
            self.sounds = Some(bank);
        }
    }

    fn apply_weapon(&mut self, host: &mut dyn Host) {
        if !host.has_weapon_hook() {
            self.needs_apply = false;
            return;
        }
        let Some(loaded) = self.loadout.clone() else {
            self.needs_apply = false;
            return;
        };
        let state = match host.weapon_read() {
            Ok(Some(state)) => state,
            Ok(None) => return,
            Err(UNSUPPORTED) => {
                host.log(
                    LogLevel::Warn,
                    "weapon hook unsupported; weapon changes off, game keeps running",
                );
                self.needs_apply = false;
                return;
            }
            Err(NO_WEAPON) => return,
            Err(code) => {
                if !self.read_warned {
                    host.log(
                        LogLevel::Warn,
                        &format!("weapon read failed (code {code}); skipping this change"),
                    );
                    self.read_warned = true;
                }
                self.needs_apply = false;
                return;
            }
        };
        if state.flags & WEAPON_EQUIPPED == 0 || state.weapon_id == 0 {
            return;
        }
        if state.flags & (WEAPON_SLOTS_VALID | WEAPON_STATS_VALID)
            != (WEAPON_SLOTS_VALID | WEAPON_STATS_VALID)
        {
            if !self.stats_warned {
                host.log(
                    LogLevel::Warn,
                    "weapon read has no valid slots or stats; weapon write skipped",
                );
                self.stats_warned = true;
            }
            self.needs_apply = false;
            return;
        }
        let weapon_id = state.weapon_id;
        let other_ids: Vec<u32> = self
            .applied
            .iter()
            .copied()
            .filter(|id| *id != weapon_id)
            .collect();
        for old in other_ids {
            self.restore_weapon(host, old);
        }
        let base = self
            .baselines
            .entry(weapon_id)
            .or_insert_with(|| state)
            .clone();
        let write = build_write_state(&base, &loaded.plan, &loaded.config.items);
        match host.weapon_write(&write) {
            Ok(()) => {
                self.applied.insert(weapon_id);
                self.needs_apply = false;
                self.write_warned = false;
                host.log(
                    LogLevel::Info,
                    &format!(
                        "applied to weapon {weapon_id}: {} (rounds {})",
                        loaded.config.items_text(),
                        write.rounds
                    ),
                );
                self.swap_model(host, weapon_id, &loaded.config.family);
            }
            Err(code) => {
                if !self.write_warned {
                    host.log(
                        LogLevel::Warn,
                        &format!("weapon write failed (code {code}); game keeps running"),
                    );
                    self.write_warned = true;
                }
                self.needs_apply = false;
            }
        }
    }

    fn restore_weapon(&mut self, host: &mut dyn Host, weapon_id: u32) {
        if !host.has_weapon_hook() {
            return;
        }
        match host.weapon_restore(weapon_id) {
            Ok(()) => {
                self.applied.remove(&weapon_id);
                self.baselines.remove(&weapon_id);
                if self
                    .swapped
                    .as_ref()
                    .map(|(id, _)| *id == weapon_id)
                    .unwrap_or(false)
                {
                    self.swapped = None;
                }
                host.log(
                    LogLevel::Info,
                    &format!("restored weapon {weapon_id} to its baseline"),
                );
            }
            Err(code) => host.log(
                LogLevel::Warn,
                &format!("restore failed for weapon {weapon_id} (code {code}); game keeps running"),
            ),
        }
    }

    fn swap_model(&mut self, host: &mut dyn Host, weapon_id: u32, family: &str) {
        if !host.has_model_hook() || self.model_unsupported {
            return;
        }
        let Some(glb_name) = model_for_family(family) else {
            return;
        };
        let Some(root) = self.root.as_ref() else {
            return;
        };
        let path = root
            .join("assets")
            .join("models")
            .join("guns")
            .join(format!("{glb_name}.glb"));
        if !path.is_file() {
            if !self.model_warned {
                self.model_warned = true;
                host.log(
                    LogLevel::Warn,
                    &format!("model file not found: {}; model swap skipped", path.display()),
                );
            }
            return;
        }
        let absolute = std::path::absolute(&path).unwrap_or(path);
        if self
            .swapped
            .as_ref()
            .map(|(id, old)| *id == weapon_id && *old == absolute)
            .unwrap_or(false)
        {
            return;
        }
        match host.model_swap(weapon_id, &absolute) {
            Ok(()) => {
                host.log(
                    LogLevel::Info,
                    &format!("model swapped to {} for weapon {weapon_id}", absolute.display()),
                );
                self.swapped = Some((weapon_id, absolute));
            }
            Err(UNSUPPORTED) => {
                self.model_unsupported = true;
                host.log(
                    LogLevel::Warn,
                    "model hook unsupported; model swap off, game keeps running",
                );
            }
            Err(code) => {
                if !self.model_warned {
                    self.model_warned = true;
                    host.log(
                        LogLevel::Warn,
                        &format!("model swap failed (code {code}); game keeps running"),
                    );
                }
            }
        }
    }

    fn play_shot(&mut self, host: &mut dyn Host) {
        if !host.has_sound_hook() || self.sound_unsupported {
            return;
        }
        let Some(sounds) = self.sounds.as_ref() else {
            return;
        };
        let empty = BTreeMap::new();
        let items = self
            .loadout
            .as_ref()
            .map(|loaded| &loaded.config.items)
            .unwrap_or(&empty);
        let case_id = shot_case(items);
        self.shot_variant += 1;
        let Some(path) = sounds.shot_path(case_id, self.shot_variant) else {
            return;
        };
        let absolute = std::path::absolute(&path).unwrap_or(path);
        match host.sound_play(&absolute, SoundChannel::Shot, 1.0) {
            Ok(()) => host.log(
                LogLevel::Debug,
                &format!("shot sound {case_id}: {}", absolute.display()),
            ),
            Err(UNSUPPORTED) => {
                self.sound_unsupported = true;
                host.log(
                    LogLevel::Warn,
                    "sound hook unsupported; sounds off, game keeps running",
                );
            }
            Err(code) => {
                if !self.sound_warned {
                    self.sound_warned = true;
                    host.log(
                        LogLevel::Warn,
                        &format!("shot sound failed (code {code}); game keeps running"),
                    );
                }
            }
        }
    }

    fn play_reload(&mut self, host: &mut dyn Host) {
        if !host.has_sound_hook() || self.sound_unsupported {
            return;
        }
        let Some(sounds) = self.sounds.as_ref() else {
            return;
        };
        self.reload_variant += 1;
        let Some(path) = sounds.reload_path(self.reload_variant) else {
            return;
        };
        let absolute = std::path::absolute(&path).unwrap_or(path);
        match host.sound_play(&absolute, SoundChannel::Reload, 1.0) {
            Ok(()) => host.log(
                LogLevel::Debug,
                &format!("reload sound: {}", absolute.display()),
            ),
            Err(UNSUPPORTED) => {
                self.sound_unsupported = true;
                host.log(
                    LogLevel::Warn,
                    "sound hook unsupported; sounds off, game keeps running",
                );
            }
            Err(code) => {
                if !self.sound_warned {
                    self.sound_warned = true;
                    host.log(
                        LogLevel::Warn,
                        &format!("reload sound failed (code {code}); game keeps running"),
                    );
                }
            }
        }
    }
}

pub fn loadout_line(loaded: &LoadedLoadout) -> String {
    let mut parts = vec![format!("loadout: family {}", loaded.config.family)];
    for (index, name) in STAT_NAMES.iter().enumerate() {
        let value = loaded.plan.stats[index];
        if *name == "zoom" || *name == "pen" {
            parts.push(format!("{name} {value:.2}"));
        } else {
            parts.push(format!("{name} {:.0}", value.round()));
        }
    }
    if let Some(rounds) = loaded.plan.rounds {
        parts.push(format!("rounds {rounds}"));
    }
    parts.push(format!("price {}", loaded.plan.price));
    parts.push(format!("items {}", loaded.config.items_text()));
    parts.join("  ")
}

pub fn reload_line(loaded: &LoadedLoadout) -> String {
    format!(
        "reload: loadout family {} ({} item(s), price {})",
        loaded.config.family,
        loaded.config.items.len(),
        loaded.plan.price
    )
}

/// Shortcut for path display in warnings.
#[allow(dead_code)]
pub fn display_path(path: &Path) -> String {
    path.display().to_string()
}
