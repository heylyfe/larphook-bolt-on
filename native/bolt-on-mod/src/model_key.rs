// SPDX-License-Identifier: GPL-3.0-or-later
//! 64-bit model keys (MurmurHash3_x64_128 low 64 bits), the game's shared
//! attachment model catalog, name matching and the editable model table.
//!
//! The game hashes model names case-insensitively with backslashes folded to
//! slashes and seed 0, returning the low 64 bits of MurmurHash3_x64_128.
//! The names below are base meshes from the GTA VI `data.rpf` shared
//! attachment catalog (families such as `w_at_pi`, `w_at_ar`, `w_at_sr`,
//! `w_at_sg`, `w_at_optic`, `w_at_flashlight`, `w_at_vertgrip_01`,
//! `w_at_vertgrip_02`, `w_at_angledgrip_01`, `w_at_suppressor_02` and
//! `w_at_ironsights_01`). LOD suffix meshes (`_hi`, `_mid`) are not models.

use std::collections::BTreeMap;
use std::path::Path;

const C1: u64 = 0x87c3_7b91_1142_53d5;
const C2: u64 = 0x4cf5_ad43_2745_937f;

fn fmix64(mut value: u64) -> u64 {
    value ^= value >> 33;
    value = value.wrapping_mul(0xff51_afd7_ed55_8ccd);
    value ^= value >> 33;
    value = value.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    value ^= value >> 33;
    value
}

fn rotl64(value: u64, amount: u32) -> u64 {
    value.rotate_left(amount)
}

fn fold_name(name: &str) -> Vec<u8> {
    name.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' => byte.to_ascii_lowercase(),
            b'\\' => b'/',
            other => other,
        })
        .collect()
}

/// MurmurHash3_x64_128 low 64 bits, the game's `ModelHash64` for model names.
pub fn model_key64(name: &str) -> u64 {
    let data = fold_name(name);
    let mut h1 = 0u64;
    let mut h2 = 0u64;
    let (chunks, tail) = data.as_chunks::<16>();
    for chunk in chunks {
        let mut k1 = u64::from_le_bytes(chunk[0..8].try_into().unwrap());
        let mut k2 = u64::from_le_bytes(chunk[8..16].try_into().unwrap());
        k1 = k1.wrapping_mul(C1);
        k1 = rotl64(k1, 31);
        k1 = k1.wrapping_mul(C2);
        h1 ^= k1;
        h1 = rotl64(h1, 27);
        h1 = h1.wrapping_add(h2);
        h1 = h1.wrapping_mul(5).wrapping_add(0x52dc_e729);
        k2 = k2.wrapping_mul(C2);
        k2 = rotl64(k2, 33);
        k2 = k2.wrapping_mul(C1);
        h2 ^= k2;
        h2 = rotl64(h2, 31);
        h2 = h2.wrapping_add(h1);
        h2 = h2.wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }
    let mut k1 = 0u64;
    let mut k2 = 0u64;
    for (index, byte) in tail.iter().enumerate() {
        if index < 8 {
            k1 |= (*byte as u64) << (8 * index);
        } else {
            k2 |= (*byte as u64) << (8 * (index - 8));
        }
    }
    if !tail.is_empty() {
        if tail.len() > 8 {
            k2 = k2.wrapping_mul(C2);
            k2 = rotl64(k2, 33);
            k2 = k2.wrapping_mul(C1);
            h2 ^= k2;
        }
        k1 = k1.wrapping_mul(C1);
        k1 = rotl64(k1, 31);
        k1 = k1.wrapping_mul(C2);
        h1 ^= k1;
    }
    h1 ^= data.len() as u64;
    h2 ^= data.len() as u64;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    h1 = fmix64(h1);
    h2 = fmix64(h2);
    h1.wrapping_add(h2)
}

/// One named model key from the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedModel {
    pub name: String,
    pub key: u64,
}

/// Names with one of these words look like weapon attachments. The patterns
/// cover every part slot and part family, including ones with no shared game
/// mesh yet, so a host-provided catalog can add them without a code change.
pub const ATTACHMENT_KEYWORDS: &[&str] = &[
    "suppressor",
    "muzzle",
    "brake",
    "comp",
    "hider",
    "choke",
    "scope",
    "optic",
    "sight",
    "grip",
    "mag",
    "ammo",
    "barrel",
    "stock",
    "paint",
    "skin",
    "bipod",
    "bayonet",
    "laser",
    "flashlight",
    "launcher",
    "charm",
    "sling",
    "light",
];

/// Base attachment meshes from the shared GTA VI `data.rpf` catalog.
/// `w_at_sg_choke_01` is kept by the `choke` keyword; `w_at_rail` has no
/// attachment keyword, so the startup filter drops it.
pub const GAME_MODEL_NAMES: &[&str] = &[
    "w_at_pi_suppressor_01",
    "w_at_pi_suppressor_02",
    "w_at_pi_muzzle_01",
    "w_at_pi_muzzle_02",
    "w_at_pi_muzzle_03",
    "w_at_pi_optic_dot_01",
    "w_at_pi_optic_dot_02",
    "w_at_pi_optic_holo_01",
    "w_at_pi_optic_holo_02",
    "w_at_pi_flashlight_01",
    "w_at_pi_flashlight_02",
    "w_at_ar_muzzle_01",
    "w_at_ar_muzzle_02",
    "w_at_ar_muzzle_03",
    "w_at_ar_muzzle_04",
    "w_at_ar_mag_01a",
    "w_at_ar_mag_01b",
    "w_at_ar_mag_02a",
    "w_at_ar_mag_02b",
    "w_at_ar_mag_03a",
    "w_at_ar_mag_03b",
    "w_at_sr_suppressor_01",
    "w_at_sr_suppressor_02",
    "w_at_sr_muzzle_01",
    "w_at_sg_suppressor_01",
    "w_at_sg_choke_01",
    "w_at_sg_opticmount_01",
    "w_at_sg_flashlight_mount_01",
    "w_at_optic_scope_01",
    "w_at_optic_scope_02",
    "w_at_optic_scope_03",
    "w_at_optic_scope_04",
    "w_at_optic_scopeinner_01",
    "w_at_optic_holo_01",
    "w_at_optic_holo_02",
    "w_at_optic_dot_01",
    "w_at_optic_dot_02",
    "w_at_optic_dot_03",
    "w_at_optic_riser_01",
    "w_at_optic_riser_02",
    "w_at_optic_rail_01",
    "w_at_flashlight_torch_01",
    "w_at_flashlight_torch_02",
    "w_at_flashlight_mount_01",
    "w_at_flashlight_mount_02",
    "w_at_vertgrip_01",
    "w_at_vertgrip_02",
    "w_at_angledgrip_01",
    "w_at_ironsights_01",
    "w_at_ironsights_01a",
    "w_at_ironsights_01b",
    "w_at_suppressor_01",
    "w_at_suppressor_02",
    "w_at_pi_flashlight_01_b",
    "w_at_pi_flashlight_02_b",
    "w_at_pi_railplate_01",
    "w_at_ar_magpull_01",
    "w_at_ar_mag_01a_follower_01",
    "w_at_sg_choke_01_d01",
    "w_at_sg_follower_01",
    "w_at_sg_shellsaddle_01",
    "w_at_sg_rail_01",
    "w_at_angledgrip_02",
    "w_at_frontgrip_00",
    "w_at_railcover_01",
    "w_at_rail_bottom_01",
    "w_at_rail_bottom_02",
    "w_at_rail_side_01",
    "w_at_rail_side_02",
    "w_at_rail",
    "w_ammo_12g_01",
    "w_ammo_40mm_01",
    "w_ammo_50cal_pistol_01",
    "w_ammo_50cal_rifle_01",
    "w_ammo_556mm_01",
    "w_ammo_762mm_01",
];

