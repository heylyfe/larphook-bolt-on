// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the shipped Sketchfab part GLBs: every mapped part resolves to a
//! valid file, a missing/corrupt file falls back to the code shape, and the
//! per-slot fit rule centres, turns forward and seats every part flush.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use bolt_on_mod::config::{family_allows, is_stock_item, parse_config};
use bolt_on_mod::editor::{EditorGun, EditorSession, PreviewSource};
use bolt_on_mod::glb::{
    load_part_model_bounds, part_model_path, part_models_present, validate_glb, AttachmentNode,
    GunModel,
};
use bolt_on_mod::model_key::{
    self, load_attachment_model_table, local_part_key, model_key64, MAX_RECIPE_MODELS,
};
use bolt_on_mod::shape::{self, GunBounds, RecipeModelBounds};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

const MAPPED: [&str; 48] = [
    "muzzle.suppressor",
    "muzzle.oilcan",
    "muzzle.compensator",
    "muzzle.brake",
    "muzzle.flashhider",
    "muzzle.choke",
    "barrel.long",
    "barrel.short",
    "barrel.heavy",
    "barrel.light",
    "barrel.match",
    "optic.reddot",
    "optic.holo",
    "optic.prism2x",
    "optic.scope4x",
    "optic.scope8x",
    "optic.thermal",
    "optic.nightvision",
    "optic.canted",
    "optic.micro",
    "underbarrel.angled",
    "underbarrel.vertical",
    "underbarrel.bipod",
    "underbarrel.laser",
    "underbarrel.flashlight",
    "underbarrel.sling",
    "laser.dbla",
    "magazine.extended",
    "magazine.drum",
    "magazine.quickdraw",
    "magazine.taped",
    "magazine.belt",
    "stock.heavy",
    "stock.light",
    "stock.folding",
    "stock.riser",
    "stock.skeleton",
    "ammo.ap",
    "ammo.hollow",
    "ammo.tracer",
    "ammo.rubber",
    "ammo.subsonic",
    "charm.brass-olive",
    "charm.spent-case",
    "charm.paracord",
    "charm.dogtag",
    "charm.medal",
    "charm.shell",
];

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "bolt-on-part-model-test-{}-{}-{}",
            std::process::id(),
            name,
            id
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn gun_box() -> GunBounds {
    GunBounds {
        min: [-0.15, -0.062, -0.023],
        max: [0.462, 0.045, 0.023],
    }
}

fn gun_model() -> GunModel {
    let mut nodes = BTreeMap::new();
    for (slot, translation) in [
        ("muzzle", [0.462, 0.006, 0.0]),
        ("barrel", [0.30, 0.006, 0.0]),
        ("optic", [0.01, 0.045, 0.0]),
        ("underbarrel", [0.22, -0.062, 0.0]),
        ("magazine", [0.0, -0.062, 0.0]),
        ("stock", [-0.15, 0.0, 0.0]),
        ("ammo", [-0.05, -0.062, 0.023]),
        ("charm", [-0.20, -0.062, 0.023]),
        ("paint", [0.0, 0.045, 0.0]),
        ("bipod", [0.17, -0.062, 0.0]),
        ("bayonet", [0.38, -0.062, 0.0]),
        ("flashlight", [0.25, -0.062, 0.0]),
        ("grenade_launcher", [0.28, -0.062, 0.0]),
    ] {
        nodes.insert(
            slot.to_string(),
            AttachmentNode {
                translation,
                ..AttachmentNode::default()
            },
        );
    }
    GunModel {
        bounds: gun_box(),
        nodes,
    }
}

