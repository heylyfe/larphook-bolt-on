// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the in-mod attachment editor: state, fit/model binding, flush
//! placement, preview layout, hit testing and config.toml save/reload.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use bolt_on_mod::config::{
    parse_and_plan, parse_config, plan_for_items, render_config_items,
};
use bolt_on_mod::editor::{
    ActionOutcome, EditorAction, EditorGun, EditorLayout, EditorSession, PreviewSource,
};
use bolt_on_mod::glb::{AttachmentNode, GunModel};
use bolt_on_mod::model_key::{self, load_attachment_model_table, model_key64};
use bolt_on_mod::shape::{GunBounds, ShapeKind};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "bolt-on-editor-test-{}-{}-{}",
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

fn table() -> BTreeMap<String, String> {
    load_attachment_model_table(Some(&repo_root())).0
}

fn test_gun_model() -> GunModel {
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
        bounds: GunBounds {
            min: [-0.15, -0.062, -0.023],
            max: [0.462, 0.045, 0.023],
        },
        nodes,
    }
}

fn part_box() -> GunBounds {
    GunBounds {
        min: [-0.12, -0.03, -0.03],
        max: [0.13, 0.03, 0.03],
    }
}

const BASE_CONFIG: &str = "\
# keep this top comment
family = \"rifle\"
rounds = 30

# keep this items comment
[items]
muzzle = \"muzzle.none\"