/// What a collected game model is, used to keep the part-to-model review
/// honest. `Barrel` and `Stock` exist as groups but have zero collected names:
/// no barrel or stock mesh appears in the 76 GTA VI catalog names, in the
/// BBC-mods source, or in the repo config/docs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelGroup {
    Barrel,
    MuzzleDevice,
    Optic,
    Grip,
    Magazine,
    Stock,
    Ammo,
    CharmProp,
    SkinRail,
    Light,
    Weapon,
}

impl ModelGroup {
    pub fn name(self) -> &'static str {
        match self {
            ModelGroup::Barrel => "barrel",
            ModelGroup::MuzzleDevice => "muzzle device",
            ModelGroup::Optic => "optic",
            ModelGroup::Grip => "grip",
            ModelGroup::Magazine => "magazine",
            ModelGroup::Stock => "stock",
            ModelGroup::Ammo => "ammo",
            ModelGroup::CharmProp => "charm-sized prop",
            ModelGroup::SkinRail => "skin/rail",
            ModelGroup::Light => "light/laser",
            ModelGroup::Weapon => "weapon",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatalogGroup {
    pub group: ModelGroup,
    pub names: &'static [&'static str],
}

/// Every model name available without the game running: the 76 GTA VI
/// attachment/ammo names in `GAME_MODEL_NAMES` plus the 45 gun root model
/// names from the repo sound table. BBC-mods exposes no extra named model list
/// of its own. Names are grouped by their real visual kind; there are no true
/// barrel, stock, sling, charm or full-body paint models in this set.
pub const MODEL_CATALOG: &[CatalogGroup] = &[
    CatalogGroup {
        group: ModelGroup::Barrel,
        names: &[],
    },
    CatalogGroup {
        group: ModelGroup::MuzzleDevice,
        names: &[
            "w_at_pi_suppressor_01",
            "w_at_pi_suppressor_02",
            "w_at_pi_muzzle_01",
            "w_at_pi_muzzle_02",
            "w_at_pi_muzzle_03",
            "w_at_ar_muzzle_01",
            "w_at_ar_muzzle_02",
            "w_at_ar_muzzle_03",
            "w_at_ar_muzzle_04",
            "w_at_sr_suppressor_01",
            "w_at_sr_suppressor_02",
            "w_at_sr_muzzle_01",
            "w_at_sg_suppressor_01",
            "w_at_sg_choke_01",
            "w_at_sg_choke_01_d01",
            "w_at_suppressor_01",
            "w_at_suppressor_02",
        ],
    },
    CatalogGroup {
        group: ModelGroup::Optic,
        names: &[
            "w_at_pi_optic_dot_01",
            "w_at_pi_optic_dot_02",
            "w_at_pi_optic_holo_01",
            "w_at_pi_optic_holo_02",
            "w_at_optic_scope_01",
            "w_at_optic_scope_02",
            "w_at_optic_scope_03",
            "w_at_optic_scope_04",
            "w_at_optic_scopeinner_01",
            "w_at_optic_holo_01",
            "w_at_optic_holo_02",
            "w_at_optic_dot_01",
            "w_at_optic_dot_02",
            "w_at_optic_dot_03",
            "w_at_ironsights_01",
            "w_at_ironsights_01a",
            "w_at_ironsights_01b",
        ],
    },
    CatalogGroup {
        group: ModelGroup::Grip,
        names: &[
            "w_at_vertgrip_01",
            "w_at_vertgrip_02",
            "w_at_angledgrip_01",
            "w_at_angledgrip_02",
            "w_at_frontgrip_00",
        ],
    },
    CatalogGroup {
        group: ModelGroup::Magazine,
        names: &[
            "w_at_ar_mag_01a",
            "w_at_ar_mag_01b",
            "w_at_ar_mag_02a",
            "w_at_ar_mag_02b",
            "w_at_ar_mag_03a",
            "w_at_ar_mag_03b",
        ],
    },
    CatalogGroup {
        group: ModelGroup::Stock,
        names: &[],
    },
    CatalogGroup {
        group: ModelGroup::Ammo,
        names: &[
            "w_ammo_12g_01",
            "w_ammo_40mm_01",
            "w_ammo_50cal_pistol_01",
            "w_ammo_50cal_rifle_01",
            "w_ammo_556mm_01",
            "w_ammo_762mm_01",
        ],
    },
    CatalogGroup {
        group: ModelGroup::CharmProp,
        names: &[
            "w_at_ar_magpull_01",
            "w_at_ar_mag_01a_follower_01",
            "w_at_sg_follower_01",
            "w_at_pi_railplate_01",
        ],
    },
    CatalogGroup {
        group: ModelGroup::SkinRail,
        names: &[
            "w_at_sg_shellsaddle_01",
            "w_at_sg_rail_01",
            "w_at_sg_opticmount_01",
            "w_at_sg_flashlight_mount_01",
            "w_at_flashlight_mount_01",
            "w_at_flashlight_mount_02",
            "w_at_optic_riser_01",
            "w_at_optic_riser_02",
            "w_at_optic_rail_01",
            "w_at_railcover_01",
            "w_at_rail_bottom_01",
            "w_at_rail_bottom_02",
            "w_at_rail_side_01",
            "w_at_rail_side_02",
            "w_at_rail",
        ],
    },
    CatalogGroup {
        group: ModelGroup::Light,
        names: &[
            "w_at_pi_flashlight_01",
            "w_at_pi_flashlight_02",
            "w_at_pi_flashlight_01_b",
            "w_at_pi_flashlight_02_b",
            "w_at_flashlight_torch_01",
            "w_at_flashlight_torch_02",
        ],
    },
    CatalogGroup {
        group: ModelGroup::Weapon,
        names: &[
            "w_ar_adb_01",
            "w_ar_duke_01",
            "w_ar_hillinger_01",
            "w_ar_kozlov_01",
            "w_ar_vomfeuer_01",
            "w_lr_deever_01",
            "w_lr_flaregun_01",
            "w_lr_hauners_01",
            "w_lr_hillinger_01",
            "w_lr_speargun",
            "w_mg_adb_01",
            "w_mg_goodwin_01",
            "w_pi_duke_01",
            "w_pi_fairview_01",
            "w_pi_girardi_01",
            "w_pi_klose_01",
            "w_pi_schlamm_01",
            "w_pi_scorpio_01",
            "w_pi_shocker",
            "w_rv_duke_01",
            "w_rv_hawklittle_01",
            "w_rv_hawklittle_02",
            "w_rv_scorpio_01",
            "w_rv_wortham_01",
            "w_sg_fortune_01",
            "w_sg_girardi_01",
            "w_sg_goodwin_01",
            "w_sg_kozlov_01",
            "w_sg_masonkeen_01",
            "w_sg_shrewsbury_01",
            "w_smg_adb_01",
            "w_smg_bzi_01",
            "w_smg_deever_01",
            "w_smg_schlamm_01",
            "w_smg_vomfeuer_01",
            "w_smg_wortham_01",
            "w_smg_zhangwu_01",
            "w_sr_fairview_01",
            "w_sr_fairview_02",
            "w_sr_fortune_01",
            "w_sr_shrewsbury_01",
            "w_tr_hawklittle_01",
            "w_tr_hillinger_01",
            "w_tr_wortham_01",
            "w_tr_wortham_02",
        ],
    },
];

/// Group one collected model name by what it is.
pub fn model_catalog_group(name: &str) -> Option<ModelGroup> {
    MODEL_CATALOG
        .iter()
        .find(|group| group.names.contains(&name))
        .map(|group| group.group)
}

/// All collected model names, grouped, with no duplicates.
pub fn model_catalog_entries() -> Vec<(&'static str, ModelGroup)> {
    let mut out = Vec::new();
    for group in MODEL_CATALOG {
        for name in group.names {
            out.push((*name, group.group));
        }
    }
    out
}

/// Geometry fallback for every non-stock part: the closest existing game
/// model key among the 76 names in `GAME_MODEL_NAMES`, reviewed by kind first
/// and then by size. The game has no true barrel, stock, sling, charm, bipod,
/// laser or full-body paint mesh, so those slots use the least wrong model and
/// each row notes it. The shipped `config-attachment-models.toml` has the same
/// explicit mapping; this table keeps a missing or `auto` row working out of
/// the box.
pub const GEOMETRY_FALLBACK_MODELS: &[(&str, &str)] = &[
    // Muzzle: direct game models.
    ("muzzle.suppressor", "w_at_pi_suppressor_01"),
    ("muzzle.oilcan", "w_at_pi_suppressor_02"),
    ("muzzle.compensator", "w_at_pi_muzzle_01"),
    ("muzzle.brake", "w_at_ar_muzzle_01"),
    ("muzzle.flashhider", "w_at_ar_muzzle_02"),
    ("muzzle.choke", "w_at_sg_choke_01"),
    // Barrel: no barrel mesh exists. Use the closest round tube by length and
    // girth; these are still suppressor tubes, not true barrels.
    ("barrel.long", "w_at_sr_suppressor_02"),
    ("barrel.short", "w_at_suppressor_01"),
    ("barrel.heavy", "w_at_sg_suppressor_01"),
    ("barrel.light", "w_at_suppressor_02"),
    ("barrel.match", "w_at_sr_suppressor_01"),
    // Optics: direct game models.
    ("optic.reddot", "w_at_optic_dot_01"),
    ("optic.holo", "w_at_optic_holo_01"),
    ("optic.prism2x", "w_at_optic_scope_01"),
    ("optic.scope4x", "w_at_optic_scopeinner_01"),
    ("optic.scope8x", "w_at_optic_scope_02"),
    ("optic.thermal", "w_at_optic_scope_03"),
    ("optic.nightvision", "w_at_optic_scope_04"),
    ("optic.canted", "w_at_optic_dot_02"),
    ("optic.micro", "w_at_optic_dot_03"),
    // Underbarrel: vertical/angled/flashlight are direct. Bipod borrows the
    // second vertical grip stick, laser the compact pistol light box, sling
    // the small strap-like magazine pull loop instead of a shotgun choke.
    ("underbarrel.angled", "w_at_angledgrip_01"),
    ("underbarrel.vertical", "w_at_vertgrip_01"),
    ("underbarrel.bipod", "w_at_vertgrip_02"),
    ("underbarrel.laser", "w_at_pi_flashlight_01"),
    ("underbarrel.flashlight", "w_at_flashlight_torch_01"),
    ("underbarrel.sling", "w_at_ar_magpull_01"),
    // Laser: dedicated rail laser unit uses its own table row; this fallback
    // borrows the second pistol light body.
    ("laser.dbla", "w_at_pi_flashlight_02"),
    // Dedicated bipod, bayonet, flashlight and grenade launcher fallbacks.
    ("bipod.harris", "w_at_vertgrip_02"),
    ("bayonet.blade", "w_at_sg_suppressor_01"),
    ("flashlight.torch", "w_at_flashlight_torch_02"),
    ("grenade_launcher.m203", "w_at_sg_suppressor_01"),
    // Magazines: direct game models.
    ("magazine.extended", "w_at_ar_mag_01a"),
    ("magazine.drum", "w_at_ar_mag_02a"),
    ("magazine.quickdraw", "w_at_ar_mag_03a"),
    ("magazine.taped", "w_at_ar_mag_01b"),
    ("magazine.belt", "w_at_ar_mag_02b"),
    // Stock: the game has no stock model. Use skin/rail and grip pieces, not
    // magazines: shell saddle, front grip, shotgun optic mount, optic riser,
    // bottom rail, light mounts, side rails and choke tube.
    ("stock.heavy", "w_at_sg_shellsaddle_01"),
    ("stock.light", "w_at_frontgrip_00"),
    ("stock.folding", "w_at_sg_opticmount_01"),
    ("stock.riser", "w_at_optic_riser_01"),
    ("stock.skeleton", "w_at_optic_riser_02"),
    // Ammo: direct game models, one distinct caliber/model per part.
    ("ammo.ap", "w_ammo_50cal_rifle_01"),
    ("ammo.hollow", "w_ammo_50cal_pistol_01"),
    ("ammo.tracer", "w_ammo_556mm_01"),
    ("ammo.rubber", "w_ammo_12g_01"),
    ("ammo.subsonic", "w_ammo_762mm_01"),
    // Charm: two small hanging pieces, each part with its own top link and
    // pendant. Followers, a magazine loop, a cartridge, small rails, a riser
    // bar, a round muzzle cap and a choke ring stand in for made charms.
    ("charm.brass-olive", "w_at_sg_follower_01"),
    ("charm.spent-case", "w_at_ar_magpull_01"),
    ("charm.paracord", "w_at_rail_side_01"),
    ("charm.dogtag", "w_at_rail_bottom_02"),
    ("charm.medal", "w_at_optic_riser_02"),
    ("charm.shell", "w_at_sg_choke_01_d01"),
    // Paint: no full-body finish mesh exists. Each paint part uses a different
    // flat rail/panel piece so the six finishes no longer spawn one model.
    ("paint.olive", "w_at_railcover_01"),
    ("paint.worn", "w_at_rail_side_01"),
    ("paint.ranger", "w_at_rail_side_02"),
    ("paint.desert", "w_at_rail_bottom_01"),
    ("paint.night", "w_at_rail_bottom_02"),
    ("paint.rust", "w_at_sg_rail_01"),
];

/// How a part model binding was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelChoiceSource {
    /// A real row in `config-attachment-models.toml`.
    Table,
    /// The closest existing game geometry fallback for this part.
    GeometryFallback,
    /// A slot/name match from the live catalog.
    NameMatch,
}