fn session_for(temp: &TempDir, items: &str, part_bounds: BTreeMap<u64, GunBounds>) -> EditorSession {
    let text = format!(
        "family = \"rifle\"\nrounds = 30\n[items]\n{items}\n[gun_slots]\nassault-rifle = [\"muzzle\", \"barrel\", \"optic\", \"underbarrel\", \"magazine\", \"stock\", \"ammo\", \"charm\", \"paint\"]\n[guns]\n\"Duke 556\" = \"assault-rifle\"\n"
    );
    let path = temp.path().join("config.toml");
    fs::write(&path, &text).unwrap();
    let config = parse_config(&text).unwrap();
    let gun = EditorGun::new(
        "rifle",
        "Duke 556",
        Some(0x1234_5678_9ABC_DEF0),
        Some(gun_model()),
        PreviewSource::GameBounds,
        None,
    );
    EditorSession::new(
        config,
        Some(path),
        gun,
        model_key::game_model_catalog(),
        load_attachment_model_table(Some(&repo_root())).0,
        part_bounds,
    )
}

fn copy_part(temp: &TempDir, item: &str) {
    let dir = temp.path().join("assets/models");
    fs::create_dir_all(&dir).unwrap();
    fs::copy(
        repo_root().join(format!("assets/models/{item}.glb")),
        dir.join(format!("{item}.glb")),
    )
    .unwrap();
}

#[test]
fn every_mapped_part_resolves_to_a_valid_shipped_glb() {
    let root = repo_root();
    assert!(
        part_models_present(&root),
        "assets/models has no shipped part GLBs"
    );
    for item in MAPPED {
        let path = part_model_path(&root, item);
        assert!(path.is_file(), "{item}: missing {}", path.display());
        let info = validate_glb(&path).unwrap_or_else(|why| panic!("{item}: {why}"));
        assert!(info.file_len > 20, "{item}: empty GLB");
        let bounds = load_part_model_bounds(&root, item)
            .unwrap_or_else(|why| panic!("{item}: {why}"));
        assert!(bounds.is_sane(), "{item}: bad bounds {bounds:?}");
        let center = bounds.center();
        for axis in 0..3 {
            assert!(
                center[axis].abs() < 0.002,
                "{item}: not centred on axis {axis}: {center:?}"
            );
        }
        let spans = [
            bounds.max[0] - bounds.min[0],
            bounds.max[1] - bounds.min[1],
            bounds.max[2] - bounds.min[2],
        ];
        let longest = spans.iter().copied().fold(0.0f32, f32::max);
        let slot = item.split('.').next().unwrap();
        let (low, high) = match slot {
            "muzzle" => (0.04, 0.30),
            "barrel" => (0.15, 0.60),
            "optic" => (0.03, 0.45),
            "underbarrel" | "laser" => (0.04, 0.20),
            "magazine" => (0.08, 0.22),
            "stock" => (0.12, 0.30),
            "ammo" => (0.02, 0.09),
            "charm" => (0.03, 0.09),
            other => panic!("{item}: unexpected slot {other}"),
        };
        assert!(
            longest >= low && longest <= high,
            "{item}: longest span {longest} outside realistic slot range [{low}, {high}]"
        );
        let expected_axis = match item {
            "underbarrel.vertical" | "underbarrel.sling" | "magazine.extended"
            | "magazine.drum" | "magazine.quickdraw" | "magazine.taped" | "magazine.belt"
            | "ammo.ap" | "ammo.hollow" | "ammo.tracer" | "ammo.rubber" | "ammo.subsonic"
            | "charm.brass-olive" | "charm.spent-case" | "charm.paracord" | "charm.dogtag"
            | "charm.medal" | "charm.shell" => 1,
            _ => 0,
        };
        let dominant = (0..3).max_by(|&a, &b| spans[a].partial_cmp(&spans[b]).unwrap()).unwrap();
        assert_eq!(
            dominant, expected_axis,
            "{item}: dominant axis {dominant} is not the slot axis {expected_axis}: {spans:?}"
        );
    }
}