[gun_slots]
assault-rifle = [\"muzzle\", \"barrel\", \"optic\", \"underbarrel\", \"magazine\", \"stock\", \"ammo\", \"charm\", \"paint\"]

[guns]
\"Duke 556\" = \"assault-rifle\"

[gun_ids]
\"Duke 556\" = \"duke-556\"
";

fn make_session(
    temp: &TempDir,
    text: &str,
    model: Option<GunModel>,
    part_bounds: BTreeMap<u64, GunBounds>,
) -> EditorSession {
    let path = temp.path().join("config.toml");
    fs::write(&path, text).unwrap();
    let config = parse_config(text).unwrap();
    let source = if model.is_some() {
        PreviewSource::GameBounds
    } else {
        PreviewSource::Missing
    };
    let gun = EditorGun::new(
        "rifle",
        "Duke 556",
        Some(0x1234_5678_9ABC_DEF0),
        model,
        source,
        None,
    );
    EditorSession::new(
        config,
        Some(path),
        gun,
        model_key::game_model_catalog(),
        table(),
        part_bounds,
    )
}

#[test]
fn picking_part_updates_plan_price_and_writes_config_that_survives_restart() {
    let temp = TempDir::new("save");
    let mut session = make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    let before = session.plan();
    assert_eq!(before.price, 0);
    assert_eq!(session.price(), 0);

    assert!(session.select_slot_name("muzzle"));
    assert_eq!(session.pick_item("muzzle.suppressor"), Ok(()));
    assert!(session.notice.as_deref().unwrap_or("").contains("Saved"));
    let after = session.plan();
    assert_eq!(after.price, 1400);
    assert!((after.stats[0] - 92.0).abs() < 0.001, "damage");
    assert!((after.stats[2] - 88.0).abs() < 0.001, "recoil");
    assert!((after.stats[5] - 106.0).abs() < 0.001, "ads");
    assert!((after.stats[7] - 45.0).abs() < 0.001, "noise");
    assert_eq!(after.rounds, Some(30));
    assert!(session.plan_line().contains("damage 92"));
    assert!(session.plan_line().contains("price 1400"));

    let path = temp.path().join("config.toml");
    let saved = fs::read_to_string(&path).unwrap();
    let parsed = parse_and_plan(&saved).unwrap();
    assert_eq!(parsed.plan, after, "panel plan equals config.toml plan");
    assert_eq!(
        parsed.config.items.get("muzzle").map(String::as_str),
        Some("muzzle.suppressor")
    );
    // Other sections, keys and comments stay intact.
    assert!(saved.contains("# keep this top comment"));
    assert!(saved.contains("[gun_slots]"));
    assert!(saved.contains("assault-rifle = [\"muzzle\", \"barrel\""));
    assert!(saved.contains("\"Duke 556\" = \"assault-rifle\""));
    assert!(saved.contains("[gun_ids]"));
    assert!(saved.contains("\"Duke 556\" = \"duke-556\""));
    assert_eq!(
        parsed.config.gun_ids.get("Duke 556").map(String::as_str),
        Some("duke-556")
    );

    // Restart: a new session reads the same choice and stock stays stock.
    let restarted = make_session(
        &temp,
        &saved,
        Some(test_gun_model()),
        BTreeMap::new(),
    );
    assert_eq!(restarted.selected_item_id("muzzle"), Some("muzzle.suppressor"));
    assert_eq!(restarted.plan(), after);

    let mut session = restarted;
    assert!(session.select_slot_name("muzzle"));
    assert_eq!(session.pick_item("muzzle.none"), Ok(()));
    assert_eq!(session.plan().price, 0);
    let stock_saved = fs::read_to_string(&path).unwrap();
    assert!(!stock_saved.contains("muzzle.suppressor"));
    let stock = parse_config(&stock_saved).unwrap();
    assert!(!stock.items.contains_key("muzzle"));
    assert_eq!(stock.items.len(), 0);
    assert!(stock_saved.contains("[guns]"));
    assert!(stock_saved.contains("[gun_ids]"));
}

#[test]
fn conflict_and_family_fit_are_refused_without_touching_the_file() {
    let temp = TempDir::new("refuse");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\nbarrel = \"barrel.short\"\n";
    let path = temp.path().join("config.toml");
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    assert!(session.select_slot_name("underbarrel"));
    let before_file = fs::read_to_string(&path).unwrap();
    let before_plan = session.plan();
    let err = session.pick_item("underbarrel.bipod").unwrap_err();
    assert!(err.contains("Conflicts with"), "{err}");
    assert_eq!(fs::read_to_string(&path).unwrap(), before_file);
    assert_eq!(session.plan(), before_plan);
    assert!(session.notice.as_deref().unwrap().contains("Conflicts"));

    let pistol_text = "family = \"pistol\"\nrounds = 15\n[items]\n";
    let pistol_path = temp.path().join("config.toml");
    fs::write(&pistol_path, pistol_text).unwrap();
    let pistol_config = parse_config(pistol_text).unwrap();
    let gun = EditorGun::new(
        "pistol",
        "Duke 1922",
        None,
        Some(test_gun_model()),
        PreviewSource::GameBounds,
        None,
    );
    let mut pistol = EditorSession::new(
        pistol_config,
        Some(pistol_path.clone()),
        gun,
        model_key::game_model_catalog(),
        table(),
        BTreeMap::new(),
    );
    assert!(pistol.select_slot_name("barrel"));
    let err = pistol.pick_item("barrel.long").unwrap_err();
    assert!(err.contains("Does not fit pistol"), "{err}");
    assert_eq!(fs::read_to_string(&pistol_path).unwrap(), pistol_text);
    assert!(pistol.item_blocked("barrel.long").is_some());
    assert!(pistol.item_blocked("muzzle.suppressor").is_none());
}

#[test]
fn binding_uses_the_runtime_model_table_and_code_shape_fallback() {
    let temp = TempDir::new("binding");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    let bounds = part_box();
    session.part_bounds.insert(model_key64("w_at_pi_suppressor_01"), bounds);
    assert!(session.select_slot_name("muzzle"));
    session.pick_item("muzzle.suppressor").unwrap();
    assert!(session
        .selected_detail()
        .contains("game model w_at_pi_suppressor_01"));
    let placements = session.placements();
    assert_eq!(placements.len(), 1);
    assert_eq!(
        placements[0].model_name.as_deref(),
        Some("w_at_pi_suppressor_01")
    );
    assert_eq!(
        placements[0].model_key,
        Some(model_key64("w_at_pi_suppressor_01"))
    );
    assert_eq!(
        model_key::resolve_attachment_model(
            "muzzle",
            "muzzle.suppressor",
            &session.models,
            &session.table
        )
        .map(|found| found.key),
        placements[0].model_key,
        "editor uses the runtime's resolve_attachment_model"
    );

    // A table row wins over auto-match, same as runtime.
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    session
        .table
        .insert("underbarrel.bipod".to_string(), "w_at_vertgrip_01".to_string());
    assert!(session.select_slot_name("underbarrel"));
    session.pick_item("underbarrel.bipod").unwrap();
    assert_eq!(
        session.placements()[0].model_name.as_deref(),
        Some("w_at_vertgrip_01")
    );
    assert!(session.selected_detail().contains("game model w_at_vertgrip_01"));

    // A part with no direct game name binds to the closest game geometry.
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    assert!(session.select_slot_name("charm"));
    session.pick_item("charm.paracord").unwrap();
    let detail = session.selected_detail();
    assert!(
        detail.contains("game model w_at_ar_magpull_01"),
        "{detail}"
    );
    let part = session.preview_parts().remove(0);
    assert!(part.uses_game_model());
    assert_eq!(part.model_name.as_deref(), Some("w_at_ar_magpull_01"));
    assert_eq!(part.model_key, Some(model_key64("w_at_ar_magpull_01")));

    // An empty table row still means no game model -> code shape, named plainly.
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    session.table.insert("charm.paracord".to_string(), String::new());
    assert!(session.select_slot_name("charm"));
    session.pick_item("charm.paracord").unwrap();
    let detail = session.selected_detail();
    assert!(detail.contains("code shape ring"), "{detail}");
    assert!(detail.contains("no game model"), "{detail}");
    let part = session.preview_parts().remove(0);
    assert_eq!(part.kind, ShapeKind::Ring);
    assert!(!part.uses_game_model());
    assert!(part.model_name.is_none());
}

#[test]
fn fitted_models_sit_flush_at_their_slot_points_with_no_gap_or_float() {
    let temp = TempDir::new("flush");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let bounds = part_box();
    let mut part_bounds = BTreeMap::new();
    part_bounds.insert(model_key64("w_at_pi_suppressor_01"), bounds);
    part_bounds.insert(model_key64("w_at_vertgrip_01"), bounds);
    let mut session = make_session(&temp, text, Some(test_gun_model()), part_bounds);
    session
        .table
        .insert("stock.light".to_string(), "w_at_vertgrip_01".to_string());
    session.pick_item("muzzle.suppressor").unwrap();
    session.pick_item("stock.light").unwrap();
    let gun = session.gun.bounds.unwrap();
    let parts = session.preview_parts();
    let muzzle = parts.iter().find(|part| part.slot == "muzzle").unwrap();
    assert!(muzzle.uses_game_model());
    assert!(
        (muzzle.min[0] - gun.max[0]).abs() < 1e-5,
        "muzzle face must touch gun max x: {} vs {}",
        muzzle.min[0],
        gun.max[0]
    );
    assert!(muzzle.max[0] > gun.max[0], "suppressor sticks out forward");
    assert!(
        (muzzle.min[2] - muzzle.max[2]).abs() > 0.0,
        "preview has depth size"
    );
    let stock = parts.iter().find(|part| part.slot == "stock").unwrap();
    assert!(stock.uses_game_model());
    assert!(
        (stock.max[0] - gun.min[0]).abs() < 1e-5,
        "stock mounting face must touch gun min x: {} vs {}",
        stock.max[0],
        gun.min[0]
    );
    assert!(stock.min[0] < gun.min[0], "stock sticks out backward");

    // Fitted parts stay in front of the gun silhouette bounds for the side view.
    let view = session.preview_bounds().unwrap();
    assert!(view.min[0] <= muzzle.min[0].min(gun.min[0]));
    assert!(view.max[0] >= muzzle.max[0].max(gun.max[0]));
    assert!(view.min[1] <= gun.min[1] && view.max[1] >= gun.max[1]);
}

#[test]
fn preview_bounds_and_layout_keep_the_whole_gun_and_parts_inside_the_panel() {
    let temp = TempDir::new("inside");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let bounds = part_box();
    let mut part_bounds = BTreeMap::new();
    part_bounds.insert(model_key64("w_at_pi_suppressor_01"), bounds);
    part_bounds.insert(
        model_key64("w_at_ar_mag_01a"),
        GunBounds {
            min: [-0.03, -0.12, -0.02],
            max: [0.03, 0.12, 0.02],
        },
    );
    let mut session = make_session(&temp, text, Some(test_gun_model()), part_bounds);
    session.pick_item("muzzle.suppressor").unwrap();
    session.pick_item("magazine.extended").unwrap();
    let gun = session.gun.bounds.unwrap();
    let view = session.preview_bounds().unwrap();
    assert!(view.min[0] <= gun.min[0] && view.max[0] >= gun.max[0]);
    assert!(view.min[1] <= gun.min[1] && view.max[1] >= gun.max[1]);
    for part in session.preview_parts() {
        for axis in 0..2 {
            assert!(part.min[axis] >= view.min[axis] - 1e-5);
            assert!(part.max[axis] <= view.max[axis] + 1e-5);
        }
        // Contacts stay at the slot anchor, not floating or sunk.
        assert!(
            (part.min[0] - part.anchor[0]).abs() < 1e-5
                || (part.max[0] - part.anchor[0]).abs() < 1e-5
                || (part.min[1] - part.anchor[1]).abs() < 1e-5
                || (part.max[1] - part.anchor[1]).abs() < 1e-5,
            "{} contact is flush",
            part.slot
        );
    }
    let layout = EditorLayout::compute(1200.0, 820.0, &session);
    // Same fit rule as the panel: 30 px side padding, 28 px heading and 30 px
    // footer inside the preview rectangle.
    let avail_w = layout.preview.w - 60.0;
    let avail_h = layout.preview.h - 88.0;
    let span_x = view.max[0] - view.min[0];
    let span_y = view.max[1] - view.min[1];
    let scale = (avail_w / span_x).min(avail_h / span_y);
    assert!(span_x * scale <= avail_w + 1e-3);
    assert!(span_y * scale <= avail_h + 1e-3);
    assert!(scale > 50.0, "gun is drawn large in the panel: {scale}");
}

#[test]
fn hit_test_covers_every_slot_card_part_card_and_the_close_button() {
    let temp = TempDir::new("hit");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    let layout = EditorLayout::compute(1200.0, 820.0, &session);
    assert_eq!(layout.slot_cards.len(), 9);
    assert!(layout.preview.x > layout.slot_cards[0].1.right());
    assert!(layout.preview.right() < layout.slot_cards[4].1.x);
    for (index, rect) in &layout.slot_cards {
        let hit = layout.hit_test(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        assert_eq!(hit, Some(EditorAction::SelectSlot(*index)));
    }
    assert_eq!(
        layout.hit_test(layout.close.x + 2.0, layout.close.y + 2.0),
        Some(EditorAction::Close)
    );
    // Every rendered part card can be picked, and the hit test agrees with
    // the session's catalogue and blocked state.
    for (id, rect) in &layout.item_cards {
        let hit = layout.hit_test(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        assert_eq!(hit, Some(EditorAction::PickItem(id.clone())));
    }
    assert_eq!(layout.item_cards.len(), session.slot_items("muzzle").len());
    // Clicking a slot card changes the picker; optic has all 10 parts.
    let optic_rect = layout
        .slot_cards
        .iter()
        .find(|(index, _)| *index == 2)
        .map(|(_, rect)| *rect)
        .unwrap();
    let action = layout
        .hit_test(optic_rect.x + 4.0, optic_rect.y + 4.0)
        .unwrap();
    assert_eq!(session.handle_action(action), ActionOutcome::NoChange);
    assert_eq!(session.selected_slot(), "optic");
    let optic_layout = EditorLayout::compute(1200.0, 820.0, &session);
    assert_eq!(optic_layout.item_cards.len(), 10);
    // Every optic card stays inside the bottom picker panel.
    for (_, rect) in &optic_layout.item_cards {
        assert!(rect.x >= optic_layout.items_panel.x);
        assert!(rect.right() <= optic_layout.items_panel.right() + 0.01);
        assert!(rect.bottom() <= optic_layout.items_panel.bottom() + 0.01);
    }
    // Picking through the hit test saves the file and reports Changed.
    let card = optic_layout
        .item_cards
        .iter()
        .find(|(id, _)| id == "optic.reddot")
        .map(|(_, rect)| *rect)
        .unwrap();
    let action = optic_layout
        .hit_test(card.x + 2.0, card.y + 2.0)
        .unwrap();
    assert_eq!(session.handle_action(action), ActionOutcome::Changed);
    assert!(temp
        .path()
        .join("config.toml")
        .is_file());
    assert!(fs::read_to_string(temp.path().join("config.toml"))
        .unwrap()
        .contains("optic = \"optic.reddot\""));
    assert_eq!(
        session.handle_action(EditorAction::Close),
        ActionOutcome::Close
    );
}

#[test]
fn save_failure_leaves_the_previous_choice_and_reports_the_error() {
    let temp = TempDir::new("fail");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    session.config_path = Some(temp.path().join("missing").join("config.toml"));
    let before = session.plan();
    let err = session.pick_item("muzzle.suppressor").unwrap_err();
    assert!(err.contains("cannot read"), "{err}");
    assert_eq!(session.plan(), before);
    assert!(session.config.items.get("muzzle").is_none());
    assert!(session.notice.as_deref().unwrap_or("").contains("cannot read"));
}

#[test]
fn stock_gun_with_no_parts_stays_stock_in_preview_stats_and_price() {
    let temp = TempDir::new("stock");
    let text = "family = \"rifle\"\nrounds = 30\n";
    let session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    assert!(session.preview_parts().is_empty());
    assert!(session.placements().is_empty());
    assert_eq!(session.price(), 0);
    assert_eq!(
        session.plan(),
        plan_for_items(&BTreeMap::new(), Some(30.0)).unwrap()
    );
    assert_eq!(session.selected_item_id("muzzle"), Some("muzzle.none"));
    assert_eq!(session.selected_item_id("charm"), None);
    assert!(session.selected_detail().contains("stock"));
    // A stock gun with no bounds still shows no invented gun box.
    let no_box = make_session(
        &temp,
        text,
        None,
        BTreeMap::new(),
    );
    assert!(no_box.gun.bounds.is_none());
    assert_eq!(no_box.gun.source, PreviewSource::Missing);
    assert!(no_box.preview_parts().is_empty());
}

#[test]
fn config_renderer_preserves_crlf_and_appends_items_section_when_missing() {
    let existing = "family = \"rifle\"\r\nrounds = 30\r\n[gun_slots]\r\nassault-rifle = [\"muzzle\", \"barrel\", \"optic\", \"underbarrel\", \"magazine\", \"stock\", \"ammo\", \"charm\", \"paint\"]\r\n[guns]\r\n\"Duke 556\" = \"assault-rifle\"\r\n";
    let mut items = BTreeMap::new();
    items.insert("muzzle".to_string(), "muzzle.suppressor".to_string());
    let rendered = render_config_items(existing, &items).unwrap();
    assert!(rendered.contains("\r\n[items]\r\nmuzzle = \"muzzle.suppressor\"\r\n"));
    assert!(rendered.contains("\"Duke 556\" = \"assault-rifle\""));
    assert!(parse_and_plan(&rendered).is_ok());
    let unchanged = render_config_items(existing, &BTreeMap::new()).unwrap();
    assert!(parse_and_plan(&unchanged).is_ok());
    assert!(!unchanged.contains("[items]"));
}