/// A resolved part model plus where it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelChoice {
    pub model: NamedModel,
    pub source: ModelChoiceSource,
}

/// Small fixed guard: one part can never draw more game models than this.
pub const MAX_RECIPE_MODELS: usize = 6;

/// One parsed recipe row before model names are resolved against the catalog.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeModelSpec {
    pub model: String,
    pub offset: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: f32,
    pub tint: [f32; 4],
}

/// One real game model in a fitted part recipe. `offset`, `rotation` and
/// `scale` are local to the part mount point; `rotation` is a quaternion.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeModel {
    pub name: String,
    pub key: u64,
    pub offset: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: f32,
    pub tint: [f32; 4],
}

/// A complete resolved part recipe plus where it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeChoice {
    pub models: Vec<RecipeModel>,
    pub source: ModelChoiceSource,
}

pub fn default_tint() -> [f32; 4] {
    [1.0, 1.0, 1.0, 1.0]
}

pub fn identity_rotation() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

/// A plain file next to `config.toml` that maps each part id to one game
/// model name or 64-bit key. Edit one line and press F3 or restart.
pub const ATTACHMENT_MODELS_FILE: &str = "config-attachment-models.toml";

pub fn model_is_attachment_like(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ATTACHMENT_KEYWORDS
        .iter()
        .any(|keyword| lower.contains(keyword))
}

/// The key used while a part is fitted from its shipped GLB file rather than
/// a game catalog model. It is not a game model key; the runtime resolves the
/// engine model key separately when it spawns the part object.
pub fn local_part_key(item: &str) -> u64 {
    model_key64(&format!("bolt-on/assets/models/{item}.glb"))
}

/// The geometry fallback model name for one part id, if the part has one.
pub fn geometry_fallback_name(item: &str) -> Option<&'static str> {
    GEOMETRY_FALLBACK_MODELS
        .iter()
        .find(|(part, _)| *part == item)
        .map(|(_, name)| *name)
}

/// All model keys the host exposes with a name.
pub fn game_model_catalog() -> Vec<NamedModel> {
    GAME_MODEL_NAMES
        .iter()
        .map(|name| NamedModel {
            name: (*name).to_string(),
            key: model_key64(name),
        })
        .collect()
}

/// Keep only named models whose name contains an attachment word.
pub fn attachment_models(models: &[NamedModel]) -> Vec<NamedModel> {
    models
        .iter()
        .filter(|model| model_is_attachment_like(&model.name))
        .cloned()
        .collect()
}