fn parse_numbers_after(text: &str, marker: &str) -> Vec<f32> {
    let at = text
        .find(marker)
        .unwrap_or_else(|| panic!("missing marker {marker}"))
        + marker.len();
    let open = text[at..]
        .find('[')
        .unwrap_or_else(|| panic!("missing [ after {marker}"))
        + at;
    let close = text[open + 1..]
        .find(']')
        .unwrap_or_else(|| panic!("missing ] after {marker}"))
        + open
        + 1;
    text[open + 1..close]
        .split(',')
        .map(|value| {
            value
                .trim()
                .parse::<f32>()
                .unwrap_or_else(|_| panic!("bad number `{value}` after {marker}"))
        })
        .collect()
}

fn model_proxy_bounds(catalog_text: &str, model: &str) -> GunBounds {
    let marker = format!("\"{model}\": {{");
    let start = catalog_text
        .find(&marker)
        .unwrap_or_else(|| panic!("{model}: missing from tools/parts-viewer/model-catalog.json"));
    let dims = parse_numbers_after(&catalog_text[start..], "\"dims\":");
    assert_eq!(dims.len(), 3, "{model}: dims");
    GunBounds {
        min: [-dims[0] / 2.0, -dims[1] / 2.0, -dims[2] / 2.0],
        max: [dims[0] / 2.0, dims[1] / 2.0, dims[2] / 2.0],
    }
}

fn gun_proxy_bounds(proxies_text: &str, family: &str) -> GunBounds {
    let marker = format!("\"{family}\": {{");
    let start = proxies_text
        .find(&marker)
        .unwrap_or_else(|| panic!("{family}: missing from tools/parts-viewer/gun-proxies.json"));
    let tail = &proxies_text[start..];
    let min = parse_numbers_after(tail, "\"min\":");
    let max = parse_numbers_after(tail, "\"max\":");
    assert_eq!(min.len(), 3, "{family}: min");
    assert_eq!(max.len(), 3, "{family}: max");
    GunBounds {
        min: [min[0], min[1], min[2]],
        max: [max[0], max[1], max[2]],
    }
}

#[test]
fn every_non_stock_part_has_a_valid_shipped_glb() {
    let root = repo_root();
    let mut count = 0usize;
    for item in bolt_on_mod::catalogue::ITEMS {
        if is_stock_item(item.id) {
            continue;
        }
        count += 1;
        let path = part_model_path(&root, item.id);
        assert!(path.is_file(), "{}: missing {}", item.id, path.display());
        let info = validate_glb(&path).unwrap_or_else(|why| panic!("{}: {why}", item.id));
        assert!(info.file_len > 20, "{}: empty GLB", item.id);
        let bounds = load_part_model_bounds(&root, item.id)
            .unwrap_or_else(|why| panic!("{}: {why}", item.id));
        assert!(bounds.is_sane(), "{}: bad bounds {bounds:?}", item.id);
    }
    assert_eq!(count, 58, "non-stock parts");
}

