// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the shipped Sketchfab part GLBs: every mapped part resolves to a
//! valid file, a missing/corrupt file falls back to the code shape, and the
//! per-slot fit rule centres, turns forward and seats every part flush.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use bolt_on_mod::config::parse_config;
use bolt_on_mod::editor::{EditorGun, EditorSession, PreviewSource};
use bolt_on_mod::glb::{
    load_part_model_bounds, part_model_path, part_models_present, validate_glb, AttachmentNode,
    GunModel,
};
use bolt_on_mod::model_key::{self, load_attachment_model_table, local_part_key, model_key64};
use bolt_on_mod::shape::{self, GunBounds, ShapeKind};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

const MAPPED: [&str; 47] = [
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
                center[axis].abs() < 0.05,
                "{item}: not centred on axis {axis}: {center:?}"
            );
        }
        let spans = [
            bounds.max[0] - bounds.min[0],
            bounds.max[1] - bounds.min[1],
            bounds.max[2] - bounds.min[2],
        ];
        let longest = spans.iter().copied().fold(0.0f32, f32::max);
        assert!(
            (longest - 1.0).abs() < 0.05,
            "{item}: normalized longest span is {longest}"
        );
    }
}

#[test]
fn missing_or_corrupt_part_file_falls_back_to_the_code_shape() {
    let temp = TempDir::new("fallback");
    copy_part(&temp, "muzzle.suppressor");
    // underbarrel.vertical has an explicit game-model row too. With part GLBs
    // installed, its missing file must still fall back to the code shape.
    let mut part_bounds = BTreeMap::new();
    part_bounds.insert(
        model_key64("w_at_vertgrip_01"),
        GunBounds {
            min: [-0.12, -0.03, -0.03],
            max: [0.13, 0.03, 0.03],
        },
    );
    let mut session = session_for(
        &temp,
        "muzzle = \"muzzle.suppressor\"\nunderbarrel = \"underbarrel.vertical\"\ncharm = \"charm.paracord\"\n",
        part_bounds,
    );
    let placements = session.placements();
    let muzzle = placements
        .iter()
        .find(|part| part.slot == "muzzle")
        .unwrap();
    assert_eq!(
        muzzle.model_name.as_deref(),
        Some("assets/models/muzzle.suppressor.glb")
    );
    assert_eq!(muzzle.model_key, Some(local_part_key("muzzle.suppressor")));
    assert!(muzzle.scale[0] > 0.0);

    let grip = placements
        .iter()
        .find(|part| part.slot == "underbarrel")
        .unwrap();
    assert!(grip.model_name.is_none(), "{grip:?}");
    assert!(grip.model_key.is_none(), "{grip:?}");
    assert_eq!(grip.kind, ShapeKind::Stick);

    let charm = placements
        .iter()
        .find(|part| part.slot == "charm")
        .unwrap();
    assert!(charm.model_name.is_none(), "{charm:?}");
    assert_eq!(charm.kind, ShapeKind::Ring);

    session.select_slot_name("underbarrel");
    session.pick_item("underbarrel.vertical").unwrap();
    let detail = session.selected_detail();
    assert!(detail.contains("code shape stick"), "{detail}");
    assert!(detail.contains("model file missing"), "{detail}");

    // A corrupt file also fails closed to the code shape.
    let bad = TempDir::new("corrupt");
    copy_part(&bad, "muzzle.suppressor");
    fs::write(
        bad.path().join("assets/models/charm.dogtag.glb"),
        b"not a glb file at all",
    )
    .unwrap();
    let err = load_part_model_bounds(&bad.path().to_path_buf(), "charm.dogtag").unwrap_err();
    assert!(err.contains("not a binary glTF"), "{err}");
    let bad_session = session_for(&bad, "charm = \"charm.dogtag\"\n", BTreeMap::new());
    let parts = bad_session.preview_parts();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].kind, ShapeKind::Ring);
    assert!(!parts[0].uses_game_model());
}

#[test]
fn per_slot_fit_maths_centres_points_forward_and_sits_flush() {
    let anchors = [
        "muzzle", "barrel", "optic", "underbarrel", "magazine", "stock", "ammo", "charm",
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

    // A fit that cannot produce a sensible scale returns an error for logging.
    let mut items = BTreeMap::new();
    items.insert("muzzle".to_string(), "muzzle.suppressor".to_string());
    let (mut placed, _) = shape::place_parts(&gun, &BTreeMap::new(), &items);
    let huge = GunBounds {
        min: [-500_000.0, -500_000.0, -500_000.0],
        max: [500_000.0, 500_000.0, 500_000.0],
    };
    let err = shape::fit_part_model_checked(
        &mut placed[0],
        &gun,
        &huge,
        "huge".to_string(),
        model_key64("huge"),
    )
    .unwrap_err();
    assert!(err.contains("cannot be scaled"), "{err}");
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
fn editor_preview_uses_the_same_fitted_bounds_as_the_runtime() {
    let temp = TempDir::new("editor");
    copy_part(&temp, "muzzle.suppressor");
    copy_part(&temp, "stock.light");
    copy_part(&temp, "optic.scope8x");
    let session = session_for(
        &temp,
        "muzzle = \"muzzle.suppressor\"\nstock = \"stock.light\"\noptic = \"optic.scope8x\"\n",
        BTreeMap::new(),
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
                .is_some_and(|name| name.starts_with("assets/models/")),
            "{placement:?}"
        );
        let part = parts
            .iter()
            .find(|part| part.slot == placement.slot)
            .unwrap();
        assert!(part.uses_game_model(), "{part:?}");
        let bounds = load_part_model_bounds(&temp.path().to_path_buf(), &placement.item).unwrap();
        let rotated = shape::rotated_bounds(&bounds, placement.rotation);
        let origin = [
            placement.anchor[0] + placement.local_origin[0],
            placement.anchor[1] + placement.local_origin[1],
            placement.anchor[2] + placement.local_origin[2],
        ];
        for axis in 0..3 {
            let min = origin[axis] + rotated.min[axis] * placement.scale[axis];
            let max = origin[axis] + rotated.max[axis] * placement.scale[axis];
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