fn part_aliases(part: &str) -> Vec<&'static str> {
    match part {
        "suppressor" => vec!["suppressor"],
        "oilcan" => vec!["suppressor", "supp"],
        "compensator" => vec!["compensator", "comp"],
        "brake" => vec!["brake"],
        "flashhider" => vec!["flashhider", "hider"],
        "reddot" => vec!["dot"],
        "holo" => vec!["holo"],
        "prism2x" => vec!["prism", "scope"],
        "scope4x" | "scope8x" => vec!["scope"],
        "thermal" => vec!["thermal", "scope"],
        "nightvision" => vec!["nightvision", "night", "scope"],
        "canted" => vec!["canted", "dot"],
        "micro" => vec!["micro", "dot"],
        "angled" => vec!["angledgrip", "angled", "grip"],
        "vertical" => vec!["vertgrip", "vertical", "vert", "grip"],
        "bipod" | "harris" => vec!["bipod"],
        "laser" => vec!["laser"],
        "flashlight" | "torch" => vec!["flashlight", "torch", "light"],
        "blade" => vec!["bayonet", "blade"],
        "m203" => vec!["launcher", "grenade", "m203"],
        "sling" => vec!["sling"],
        "extended" | "drum" | "quickdraw" | "taped" | "belt" => vec!["magazine", "mag"],
        "long" | "short" | "heavy" | "match" | "light" => vec!["barrel"],
        "folding" | "riser" | "skeleton" => vec!["stock"],
        "ap" | "hollow" | "tracer" | "rubber" | "subsonic" => vec!["ammo"],
        "olive" | "worn" | "ranger" | "desert" | "night" | "rust" => {
            vec!["paint", "skin"]
        }
        "brass-olive" | "spent-case" | "paracord" | "dogtag" | "medal" | "shell" => {
            vec!["charm"]
        }
        _ => Vec::new(),
    }
}

fn slot_aliases(slot: &str) -> Vec<&'static str> {
    match slot {
        "muzzle" => vec!["muzzle", "suppressor", "compensator", "brake", "hider"],
        "optic" => vec!["optic", "scope", "sight", "dot", "holo"],
        "underbarrel" => vec!["underbarrel"],
        "laser" => vec!["laser"],
        "bipod" => vec!["bipod"],
        "bayonet" => vec!["bayonet", "blade"],
        "flashlight" => vec!["flashlight", "torch", "light"],
        "grenade_launcher" => vec!["launcher", "grenade", "m203"],
        "magazine" => vec!["magazine", "mag"],
        "barrel" => vec!["barrel"],
        "stock" => vec!["stock"],
        "ammo" => vec!["ammo"],
        "charm" => vec!["charm"],
        "paint" => vec!["paint", "skin"],
        _ => Vec::new(),
    }
}

fn model_score(name: &str, slot: &str, item: &str) -> usize {
    let lower = name.to_ascii_lowercase();
    let part = item.rsplit('.').next().unwrap_or(item);
    let part_lower = part.to_ascii_lowercase();
    // Ammo part names carry no caliber, so slot-only matching would pick one
    // arbitrary cartridge for every ammo part. Bind ammo models by explicit
    // table row instead; `auto` leaves it on the logged code-shape fallback.
    if slot == "ammo" {
        return 0;
    }
    // Slot families without a shared mesh still need their own name pattern.
    // Avoid cross-slot matches such as a charm named `shell` taking an ammo
    // model, or paint `olive` taking a charm model.
    let specific = match slot {
        "charm" => vec!["charm"],
        "paint" => vec!["paint", "skin"],
        "barrel" => vec!["barrel"],
        "stock" => vec!["stock"],
        _ => Vec::new(),
    };
    let aliases = if specific.is_empty() {
        part_aliases(&part_lower)
    } else {
        specific
    };
    let mut score = 0usize;
    for (index, alias) in aliases.iter().enumerate() {
        if lower.contains(alias) {
            score += 100usize.saturating_sub(index * 10);
            break;
        }
    }
    for (index, alias) in slot_aliases(slot).iter().enumerate() {
        if lower.contains(alias) {
            score += 20usize.saturating_sub(index * 2);
            break;
        }
    }
    if slot.len() >= 3 && lower.contains(&slot.to_ascii_lowercase()) {
        score += 5;
    }
    score
}

/// Pick the closest matching attachment model by slot and part name.
/// Ties prefer the lower model name, so `_01` wins over `_02`.
pub fn match_attachment_model(
    slot: &str,
    item: &str,
    models: &[NamedModel],
) -> Option<NamedModel> {
    let mut best: Option<(usize, &NamedModel)> = None;
    for model in models {
        if !model_is_attachment_like(&model.name) {
            continue;
        }
        let score = model_score(&model.name, slot, item);
        if score == 0 {
            continue;
        }
        let replace = match best {
            None => true,
            Some((best_score, best_model)) => {
                score > best_score || (score == best_score && model.name < best_model.name)
            }
        };
        if replace {
            best = Some((score, model));
        }
    }
    best.map(|(_, model)| model.clone())
}

fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_quote = false;
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'"' {
            in_quote = !in_quote;
        } else if !in_quote && (byte == b'#' || byte == b';') {
            return &line[..index];
        }
        index += 1;
    }
    line
}

fn clean_token(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1].trim().to_string()
    } else {
        trimmed.to_string()
    }
}

fn bracket_balance(text: &str) -> i32 {
    let mut depth = 0i32;
    let mut in_quote = false;
    for byte in text.bytes() {
        match byte {
            b'"' => in_quote = !in_quote,
            b'[' | b'{' if !in_quote => depth += 1,
            b']' | b'}' if !in_quote => depth -= 1,
            _ => {}
        }
    }
    depth
}

fn clean_value(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1].trim().to_string()
    } else {
        trimmed.to_string()
    }
}

/// Parse the plain `config-attachment-models.toml` table. A row value is the
/// raw text on the right: a single model name/key, or an inline array of
/// recipe tables. Returns the mapping and a list of readable warnings.
pub fn parse_attachment_model_table(text: &str) -> (BTreeMap<String, String>, Vec<String>) {
    let mut table = BTreeMap::new();
    let mut warnings = Vec::new();
    let mut section: Option<String> = None;
    let lines: Vec<&str> = text.lines().collect();
    let mut index = 0usize;
    while index < lines.len() {
        let line_no = index + 1;
        let line = strip_comment(lines[index]).trim();
        if line.is_empty() {
            index += 1;
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let name = clean_token(&line[1..line.len() - 1]);
            section = (!name.is_empty() && name != "models").then_some(name);
            index += 1;
            continue;
        }
        let Some((left, right)) = line.split_once('=') else {
            warnings.push(format!(
                "attachment models line {}: expected \"part.id\" = \"model name\" or recipe array",
                line_no
            ));
            index += 1;
            continue;
        };
        let mut key = clean_token(left);
        if !key.contains('.') {
            if let Some(name) = &section {
                key = format!("{name}.{key}");
            }
        }
        if key.is_empty() || !key.contains('.') {
            warnings.push(format!(
                "attachment models line {}: bad part name `{key}`",
                line_no
            ));
            index += 1;
            continue;
        }
        let mut value = right.trim().to_string();
        while bracket_balance(&value) > 0 && index + 1 < lines.len() {
            index += 1;
            let next = strip_comment(lines[index]).trim();
            if !next.is_empty() {
                value.push(' ');
                value.push_str(next);
            }
        }
        let value = if value.starts_with('[') {
            value
        } else {
            clean_value(&value)
        };
        table.insert(key, value);
        index += 1;
    }
    (table, warnings)
}