#[test]
fn every_shipped_part_recipe_passes_the_clamps_on_every_compatible_family() {
    let catalog = model_key::game_model_catalog();
    let (table, warnings) = load_attachment_model_table(Some(&repo_root()));
    assert!(warnings.is_empty(), "{warnings:?}");
    let catalog_text =
        fs::read_to_string(repo_root().join("tools/parts-viewer/model-catalog.json")).unwrap();
    let proxies_text =
        fs::read_to_string(repo_root().join("tools/parts-viewer/gun-proxies.json")).unwrap();
    let families = ["pistol", "smg", "rifle", "sniper", "lmg", "shotgun"];
    let mut parts = 0usize;
    let mut fits = 0usize;
    let mut models = 0usize;
    for item in bolt_on_mod::catalogue::ITEMS {
        if is_stock_item(item.id) {
            continue;
        }
        parts += 1;
        let choice = model_key::resolve_attachment_recipe_choice(
            item.slot,
            item.id,
            &catalog,
            &table,
        )
        .unwrap_or_else(|| panic!("{}: recipe did not resolve", item.id));
        assert!(!choice.models.is_empty(), "{}: empty recipe", item.id);
        assert!(
            choice.models.len() <= MAX_RECIPE_MODELS,
            "{}: recipe has {} models",
            item.id,
            choice.models.len()
        );
        for family in families {
            if !family_allows(item.slot, family) {
                continue;
            }
            let gun = gun_proxy_bounds(&proxies_text, family);
            let mut items = BTreeMap::new();
            items.insert(item.slot.to_string(), item.id.to_string());
            let (mut placed, _) = shape::place_parts(&gun, &BTreeMap::new(), &items);
            assert_eq!(placed.len(), 1, "{} on {family}", item.id);
            let mut pieces = Vec::with_capacity(choice.models.len());
            for model in &choice.models {
                pieces.push(RecipeModelBounds {
                    name: model.name.clone(),
                    key: model.key,
                    offset: model.offset,
                    rotation: model.rotation,
                    scale: model.scale,
                    tint: model.tint,
                    bounds: model_proxy_bounds(&catalog_text, &model.name),
                });
            }
            let placement = &mut placed[0];
            shape::fit_part_recipe_checked(placement, &gun, &pieces)
                .unwrap_or_else(|why| panic!("{} on {family}: {why}", item.id));
            let (low, high) = shape::slot_scale_limits(item.slot);
            assert!(
                placement
                    .scale
                    .iter()
                    .all(|value| value.is_finite() && *value >= low - 1e-5 && *value <= high + 1e-5),
                "{} on {family}: scale {:?} outside [{low}, {high}]",
                item.id,
                placement.scale
            );
            assert_eq!(
                placement.recipe.len(),
                choice.models.len(),
                "{} on {family}: recipe pieces",
                item.id
            );
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for piece in &placement.recipe {
                assert!(
                    piece
                        .scale
                        .iter()
                        .all(|value| value.is_finite() && *value > 0.0),
                    "{} on {family}: bad piece scale",
                    item.id
                );
                let bounds = shape::placed_model_bounds(placement, piece);
                for axis in 0..3 {
                    min[axis] = min[axis].min(bounds.min[axis]);
                    max[axis] = max[axis].max(bounds.max[axis]);
                }
            }
            let mount = match item.slot {
                "muzzle" | "barrel" => (0, min[0]),
                "stock" => (0, max[0]),
                "optic" | "paint" => (1, min[1]),
                _ => (1, max[1]),
            };
            let anchor = placement.anchor[mount.0];
            assert!(
                (mount.1 - anchor).abs() < 2e-3,
                "{} on {family}: mounting face {} is not at anchor {anchor}",
                item.id,
                mount.1
            );
            fits += 1;
            models += choice.models.len();
        }
        assert!(
            families.iter().any(|family| family_allows(item.slot, family)),
            "{}: no family allows slot {}",
            item.id,
            item.slot
        );
    }
    assert_eq!(parts, 58, "non-stock parts");
    assert!(fits > 200, "only {fits} family fits checked");
    println!("recipe clamp proof: {parts} parts, {fits} fits, {models} recipe models");
}

