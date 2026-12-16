// SPDX-License-Identifier: GPL-3.0-or-later
//! The attachment sets that the "Attachment set" choice in Mod Settings can
//! pick. Set 0 is the user's `config.toml`; the other sets match the starter
//! builds in `tools/bolt-on-gui/starter-builds.json`.

use std::path::Path;

use crate::config::{parse_and_plan, LoadedLoadout};

pub const SET_NAMES: [&str; 4] = ["Config file", "Stock", "Quiet rifle", "Long-range rifle"];

const STOCK_TOML: &str = "family = \"rifle\"\nrounds = 30\n[items]\n";

const QUIET_TOML: &str = "family = \"rifle\"\nrounds = 30\n[items]\n\
muzzle = \"muzzle.suppressor\"\n\
barrel = \"barrel.match\"\n\
optic = \"optic.micro\"\n\
underbarrel = \"underbarrel.angled\"\n\
magazine = \"magazine.quickdraw\"\n\
stock = \"stock.light\"\n\
ammo = \"ammo.subsonic\"\n\
charm = \"charm.paracord\"\n\
paint = \"paint.worn\"\n";

const LONG_RANGE_TOML: &str = "family = \"sniper\"\nrounds = 10\n[items]\n\
muzzle = \"muzzle.flashhider\"\n\
barrel = \"barrel.long\"\n\
optic = \"optic.scope8x\"\n\
underbarrel = \"underbarrel.bipod\"\n\
magazine = \"magazine.extended\"\n\
stock = \"stock.heavy\"\n\
ammo = \"ammo.ap\"\n\
charm = \"charm.dogtag\"\n\
paint = \"paint.desert\"\n";

pub fn clamp_set(index: usize) -> usize {
    index.min(SET_NAMES.len() - 1)
}

/// The stock set, used when the user's config is missing, old or invalid.
pub fn stock_loadout() -> Result<LoadedLoadout, String> {
    parse_and_plan(STOCK_TOML)
}

pub fn load_set(index: usize, root: Option<&Path>) -> Result<LoadedLoadout, String> {
    match clamp_set(index) {
        0 => {
            let Some(root) = root else {
                return Err("asset root not found, so config.toml cannot be read".to_string());
            };
            let path = root.join("config.toml");
            let text = std::fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            parse_and_plan(&text).map_err(|why| format!("config.toml: {why}"))
        }
        1 => parse_and_plan(STOCK_TOML),
        2 => parse_and_plan(QUIET_TOML),
        _ => parse_and_plan(LONG_RANGE_TOML),
    }
}