fn split_top_level(text: &str, separator: u8) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut in_quote = false;
    for byte in text.bytes() {
        if byte == b'"' {
            in_quote = !in_quote;
            current.push(byte as char);
            continue;
        }
        if !in_quote {
            match byte {
                b'[' | b'{' => depth += 1,
                b']' | b'}' => depth -= 1,
                _ => {}
            }
            if byte == separator && depth == 0 {
                parts.push(current.trim().to_string());
                current.clear();
                continue;
            }
        }
        current.push(byte as char);
    }
    let tail = current.trim();
    if !tail.is_empty() {
        parts.push(tail.to_string());
    }
    parts
}

fn parse_number_list(text: &str, expected: usize) -> Result<Vec<f32>, String> {
    let trimmed = text.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .ok_or_else(|| format!("`{trimmed}` is not a [..] number list"))?;
    let values: Vec<f32> = split_top_level(inner, b',')
        .iter()
        .map(|part| {
            part.trim()
                .replace('_', "")
                .parse::<f32>()
                .map_err(|_| format!("`{part}` is not a number"))
        })
        .collect::<Result<_, _>>()?;
    if values.len() != expected {
        return Err(format!(
            "expected {expected} numbers, got {}",
            values.len()
        ));
    }
    if values.iter().any(|value| !value.is_finite()) {
        return Err("numbers must be finite".to_string());
    }
    Ok(values)
}

fn parse_tint_value(text: &str) -> Result<[f32; 4], String> {
    let trimmed = text.trim();
    if trimmed.starts_with('[') {
        let values = parse_number_list(trimmed, 4)
            .or_else(|_| parse_number_list(trimmed, 3).map(|mut values| {
                values.push(1.0);
                values
            }))?;
        if values.iter().any(|value| !value.is_finite()) {
            return Err("tint values must be finite".to_string());
        }
        return Ok([
            values[0].clamp(0.0, 1.0),
            values[1].clamp(0.0, 1.0),
            values[2].clamp(0.0, 1.0),
            values[3].clamp(0.0, 1.0),
        ]);
    }
    let clean = clean_value(trimmed);
    let hex = clean.trim_start_matches('#');
    if (hex.len() == 6 || hex.len() == 8) && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        let channel = |start: usize| -> f32 {
            let value = u8::from_str_radix(&hex[start..start + 2], 16).unwrap_or(255);
            value as f32 / 255.0
        };
        let alpha = if hex.len() == 8 { channel(6) } else { 1.0 };
        return Ok([channel(0), channel(2), channel(4), alpha]);
    }
    Err(format!("`{trimmed}` is not a tint [r, g, b, a] or #RRGGBB"))
}

fn normalize_quaternion(values: [f32; 4]) -> Result<[f32; 4], String> {
    let length = (values[0] * values[0]
        + values[1] * values[1]
        + values[2] * values[2]
        + values[3] * values[3])
        .sqrt();
    if !length.is_finite() || length < 1e-8 {
        return Err("rotation quaternion has zero length".to_string());
    }
    Ok([
        values[0] / length,
        values[1] / length,
        values[2] / length,
        values[3] / length,
    ])
}

fn parse_single_recipe_spec(text: &str) -> Result<RecipeModelSpec, String> {
    let model = clean_value(text);
    if model.is_empty() {
        return Err("empty model name".to_string());
    }
    if model.eq_ignore_ascii_case("auto") {
        return Err("auto is not a model recipe row".to_string());
    }
    Ok(RecipeModelSpec {
        model,
        offset: [0.0, 0.0, 0.0],
        rotation: identity_rotation(),
        scale: 1.0,
        tint: default_tint(),
    })
}

fn parse_inline_recipe_spec(text: &str) -> Result<RecipeModelSpec, String> {
    let trimmed = text.trim();
    let inner = trimmed
        .strip_prefix('{')
        .and_then(|value| value.strip_suffix('}'))
        .ok_or_else(|| format!("`{trimmed}` is not a {{ ... }} recipe model"))?;
    let mut spec = RecipeModelSpec {
        model: String::new(),
        offset: [0.0, 0.0, 0.0],
        rotation: identity_rotation(),
        scale: 1.0,
        tint: default_tint(),
    };
    for field in split_top_level(inner, b',') {
        let Some((left, right)) = field.split_once('=') else {
            return Err(format!("recipe field `{field}` has no ="));
        };
        let name = clean_token(left);
        let value = right.trim();
        match name.as_str() {
            "model" => {
                spec.model = clean_value(value);
                if spec.model.is_empty() {
                    return Err("recipe model field is empty".to_string());
                }
            }
            "offset" => {
                let values = parse_number_list(value, 3)?;
                spec.offset = [values[0], values[1], values[2]];
            }
            "rotation" => {
                let values = parse_number_list(value, 4)?;
                spec.rotation = normalize_quaternion([values[0], values[1], values[2], values[3]])?;
            }
            "scale" => {
                let value = value
                    .replace('_', "")
                    .parse::<f32>()
                    .map_err(|_| format!("recipe scale `{value}` is not a number"))?;
                if !value.is_finite() || value <= 0.0 {
                    return Err("recipe scale must be finite and above zero".to_string());
                }
                spec.scale = value;
            }
            "tint" => spec.tint = parse_tint_value(value)?,
            other => return Err(format!("unknown recipe field `{other}`")),
        }
    }
    if spec.model.is_empty() {
        return Err("recipe model row has no model field".to_string());
    }
    if spec.model.eq_ignore_ascii_case("auto") {
        return Err("auto is not a game model".to_string());
    }
    Ok(spec)
}

/// Parse one row value: either a plain single model name/key or a recipe
/// array `[ { model = "...", offset = [x, y, z], rotation = [x, y, z, w],
/// scale = 1.0, tint = [r, g, b, a] }, ... ]`. Single-model rows keep the
/// old defaults: zero offset, identity rotation, scale 1 and white tint.
pub fn parse_recipe_row(raw: &str) -> Result<Vec<RecipeModelSpec>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("empty model row".to_string());
    }
    let specs = if trimmed.starts_with('[') {
        let inner = trimmed
            .strip_prefix('[')
            .and_then(|value| value.strip_suffix(']'))
            .ok_or_else(|| "recipe array is missing its closing ]".to_string())?;
        if inner.trim().is_empty() {
            return Err("recipe array is empty".to_string());
        }
        let mut specs = Vec::new();
        for item in split_top_level(inner, b',') {
            if item.trim().is_empty() {
                continue;
            }
            specs.push(parse_inline_recipe_spec(&item)?);
        }
        specs
    } else {
        vec![parse_single_recipe_spec(trimmed)?]
    };
    if specs.is_empty() {
        return Err("recipe has no model rows".to_string());
    }
    if specs.len() > MAX_RECIPE_MODELS {
        return Err(format!(
            "recipe has {} models; the limit is {MAX_RECIPE_MODELS}",
            specs.len()
        ));
    }
    Ok(specs)
}

/// Load the model table next to `config.toml`. A missing file is fine: every
/// part then uses name matching. A missing row also uses name matching.
pub fn load_attachment_model_table(root: Option<&Path>) -> (BTreeMap<String, String>, Vec<String>) {
    let Some(root) = root else {
        return (BTreeMap::new(), Vec::new());
    };
    let path = root.join(ATTACHMENT_MODELS_FILE);
    if !path.is_file() {
        return (BTreeMap::new(), Vec::new());
    }
    match std::fs::read_to_string(&path) {
        Ok(text) => parse_attachment_model_table(&text),
        Err(error) => (
            BTreeMap::new(),
            vec![format!(
                "attachment models: cannot read {}: {error}",
                path.display()
            )],
        ),
    }
}

fn parse_hex_key(text: &str) -> Option<u64> {
    let clean = text.trim().replace('_', "");
    let hex = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X"))?;
    u64::from_str_radix(hex, 16).ok()
}