#[test]
fn no_two_parts_in_a_slot_share_a_model_key_and_offset() {
    let (table, warnings) = load_attachment_model_table(Some(&repo_root()));
    assert!(warnings.is_empty(), "{warnings:?}");
    let mut by_slot: BTreeMap<&str, Vec<(&str, Vec<model_key::RecipeModelSpec>)>> = BTreeMap::new();
    for item in bolt_on_mod::catalogue::ITEMS {
        if is_stock_item(item.id) {
            continue;
        }
        let raw = table
            .get(item.id)
            .unwrap_or_else(|| panic!("{}: missing recipe row", item.id));
        let specs = model_key::parse_recipe_row(raw)
            .unwrap_or_else(|why| panic!("{}: {why}", item.id));
        by_slot.entry(item.slot).or_default().push((item.id, specs));
    }
    let signature = |specs: &[model_key::RecipeModelSpec]| -> Vec<String> {
        let mut rows: Vec<String> = specs
            .iter()
            .map(|spec| {
                format!(
                    "{}:{:?}:{:?}:{:.6}:{:?}",
                    spec.model, spec.offset, spec.rotation, spec.scale, spec.tint
                )
            })
            .collect();
        rows.sort();
        rows
    };
    assert_eq!(by_slot.len(), 14, "expected fourteen attachment slots");
    for (slot, parts) in &by_slot {
        for left in 0..parts.len() {
            for right in left + 1..parts.len() {
                let (left_id, left_specs) = &parts[left];
                let (right_id, right_specs) = &parts[right];
                assert_ne!(
                    signature(left_specs),
                    signature(right_specs),
                    "{left_id} and {right_id} in slot {slot} have identical game model recipes"
                );
                for left_spec in left_specs {
                    for right_spec in right_specs {
                        let same_key =
                            model_key64(&left_spec.model) == model_key64(&right_spec.model);
                        let same_offset = (0..3).all(|axis| {
                            (left_spec.offset[axis] - right_spec.offset[axis]).abs() < 1e-6
                        });
                        assert!(
                            !(same_key && same_offset),
                            "{left_id} and {right_id} in slot {slot} both spawn {} at offset {:?}",
                            left_spec.model,
                            left_spec.offset
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn every_shipped_part_resolves_to_a_renderable_game_model() {
    let catalog = model_key::game_model_catalog();
    assert_eq!(catalog.len(), 76);
    let (table, warnings) = load_attachment_model_table(Some(&repo_root()));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(table.len(), 58);
    for item in bolt_on_mod::catalogue::ITEMS {
        if bolt_on_mod::config::is_stock_item(item.id) {
            continue;
        }
        assert!(
            table.contains_key(item.id),
            "{}: no row in config-attachment-models.toml",
            item.id
        );
        for source in [table.clone(), BTreeMap::new()] {
            let choice = model_key::resolve_attachment_model_choice(
                item.slot,
                item.id,
                &catalog,
                &source,
            )
            .unwrap_or_else(|| panic!("{}: no game model", item.id));
            assert!(
                catalog.iter().any(|model| model.key == choice.model.key),
                "{}: {} is not in the 76-name catalog",
                item.id,
                choice.model.name
            );
            assert!(choice.model.key != 0, "{}: zero key", item.id);
        }
    }
}

#[test]
fn shipped_part_glbs_never_override_the_game_model_preview() {
    let temp = TempDir::new("glb-ignored");
    copy_part(&temp, "muzzle.suppressor");
    fs::write(
        temp.path().join("assets/models/charm.paracord.glb"),
        b"not a glb file at all",
    )
    .unwrap();
    let game_box = GunBounds {
        min: [-0.12, -0.03, -0.03],
        max: [0.13, 0.03, 0.03],
    };
    let mut part_bounds = BTreeMap::new();
    part_bounds.insert(model_key64("w_at_pi_suppressor_01"), game_box);
    part_bounds.insert(model_key64("w_at_rail_side_01"), game_box);
    let mut session = session_for(
        &temp,
        "muzzle = \"muzzle.suppressor\"\ncharm = \"charm.paracord\"\n",
        part_bounds,
    );
    let placements = session.placements();
    let muzzle = placements
        .iter()
        .find(|part| part.slot == "muzzle")
        .unwrap();
    assert_eq!(muzzle.model_name.as_deref(), Some("w_at_pi_suppressor_01"));
    assert_eq!(muzzle.model_key, Some(model_key64("w_at_pi_suppressor_01")));
    assert_ne!(
        muzzle.model_key,
        Some(local_part_key("muzzle.suppressor"))
    );
    let charm = placements
        .iter()
        .find(|part| part.slot == "charm")
        .unwrap();
    assert_eq!(charm.model_name.as_deref(), Some("w_at_rail_side_01"));
    assert_eq!(charm.model_key, Some(model_key64("w_at_rail_side_01")));

    session.select_slot_name("charm");
    let detail = session.selected_detail();
    assert!(
        detail.contains("game model w_at_rail_side_01"),
        "{detail}"
    );
    assert!(!detail.contains("GLB"), "{detail}");
    let preview = session.preview_parts();
    let charm_preview = preview.iter().find(|part| part.slot == "charm").unwrap();
    assert_eq!(
        charm_preview.model_bounds,
        Some(game_box),
        "preview uses LookupModelByKey bounds, not the GLB file"
    );
    assert!(charm_preview.uses_game_model());
    let contact = shape::model_contact_local(charm, &game_box);
    assert!(contact.iter().all(|v| v.abs() < 1e-4), "{contact:?}");

    // A corrupt GLB is still reported by the asset validator, but it does not
    // break the game model preview.
    let err = load_part_model_bounds(temp.path(), "charm.paracord").unwrap_err();
    assert!(err.contains("not a binary glTF"), "{err}");
}

#[test]
fn per_slot_fit_maths_centres_points_forward_and_sits_flush() {
    let anchors = [
        "muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo", "charm",
    ];
    let forward_part = GunBounds {
        min: [-0.03, -0.02, -0.18],
        max: [0.03, 0.02, 0.18],
    };
    let hanging_part = GunBounds {
        min: [-0.04, -0.15, -0.02],
        max: [0.04, 0.15, 0.02],
    };
    let gun = gun_box();
    for slot in anchors {
        let mut nodes = BTreeMap::new();
        let anchor = [0.35, -0.02, 0.01];
        nodes.insert(
            slot.to_string(),
            AttachmentNode {
                translation: anchor,
                ..AttachmentNode::default()
            },
        );
        let mut items = BTreeMap::new();
        items.insert(slot.to_string(), format!("{slot}.test"));
        let (mut placed, _) = shape::place_parts(&gun, &nodes, &items);
        let part = if slot == "charm" {
            hanging_part
        } else {
            forward_part
        };
        let before = placed[0].clone();
        shape::fit_part_model_checked(
            &mut placed[0],
            &gun,
            &part,
            format!("assets/models/{slot}.test.glb"),
            model_key64("test-model"),
        )
        .unwrap_or_else(|why| panic!("{slot}: {why}"));
        assert_ne!(placed[0].rotation, before.rotation, "{slot}: no slot rotation");
        let q = placed[0].rotation;
        let q_len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        assert!((q_len - 1.0).abs() < 1e-4, "{slot}: not a unit quaternion");

        let rotated = shape::rotated_bounds(&part, q);
        let spans = [
            rotated.max[0] - rotated.min[0],
            rotated.max[1] - rotated.min[1],
            rotated.max[2] - rotated.min[2],
        ];
        match slot {
            "charm" => assert!(
                spans[1] >= spans[0] && spans[1] >= spans[2],
                "{slot}: charm not hanging on its long axis: {spans:?}"
            ),
            _ => assert!(
                spans[0] >= spans[1] && spans[0] >= spans[2],
                "{slot}: long axis not forward: {spans:?}"
            ),
        }

        let contact = shape::model_contact_local(&placed[0], &part);
        for axis in 0..3 {
            assert!(
                contact[axis].abs() < 1e-4,
                "{slot}: gap or off-centre on axis {axis}: {contact:?}"
            );
        }

        let scale = placed[0].scale;
        assert!(scale.iter().all(|v| v.is_finite() && *v > 0.0), "{slot}: {scale:?}");
        let origin = [
            placed[0].anchor[0] + placed[0].local_origin[0],
            placed[0].anchor[1] + placed[0].local_origin[1],
            placed[0].anchor[2] + placed[0].local_origin[2],
        ];
        let min = [
            origin[0] + rotated.min[0] * scale[0],
            origin[1] + rotated.min[1] * scale[1],
            origin[2] + rotated.min[2] * scale[2],
        ];
        let max = [
            origin[0] + rotated.max[0] * scale[0],
            origin[1] + rotated.max[1] * scale[1],
            origin[2] + rotated.max[2] * scale[2],
        ];
        let (contact_axis, contact_coord) = match slot {
            "muzzle" | "barrel" => (0, min[0] - anchor[0]),
            "stock" => (0, max[0] - anchor[0]),
            "optic" => (1, min[1] - anchor[1]),
            _ => (1, max[1] - anchor[1]),
        };
        assert!(
            contact_coord.abs() < 1e-4,
            "{slot}: mounting face is not flush: {contact_coord}"
        );
        for axis in 0..3 {
            if axis == contact_axis {
                continue;
            }
            let center = (min[axis] + max[axis]) / 2.0;
            assert!(
                (center - anchor[axis]).abs() < 1e-4,
                "{slot}: not centred on axis {axis}: {center} vs {}",
                anchor[axis]
            );
        }
        match slot {
            "muzzle" | "barrel" => assert!(max[0] > anchor[0], "{slot}: not forward"),
            "stock" => assert!(min[0] < anchor[0], "{slot}: not backward"),
            "optic" => assert!(max[1] > anchor[1], "{slot}: not on top"),
            _ => assert!(min[1] < anchor[1], "{slot}: not hanging down"),
        }
    }

    // An oversized model now clamps to the muzzle minimum and still sits flush.
    let mut items = BTreeMap::new();
    items.insert("muzzle".to_string(), "muzzle.suppressor".to_string());
    let (mut placed, _) = shape::place_parts(&gun, &BTreeMap::new(), &items);
    let huge = GunBounds {
        min: [-500_000.0, -500_000.0, -500_000.0],
        max: [500_000.0, 500_000.0, 500_000.0],
    };
    shape::fit_part_model_checked(
        &mut placed[0],
        &gun,
        &huge,
        "huge".to_string(),
        model_key64("huge"),
    )
    .unwrap();
    assert_eq!(placed[0].scale, [0.25, 0.25, 0.25]);
    let contact = shape::model_contact_local(&placed[0], &huge);
    assert!(
        contact.iter().all(|value| value.abs() < 1e-4),
        "huge model is not flush: {contact:?}"
    );
}

#[test]
fn slot_rotation_composes_with_the_slot_bone() {
    use bolt_on_mod::attach;
    use bolt_on_mod::host::GunPose;

    let bone = GunPose {
        right: [0.0, 1.0, 0.0],
        forward: [-1.0, 0.0, 0.0],
        up: [0.0, 0.0, 1.0],
        position: [10.0, 20.0, 30.0],
        scale: [1.0, 1.0, 1.0],
    };
    let part = GunBounds {
        min: [-0.03, -0.02, -0.18],
        max: [0.03, 0.02, 0.18],
    };
    let gun = gun_box();
    let mut nodes = BTreeMap::new();
    nodes.insert(
        "muzzle".to_string(),
        AttachmentNode {
            translation: [0.462, 0.006, 0.0],
            ..AttachmentNode::default()
        },
    );
    let mut items = BTreeMap::new();
    items.insert("muzzle".to_string(), "muzzle.suppressor".to_string());
    let (mut placed, _) = shape::place_parts(&gun, &nodes, &items);
    shape::fit_part_model_checked(&mut placed[0], &gun, &part, "part.glb".to_string(), 7).unwrap();
    assert_ne!(placed[0].rotation, [0.0, 0.0, 0.0, 1.0]);
    let pose = attach::place_on_bone(&bone, &placed[0]);
    assert!(attach::pose_is_sane(&pose), "{pose:?}");
    let axes = shape::rotation_axes(placed[0].rotation);
    let expected = |v: [f32; 3]| {
        [
            bone.right[0] * v[0] + bone.forward[0] * v[1] + bone.up[0] * v[2],
            bone.right[1] * v[0] + bone.forward[1] * v[1] + bone.up[1] * v[2],
            bone.right[2] * v[0] + bone.forward[2] * v[1] + bone.up[2] * v[2],
        ]
    };
    for axis in 0..3 {
        assert!((pose.right[axis] - expected(axes[0])[axis]).abs() < 1e-5);
        assert!((pose.forward[axis] - expected(axes[1])[axis]).abs() < 1e-5);
        assert!((pose.up[axis] - expected(axes[2])[axis]).abs() < 1e-5);
    }
    assert_eq!(pose.scale, placed[0].scale);
    let matrix = attach::matrix_from_bone(&pose);
    assert_eq!(matrix.right[3], 0.0);
    assert_eq!(matrix.forward[3], 0.0);
    assert_eq!(matrix.up[3], 0.0);
}

#[test]
fn editor_preview_uses_the_same_game_fitted_bounds_as_the_runtime() {
    let temp = TempDir::new("editor");
    // High-detail GLBs may sit in the install for the offline viewer; the game
    // editor must still preview the fitted stock game models rather than GLB bounds.
    copy_part(&temp, "muzzle.suppressor");
    copy_part(&temp, "stock.light");
    copy_part(&temp, "optic.scope8x");
    let game_box = GunBounds {
        min: [-0.12, -0.03, -0.03],
        max: [0.13, 0.03, 0.03],
    };
    let mut part_bounds = BTreeMap::new();
    for key in [
        model_key64("w_at_pi_suppressor_01"),
        model_key64("w_at_frontgrip_00"),
        model_key64("w_at_optic_scope_02"),
    ] {
        part_bounds.insert(key, game_box);
    }
    let session = session_for(
        &temp,
        "muzzle = \"muzzle.suppressor\"\nstock = \"stock.light\"\noptic = \"optic.scope8x\"\n",
        part_bounds,
    );
    let placements = session.placements();
    let parts = session.preview_parts();
    assert_eq!(placements.len(), 3);
    assert_eq!(parts.len(), 3);
    let gun = session.gun.bounds.unwrap();
    for placement in &placements {
        assert!(
            placement
                .model_name
                .as_deref()
                .is_some_and(|name| name.starts_with("w_") && !name.starts_with("w_test_")),
            "{placement:?}"
        );
        let part = parts
            .iter()
            .find(|part| part.slot == placement.slot)
            .unwrap();
        assert!(part.uses_game_model(), "{part:?}");
        assert_eq!(part.model_bounds, Some(game_box), "{}", placement.slot);
        let bounds = game_box;
        let rotated = shape::rotated_bounds(&bounds, placement.rotation);
        let origin = [
            placement.anchor[0] + placement.local_origin[0],
            placement.anchor[1] + placement.local_origin[1],
            placement.anchor[2] + placement.local_origin[2],
        ];
        for (axis, origin_axis) in origin.iter().enumerate() {
            let min = *origin_axis + rotated.min[axis] * placement.scale[axis];
            let max = *origin_axis + rotated.max[axis] * placement.scale[axis];
            assert!((part.min[axis] - min).abs() < 1e-4, "{} min {axis}", placement.slot);
            assert!((part.max[axis] - max).abs() < 1e-4, "{} max {axis}", placement.slot);
        }
        let contact = shape::model_contact_local(placement, &bounds);
        assert!(contact.iter().all(|v| v.abs() < 1e-4), "{contact:?}");
    }
    let muzzle = parts.iter().find(|part| part.slot == "muzzle").unwrap();
    assert!((muzzle.min[0] - gun.max[0]).abs() < 1e-4);
    let stock = parts.iter().find(|part| part.slot == "stock").unwrap();
    assert!((stock.max[0] - gun.min[0]).abs() < 1e-4);
    let optic = parts.iter().find(|part| part.slot == "optic").unwrap();
    assert!((optic.min[1] - gun.max[1]).abs() < 1e-4);
}