/// Resolve one part to a full recipe and say how it was chosen. An explicit
/// row wins; an empty row means no game model; an `auto` or missing row uses
/// the single-model geometry fallback from the 76-name catalog, then name
/// matching. A recipe row with an unknown model or more than the fixed model
/// cap resolves to `None`, so the runtime keeps its safe code-shape fallback.
pub fn resolve_attachment_recipe_choice(
    slot: &str,
    item: &str,
    models: &[NamedModel],
    table: &BTreeMap<String, String>,
) -> Option<RecipeChoice> {
    if let Some(choice) = table.get(item) {
        let choice = choice.trim();
        if choice.is_empty() {
            return None;
        }
        if !choice.eq_ignore_ascii_case("auto") {
            let specs = parse_recipe_row(choice).ok()?;
            let mut resolved = Vec::with_capacity(specs.len());
            for spec in specs {
                let model = if let Some(key) = parse_hex_key(&spec.model) {
                    models.iter().find(|model| model.key == key)
                } else {
                    models
                        .iter()
                        .find(|model| model.name.eq_ignore_ascii_case(&spec.model))
                }?;
                resolved.push(RecipeModel {
                    name: model.name.clone(),
                    key: model.key,
                    offset: spec.offset,
                    rotation: spec.rotation,
                    scale: spec.scale,
                    tint: spec.tint,
                });
            }
            return Some(RecipeChoice {
                models: resolved,
                source: ModelChoiceSource::Table,
            });
        }
    }
    if let Some(name) = geometry_fallback_name(item) {
        if let Some(model) = models
            .iter()
            .find(|model| model.name.eq_ignore_ascii_case(name))
        {
            return Some(RecipeChoice {
                models: vec![RecipeModel {
                    name: model.name.clone(),
                    key: model.key,
                    offset: [0.0, 0.0, 0.0],
                    rotation: identity_rotation(),
                    scale: 1.0,
                    tint: default_tint(),
                }],
                source: ModelChoiceSource::GeometryFallback,
            });
        }
    }
    match_attachment_model(slot, item, models).map(|model| RecipeChoice {
        models: vec![RecipeModel {
            name: model.name.clone(),
            key: model.key,
            offset: [0.0, 0.0, 0.0],
            rotation: identity_rotation(),
            scale: 1.0,
            tint: default_tint(),
        }],
        source: ModelChoiceSource::NameMatch,
    })
}

/// How many game models one part resolves to, for log summaries.
pub fn resolve_attachment_choice_count(
    slot: &str,
    item: &str,
    models: &[NamedModel],
    table: &BTreeMap<String, String>,
) -> Option<usize> {
    resolve_attachment_recipe_choice(slot, item, models, table)
        .map(|choice| choice.models.len())
}

/// Resolve one part to a game model and say how it was chosen. Kept for
/// callers that need only the first/primary model; a one-row recipe is the
/// same as the old single-model row.
pub fn resolve_attachment_model_choice(
    slot: &str,
    item: &str,
    models: &[NamedModel],
    table: &BTreeMap<String, String>,
) -> Option<ModelChoice> {
    let choice = resolve_attachment_recipe_choice(slot, item, models, table)?;
    let first = choice.models.into_iter().next()?;
    Some(ModelChoice {
        model: NamedModel {
            name: first.name,
            key: first.key,
        },
        source: choice.source,
    })
}

/// Resolve one part to a game model. An explicit row wins; an empty row means
/// no game model; an `auto` row or a missing row uses the geometry fallback
/// from the 76-name catalog, then name matching.
pub fn resolve_attachment_model(
    slot: &str,
    item: &str,
    models: &[NamedModel],
    table: &BTreeMap<String, String>,
) -> Option<NamedModel> {
    resolve_attachment_model_choice(slot, item, models, table).map(|choice| choice.model)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog_with(names: &[&str]) -> Vec<NamedModel> {
        names
            .iter()
            .map(|name| NamedModel {
                name: (*name).to_string(),
                key: model_key64(name),
            })
            .collect()
    }

    #[test]
    fn model_keys_match_published_gta_vi_hashes() {
        // Published Prefix Hash64 values from the GTA VI weapon catalog.
        assert_eq!(model_key64("w_at_pi"), 0x6992_3327_80B2_2FCE);
        assert_eq!(model_key64("w_at_ar"), 0x2930_30CC_2B06_65CC);
        assert_eq!(model_key64("w_at_rail"), 0x2584_DF5B_C608_0ACB);
        // Case and backslash folding.
        assert_eq!(model_key64("W_AT_PI"), model_key64("w_at_pi"));
        assert_eq!(model_key64("w_at\\pi"), model_key64("w_at/pi"));
        // Known attachment keys from the catalog names.
        assert_eq!(model_key64("w_at_pi_suppressor_01"), 0x70E9_9EEA_ABEE_0EC2);
        assert_eq!(model_key64("w_at_pi_suppressor_02"), 0x8C6D_4D18_F1E2_1EEA);
        assert_eq!(model_key64("w_at_ar_muzzle_01"), 0x5B73_7776_4C2D_77FB);
        assert_eq!(model_key64("w_at_optic_scope_01"), 0xD7B0_5D61_62DE_60B4);
    }

    #[test]
    fn catalog_keeps_only_attachment_names() {
        let all = game_model_catalog();
        assert!(all.iter().any(|model| model.name == "w_at_rail"));
        let kept = attachment_models(&all);
        assert!(kept.iter().all(|model| model_is_attachment_like(&model.name)));
        assert!(!kept.iter().any(|model| model.name == "w_at_rail"));
        assert!(kept.iter().any(|model| model.name == "w_at_sg_choke_01"));
        assert!(kept.iter().any(|model| model.name == "w_ammo_556mm_01"));
        assert!(kept.iter().any(|model| model.name == "w_at_frontgrip_00"));
        assert!(kept.iter().any(|model| model.name == "w_at_ironsights_01a"));
        for keyword in ATTACHMENT_KEYWORDS {
            assert!(
                model_is_attachment_like(&format!("w_at_test_{keyword}_01")),
                "keyword {keyword} is not accepted"
            );
        }
        assert!(!model_is_attachment_like("w_at_pi"));
    }

    #[test]
    fn name_matching_picks_suppressor_brake_scope_grip_and_mag() {
        let models = catalog_with(&[
            "w_at_pi_suppressor_01",
            "w_at_pi_muzzle_01",
            "w_at_optic_scope_01",
            "w_at_vertgrip_01",
            "w_at_angledgrip_01",
            "w_at_ar_mag_01a",
            "w_at_rail",
        ]);
        assert_eq!(
            match_attachment_model("muzzle", "muzzle.suppressor", &models)
                .unwrap()
                .name,
            "w_at_pi_suppressor_01"
        );
        let brake = match_attachment_model("muzzle", "muzzle.brake", &models).unwrap();
        assert!(brake.name.contains("muzzle"), "{}", brake.name);
        assert_eq!(
            match_attachment_model("optic", "optic.scope4x", &models)
                .unwrap()
                .name,
            "w_at_optic_scope_01"
        );
        assert_eq!(
            match_attachment_model("underbarrel", "underbarrel.vertical", &models)
                .unwrap()
                .name,
            "w_at_vertgrip_01"
        );
        assert_eq!(
            match_attachment_model("underbarrel", "underbarrel.angled", &models)
                .unwrap()
                .name,
            "w_at_angledgrip_01"
        );
        assert_eq!(
            match_attachment_model("magazine", "magazine.extended", &models)
                .unwrap()
                .name,
            "w_at_ar_mag_01a"
        );
        assert!(match_attachment_model("charm", "charm.paracord", &models).is_none());
    }

    #[test]
    fn name_matching_covers_barrel_stock_ammo_paint_bipod_laser_and_charm() {
        let models = catalog_with(&[
            "w_test_barrel_01",
            "w_test_stock_01",
            "w_ammo_12g_01",
            "w_ammo_556mm_01",
            "w_ammo_762mm_01",
            "w_test_paint_01",
            "w_test_bipod_01",
            "w_test_laser_01",
            "w_test_charm_01",
        ]);
        let pick = |slot: &str, item: &str| {
            match_attachment_model(slot, item, &models).map(|model| model.name)
        };
        assert_eq!(
            pick("barrel", "barrel.long").as_deref(),
            Some("w_test_barrel_01")
        );
        assert_eq!(
            pick("stock", "stock.heavy").as_deref(),
            Some("w_test_stock_01")
        );
        assert!(pick("ammo", "ammo.ap").is_none());
        assert_eq!(
            pick("paint", "paint.olive").as_deref(),
            Some("w_test_paint_01")
        );
        assert_eq!(
            pick("underbarrel", "underbarrel.bipod").as_deref(),
            Some("w_test_bipod_01")
        );
        assert_eq!(
            pick("underbarrel", "underbarrel.laser").as_deref(),
            Some("w_test_laser_01")
        );
        assert_eq!(
            pick("charm", "charm.shell").as_deref(),
            Some("w_test_charm_01")
        );
        // Real ammo models bind through an explicit table row.
        let ammo = catalog_with(&["w_ammo_12g_01", "w_ammo_556mm_01", "w_ammo_762mm_01"]);
        let mut table = BTreeMap::new();
        table.insert(
            "ammo.subsonic".to_string(),
            "w_ammo_762mm_01".to_string(),
        );
        assert_eq!(
            resolve_attachment_model("ammo", "ammo.subsonic", &ammo, &table)
                .unwrap()
                .name,
            "w_ammo_762mm_01"
        );
    }

    #[test]
    fn table_override_and_auto_row_work() {
        let models = catalog_with(&["w_at_pi_suppressor_01", "w_at_pi_suppressor_02"]);
        let (table, warnings) = parse_attachment_model_table(
            "# comment\n[models]\n\"muzzle.suppressor\" = \"w_at_pi_suppressor_02\"\n\"muzzle.oilcan\" = \"auto\"\n\"charm.paracord\" = \"\"\nbad line\n",
        );
        assert_eq!(warnings.len(), 1);
        assert_eq!(
            resolve_attachment_model("muzzle", "muzzle.suppressor", &models, &table)
                .unwrap()
                .name,
            "w_at_pi_suppressor_02"
        );
        assert_eq!(
            resolve_attachment_model("muzzle", "muzzle.oilcan", &models, &table)
                .unwrap()
                .name,
            "w_at_pi_suppressor_02"
        );
        assert!(resolve_attachment_model("charm", "charm.paracord", &models, &table).is_none());
    }

    #[test]
    fn geometry_fallbacks_cover_every_non_stock_part_from_the_76_names() {
        let catalog = game_model_catalog();
        assert_eq!(catalog.len(), 76);
        assert_eq!(catalog.iter().map(|model| &model.name).collect::<std::collections::BTreeSet<_>>().len(), 76);
        let mut mapped = std::collections::BTreeSet::new();
        for (item, name) in GEOMETRY_FALLBACK_MODELS {
            assert!(mapped.insert(*item), "duplicate fallback for {item}");
            assert!(
                GAME_MODEL_NAMES.contains(name),
                "{item}: fallback {name} is not one of the 76 game models"
            );
        }
        let empty = BTreeMap::new();
        for item in crate::catalogue::ITEMS {
            if crate::config::is_stock_item(item.id) {
                continue;
            }
            let choice = resolve_attachment_model_choice(item.slot, item.id, &catalog, &empty)
                .unwrap_or_else(|| panic!("{} has no geometry fallback", item.id));
            assert_eq!(
                choice.source,
                ModelChoiceSource::GeometryFallback,
                "{}",
                item.id
            );
            assert!(choice.model.key != 0, "{}: zero key", item.id);
            assert!(
                catalog.iter().any(|model| model.key == choice.model.key),
                "{}: key not in catalog",
                item.id
            );
        }
    }

    #[test]
    fn model_catalog_collects_all_names_without_duplicates() {
        assert_eq!(GAME_MODEL_NAMES.len(), 76);
        let entries = model_catalog_entries();
        assert_eq!(entries.len(), 76 + 45);
        let unique: std::collections::BTreeSet<&str> =
            entries.iter().map(|(name, _)| *name).collect();
        assert_eq!(unique.len(), entries.len());
        for name in GAME_MODEL_NAMES {
            assert!(
                model_catalog_group(name).is_some(),
                "{name} missing from the model catalog"
            );
        }
        let sound_source = include_str!("sound.rs");
        let weapons: Vec<&str> = entries
            .iter()
            .filter(|(_, group)| *group == ModelGroup::Weapon)
            .map(|(name, _)| *name)
            .collect();
        assert_eq!(weapons.len(), 45);
        for name in weapons {
            assert!(
                sound_source.contains(&format!("\"{name}\"")),
                "weapon catalog name {name} is not in sound.rs"
            );
        }
        let barrel = MODEL_CATALOG
            .iter()
            .find(|group| group.group == ModelGroup::Barrel)
            .unwrap();
        let stock = MODEL_CATALOG
            .iter()
            .find(|group| group.group == ModelGroup::Stock)
            .unwrap();
        assert!(barrel.names.is_empty(), "no true barrel models exist yet");
        assert!(stock.names.is_empty(), "no true stock models exist yet");
        assert_eq!(
            model_catalog_group("w_at_pi_suppressor_01"),
            Some(ModelGroup::MuzzleDevice)
        );
        assert_eq!(
            model_catalog_group("w_at_ar_magpull_01"),
            Some(ModelGroup::CharmProp)
        );
    }

    #[test]
    fn shipped_table_has_one_explicit_real_model_row_per_non_stock_part() {
        let catalog = game_model_catalog();
        let (table, warnings) =
            parse_attachment_model_table(include_str!("../../../config-attachment-models.toml"));
        assert!(warnings.is_empty(), "{warnings:?}");
        let non_stock: Vec<_> = crate::catalogue::ITEMS
            .iter()
            .filter(|item| !crate::config::is_stock_item(item.id))
            .collect();
        assert_eq!(non_stock.len(), 58);
        assert_eq!(table.len(), 58, "the table must hold only the 58 part rows");
        for item in non_stock {
            let row = table
                .get(item.id)
                .unwrap_or_else(|| panic!("{} missing from config-attachment-models.toml", item.id));
            let row = row.trim();
            assert!(!row.is_empty(), "{} has an empty row", item.id);
            assert!(
                !row.eq_ignore_ascii_case("auto"),
                "{} still says auto; every row must be explicit",
                item.id
            );
            let choice = resolve_attachment_model_choice(item.slot, item.id, &catalog, &table)
                .unwrap_or_else(|| panic!("{} did not resolve", item.id));
            assert_eq!(choice.source, ModelChoiceSource::Table, "{}", item.id);
            assert!(
                GAME_MODEL_NAMES.contains(&choice.model.name.as_str()),
                "{}: {} is not a real game model",
                item.id,
                choice.model.name
            );
            assert!(
                model_catalog_group(&choice.model.name).is_some(),
                "{}: {} is not in the model catalog",
                item.id,
                choice.model.name
            );
        }
        for stock in crate::catalogue::ITEMS
            .iter()
            .filter(|item| crate::config::is_stock_item(item.id))
        {
            assert!(!table.contains_key(stock.id), "{} must not have a row", stock.id);
        }
    }

    #[test]
    fn single_model_row_keeps_the_old_default_transform() {
        let specs = parse_recipe_row("w_at_pi_suppressor_01").unwrap();
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].model, "w_at_pi_suppressor_01");
        assert_eq!(specs[0].offset, [0.0, 0.0, 0.0]);
        assert_eq!(specs[0].rotation, identity_rotation());
        assert_eq!(specs[0].scale, 1.0);
        assert_eq!(specs[0].tint, default_tint());

        let models = catalog_with(&["w_at_pi_suppressor_01", "w_at_pi_suppressor_02"]);
        let mut table = BTreeMap::new();
        table.insert(
            "muzzle.suppressor".to_string(),
            "w_at_pi_suppressor_01".to_string(),
        );
        let choice =
            resolve_attachment_recipe_choice("muzzle", "muzzle.suppressor", &models, &table)
                .unwrap();
        assert_eq!(choice.source, ModelChoiceSource::Table);
        assert_eq!(choice.models.len(), 1);
        assert_eq!(choice.models[0].name, "w_at_pi_suppressor_01");
        assert_eq!(
            resolve_attachment_model("muzzle", "muzzle.suppressor", &models, &table),
            Some(models[0].clone())
        );
    }

    #[test]
    fn recipe_row_parses_offsets_rotation_scale_and_tints() {
        let row = "[\
            { model = \"w_at_sr_suppressor_02\", offset = [0.12, 0.0, -0.02], \
              rotation = [0.0, 0.0, 0.7071068, 0.7071068], scale = 0.5, tint = [0.2, 0.4, 0.6, 1.0] }, \
            { model = \"w_at_pi_railplate_01\", offset = [0.0, 0.02, 0.0], \
              rotation = [0.0, 0.0, 0.0, 2.0], scale = 0.25, tint = \"#ff8000\" }\
        ]";
        let specs = parse_recipe_row(row).unwrap();
        assert_eq!(specs.len(), 2);
        assert_eq!(specs[0].model, "w_at_sr_suppressor_02");
        assert_eq!(specs[0].offset, [0.12, 0.0, -0.02]);
        assert!((specs[0].rotation[2] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        assert!((specs[0].rotation[3] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        assert_eq!(specs[0].scale, 0.5);
        assert_eq!(specs[0].tint, [0.2, 0.4, 0.6, 1.0]);
        assert_eq!(specs[1].model, "w_at_pi_railplate_01");
        assert_eq!(specs[1].offset, [0.0, 0.02, 0.0]);
        assert_eq!(specs[1].rotation, identity_rotation());
        assert_eq!(specs[1].scale, 0.25);
        assert!((specs[1].tint[0] - 1.0).abs() < 1e-4);
        assert!((specs[1].tint[1] - 128.0 / 255.0).abs() < 1e-4);
        assert_eq!(specs[1].tint[2], 0.0);
        assert_eq!(specs[1].tint[3], 1.0);

        let models = catalog_with(&["w_at_sr_suppressor_02", "w_at_pi_railplate_01"]);
        let mut table = BTreeMap::new();
        table.insert("barrel.long".to_string(), row.to_string());
        let choice =
            resolve_attachment_recipe_choice("barrel", "barrel.long", &models, &table).unwrap();
        assert_eq!(choice.source, ModelChoiceSource::Table);
        assert_eq!(choice.models.len(), 2);
        assert_eq!(choice.models[0].key, model_key64("w_at_sr_suppressor_02"));
        assert_eq!(choice.models[0].offset, [0.12, 0.0, -0.02]);
        assert_eq!(choice.models[0].scale, 0.5);
        assert_eq!(choice.models[1].tint[0], 1.0);
    }

    #[test]
    fn table_parses_multiline_recipes_and_enforces_the_model_cap() {
        let text = "[models]\n\"barrel.long\" = [\n  { model = \"w_at_sr_suppressor_02\", offset = [0.1, 0.0, 0.0] },\n  { model = \"w_at_pi_muzzle_01\", scale = 0.4 },\n]\n";
        let (table, warnings) = parse_attachment_model_table(text);
        assert!(warnings.is_empty(), "{warnings:?}");
        let specs = parse_recipe_row(table.get("barrel.long").unwrap()).unwrap();
        assert_eq!(specs.len(), 2);
        assert_eq!(specs[0].offset, [0.1, 0.0, 0.0]);
        assert_eq!(specs[1].scale, 0.4);

        let six = format!(
            "[{}]",
            (0..MAX_RECIPE_MODELS)
                .map(|i| format!("{{ model = \"m{i}\", offset = [{i}, 0, 0] }}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        assert_eq!(parse_recipe_row(&six).unwrap().len(), MAX_RECIPE_MODELS);
        let seven = format!(
            "[{}]",
            (0..MAX_RECIPE_MODELS + 1)
                .map(|i| format!("{{ model = \"m{i}\" }}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let error = parse_recipe_row(&seven).unwrap_err();
        assert!(error.contains("limit is 6"), "{error}");
        assert!(parse_recipe_row("[]").is_err());
        assert!(parse_recipe_row("[{ model = \"m\", unknown = 1 }]").is_err());
        assert!(parse_recipe_row("[{ model = \"m\", rotation = [0, 0, 0, 0] }]").is_err());
        assert!(parse_recipe_row("[{ model = \"m\", scale = 0.0 }]").is_err());

        let models = catalog_with(&["m0", "m1", "m2", "m3", "m4", "m5", "m6"]);
        let mut table = BTreeMap::new();
        table.insert("barrel.long".to_string(), seven);
        assert!(resolve_attachment_recipe_choice("barrel", "barrel.long", &models, &table).is_none());
        let mut table = BTreeMap::new();
        table.insert(
            "barrel.long".to_string(),
            "[{ model = \"m0\" }, { model = \"missing\" }]".to_string(),
        );
        assert!(resolve_attachment_recipe_choice("barrel", "barrel.long", &models, &table).is_none());
    }

    #[test]
    fn shipped_composites_have_the_required_shape_and_paint_stays_single() {
        let catalog = game_model_catalog();
        let (table, warnings) =
            parse_attachment_model_table(include_str!("../../../config-attachment-models.toml"));
        assert!(warnings.is_empty());
        let choice = |slot: &str, item: &str| {
            resolve_attachment_recipe_choice(slot, item, &catalog, &table)
                .unwrap_or_else(|| panic!("{item} did not resolve"))
        };
        for item in ["barrel.long", "barrel.short", "barrel.heavy", "barrel.light", "barrel.match"] {
            let recipe = choice("barrel", item);
            assert_eq!(recipe.models.len(), 3, "{item}");
            assert!(recipe.models.iter().any(|m| m.name.contains("rail")), "{item} needs a rail piece");
            assert!(recipe.models.iter().any(|m| m.name.contains("muzzle")), "{item} needs a collar");
        }
        for item in ["stock.heavy", "stock.light", "stock.folding", "stock.riser", "stock.skeleton"] {
            let recipe = choice("stock", item);
            assert!(recipe.models.len() >= 3, "{item} needs butt plate and arms/frame");
            assert!(recipe.models.len() <= MAX_RECIPE_MODELS);
        }
        let bipod = choice("underbarrel", "underbarrel.bipod");
        assert_eq!(bipod.models.len(), 2);
        assert_eq!(bipod.models[0].offset[2], -bipod.models[1].offset[2]);
        assert!(bipod.models[0].offset[2] > 0.0);
        assert!((bipod.models[0].rotation[0] + bipod.models[1].rotation[0]).abs() < 1e-6);
        let laser = choice("underbarrel", "underbarrel.laser");
        assert_eq!(laser.models.len(), 2);
        assert!(laser.models.iter().any(|m| m.tint[0] > m.tint[1] + 0.2), "laser lens is red tinted");
        for item in ["charm.brass-olive", "charm.spent-case", "charm.paracord", "charm.dogtag", "charm.medal", "charm.shell"] {
            let recipe = choice("charm", item);
            assert!(recipe.models.len() >= 2 && recipe.models.len() <= 3, "{item}");
            for pair in recipe.models.windows(2) {
                assert!(pair[1].offset[1] < pair[0].offset[1], "{item} hangs downward");
            }
        }
        assert_eq!(choice("magazine", "magazine.drum").models.len(), 4);
        assert!(choice("magazine", "magazine.drum").models.iter().any(|m| m.offset[2] != 0.0));
        assert_eq!(choice("magazine", "magazine.belt").models.len(), 3);
        for item in ["paint.olive", "paint.worn", "paint.ranger", "paint.desert", "paint.night", "paint.rust"] {
            let recipe = choice("paint", item);
            assert_eq!(recipe.models.len(), 1, "{item} stays a single row");
            assert_eq!(recipe.models[0].tint, default_tint());
        }
    }
}
