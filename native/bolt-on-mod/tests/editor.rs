// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the in-mod attachment editor: state, fit/model binding, flush
//! placement, preview layout, hit testing and config.toml save/reload.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use bolt_on_mod::card;
use bolt_on_mod::config::{
    parse_and_plan, parse_config, parse_keybinds, plan_for_items, render_config_items, EditorKeys,
};
use bolt_on_mod::editor::{
    clamp_window_rect, mouse_leave_keeps_drag, scale_for_dpi, window_size_is_minimized,
    ActionOutcome, CompareSide, CompareSource, EditorAction, EditorGun, EditorKey, EditorLayout,
    EditorReload, EditorSession, PhotoBackground, PreviewProjection, PreviewSource, Rect,
    ScreenRect, WindowRect, COMPARE_KEY_HINTS, KEY_HINTS, NO_BOX_NOTE, PHOTO_KEY_HINTS,
    WINDOW_PREFERRED_HEIGHT, WINDOW_PREFERRED_WIDTH,
};
use bolt_on_mod::photo::{self, PHOTO_HEIGHT, PHOTO_PAN_LIMIT, PHOTO_WIDTH, PHOTO_ZOOM_MAX, PHOTO_ZOOM_MIN};
use bolt_on_mod::user_settings;
use bolt_on_mod::glb::{AttachmentNode, GunModel};
use bolt_on_mod::model_key::{self, load_attachment_model_table, model_key64};
use bolt_on_mod::shape::{GunBounds, ShapeKind};
use bolt_on_mod::stats;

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
assault-rifle = [\"muzzle\", \"barrel\", \"optic\", \"underbarrel\", \"laser\", \"magazine\", \"stock\", \"ammo\", \"charm\", \"paint\"]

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
    let mut session = EditorSession::new(
        config,
        Some(path),
        gun,
        model_key::game_model_catalog(),
        table(),
        part_bounds,
    );
    // Existing feature tests opt in to the optional extras explicitly;
    // fresh sessions default badge on and editor extras off.
    session.extras = user_settings::Extras::ALL_ON;
    session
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
    let restarted = make_session(&temp, &saved, Some(test_gun_model()), BTreeMap::new());
    assert_eq!(
        restarted.selected_item_id("muzzle"),
        Some("muzzle.suppressor")
    );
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
    session
        .part_bounds
        .insert(model_key64("w_at_pi_suppressor_01"), bounds);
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
    session.table.insert(
        "underbarrel.bipod".to_string(),
        "w_at_vertgrip_01".to_string(),
    );
    assert!(session.select_slot_name("underbarrel"));
    session.pick_item("underbarrel.bipod").unwrap();
    assert_eq!(
        session.placements()[0].model_name.as_deref(),
        Some("w_at_vertgrip_01")
    );
    assert!(session
        .selected_detail()
        .contains("game model w_at_vertgrip_01"));

    // A part with no direct game name binds to the closest game geometry.
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    assert!(session.select_slot_name("charm"));
    session.pick_item("charm.paracord").unwrap();
    let detail = session.selected_detail();
    assert!(detail.contains("game model w_at_rail_side_01"), "{detail}");
    let part = session.preview_parts().remove(0);
    assert!(part.uses_game_model());
    assert_eq!(part.model_name.as_deref(), Some("w_at_rail_side_01"));
    assert_eq!(part.model_key, Some(model_key64("w_at_rail_side_01")));

    // An empty table row still means no game model -> code shape, named plainly.
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    session
        .table
        .insert("charm.paracord".to_string(), String::new());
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
    let parts = session.preview_parts();
    for part in &parts {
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
    let layout = EditorLayout::compute(1200.0, 680.0, &session);
    let projection = PreviewProjection::new(view, layout.preview);
    let avail_w = layout.preview.w - 52.0;
    let avail_h = layout.preview.h - 62.0;
    let span_x = view.max[0] - view.min[0];
    let span_y = view.max[1] - view.min[1];
    assert!(span_x * projection.scale <= avail_w + 1e-3);
    assert!(span_y * projection.scale <= avail_h + 1e-3);
    assert!(
        projection.scale > 50.0,
        "gun is drawn large in the panel: {}",
        projection.scale
    );
    let gun_rect = projection.rect(gun.min, gun.max);
    let part_rect = projection.rect(parts[0].min, parts[0].max);
    assert!(gun_rect.w > 0.0 && gun_rect.h > 0.0);
    assert!(part_rect.w > 0.0 && part_rect.h > 0.0);
}

#[test]
fn hit_test_covers_every_slot_card_part_card_and_the_close_button() {
    let temp = TempDir::new("hit");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    let layout = EditorLayout::compute(1200.0, 680.0, &session);
    assert_eq!(layout.slot_cards.len(), 14);
    let mut column_x: Vec<f32> = layout
        .slot_cards
        .iter()
        .map(|(_, rect)| rect.x)
        .collect();
    column_x.sort_by(|a, b| a.partial_cmp(b).unwrap());
    column_x.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    assert_eq!(column_x.len(), 2, "14 slot cards use two columns");
    for x in &column_x {
        let column: Vec<_> = layout
            .slot_cards
            .iter()
            .filter(|(_, rect)| (rect.x - *x).abs() < 0.5)
            .collect();
        assert_eq!(column.len(), 7, "two columns of seven cards");
        let mut previous_bottom = f32::NEG_INFINITY;
        for (_, rect) in column {
            assert!(rect.y >= previous_bottom - 0.01, "cards do not overlap");
            previous_bottom = rect.bottom();
        }
    }
    for (_, rect) in &layout.slot_cards {
        assert!(rect.right() < layout.items_panel.x);
    }
    assert!(layout.items_panel.right() < layout.preview.x);
    for (index, rect) in &layout.slot_cards {
        let hit = layout.hit_test(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        assert_eq!(hit, Some(EditorAction::SelectSlot(*index)));
    }
    assert_eq!(
        layout.hit_test(layout.close.x + 2.0, layout.close.y + 2.0),
        Some(EditorAction::Close)
    );
    assert_eq!(
        layout.hit_test(
            layout.compare_toggle.x + 2.0,
            layout.compare_toggle.y + 2.0
        ),
        Some(EditorAction::CompareToggle)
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
    let optic_layout = EditorLayout::compute(1200.0, 680.0, &session);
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
    let action = optic_layout.hit_test(card.x + 2.0, card.y + 2.0).unwrap();
    assert_eq!(session.handle_action(action), ActionOutcome::Changed);
    assert!(temp.path().join("config.toml").is_file());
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
    assert!(!session.config.items.contains_key("muzzle"));
    assert!(session
        .notice
        .as_deref()
        .unwrap_or("")
        .contains("cannot read"));
}

#[test]
fn editor_stats_panel_previews_part_changes_and_ignores_optics() {
    let temp = TempDir::new("game-stats");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    let rows = session.stat_rows(None);
    assert_eq!(rows[0].label, "Damage");
    assert!((rows[0].current - 5.0).abs() < 0.001);
    assert!((rows[1].current - 6.0).abs() < 0.001);
    assert!((rows[2].current - 5.8).abs() < 0.001);
    assert!((rows[3].current - 6.2).abs() < 0.001);
    assert!((rows[4].current - 25.0).abs() < 0.001);
    assert_eq!(rows[3].max, 10.0);
    assert!(!rows[4].has_bar());

    let preview = session.stat_rows(Some("barrel.long"));
    assert!(preview[3].preview > preview[3].current, "range improves");
    assert_eq!(preview[3].delta_text(), "+1.6");
    assert!(preview[1].delta() > 0.0, "accuracy improves");
    assert!(preview[2].delta() < 0.0, "handling drops");
    assert!(preview[4].preview > preview[4].current, "raw damage rises");
    for row in &preview {
        let next = row.preview.clamp(0.0, row.max.max(999.0));
        assert!(next.is_finite());
    }

    // Optics never change any game stat.
    let optic = session.stat_rows(Some("optic.scope8x"));
    for row in &optic {
        assert_eq!(row.delta(), 0.0, "{}", row.label);
        assert!(row.delta_text().is_empty());
    }
}

#[test]
fn editor_part_effects_apply_to_panel_preview_compare_plan_and_picker() {
    let temp = TempDir::new("tune-editor");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\noptic = \"optic.scope4x\"\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    session
        .part_effects
        .set("muzzle.suppressor", stats::EffectField::Damage, 2.0);
    session
        .part_effects
        .set("muzzle.suppressor", stats::EffectField::PlanDamage, 20.0);
    session
        .part_effects
        .set("optic.scope4x", stats::EffectField::Zoom, 2.0);

    // Stats panel: tuned damage, other suppressor fields keep their defaults.
    let rows = session.stat_rows(None);
    assert!((rows[0].current - 7.0).abs() < 0.001, "tuned damage");
    assert!((rows[1].current - 6.3).abs() < 0.001, "built-in accuracy");
    assert!((rows[2].current - 5.4).abs() < 0.001, "built-in handling");
    assert!((rows[3].current - 5.4).abs() < 0.001, "built-in range");
    assert!((rows[4].current - 27.0).abs() < 0.001, "tuned raw damage");

    // Preview delta uses the tuned fit too.
    let preview = session.stat_rows(Some("barrel.long"));
    assert!(preview[0].preview > preview[0].current, "long barrel adds damage");
    assert!((preview[4].preview - preview[4].current - 0.3).abs() < 0.001);

    // Compare right side matches the tuned stats panel.
    let compare = session.compare_stat_rows(CompareSource::Stock, CompareSource::Current);
    assert!((compare[0].right - 7.0).abs() < 0.001);
    assert!((compare[0].delta() - 2.0).abs() < 0.001);
    assert!((compare[3].right - 5.4).abs() < 0.001);
    assert!((compare[4].right - 27.0).abs() < 0.001);

    // Plan menu effect and plan stats use the tuning.
    let plan = session.plan();
    assert_eq!(plan.game_effect.damage, 2.0);
    assert!((plan.stats[0] - 120.0).abs() < 0.001, "plan damage");
    assert!((plan.stats[10] - 2.0).abs() < 0.001, "tuned optic zoom");

    // Picker summary shows the tuned plan effect.
    let suppressor = bolt_on_mod::config::item_by_id("muzzle.suppressor").unwrap();
    let summary = session.item_effect_summary(suppressor);
    assert!(summary.contains("DMG +20"), "{summary}");
}

#[test]
fn editor_config_save_leaves_settings_tune_table_and_comments_untouched() {
    let temp = TempDir::new("tune-save-settings");
    let settings_path = temp.path().join("settings.ini");
    let settings = "; keep header\nmod_enabled = 1\n\n[part_effects]\n; keep table comment\nmuzzle.suppressor = damage=1\n";
    fs::write(&settings_path, settings).unwrap();
    let mut session = make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    session
        .part_effects
        .set("muzzle.suppressor", stats::EffectField::Damage, 1.0);
    session.pick_item("muzzle.suppressor").unwrap();
    let saved = fs::read_to_string(temp.path().join("config.toml")).unwrap();
    assert!(saved.contains("# keep this top comment"), "{saved}");
    assert!(saved.contains("# keep this items comment"), "{saved}");
    assert_eq!(fs::read_to_string(&settings_path).unwrap(), settings);
}

#[test]
fn compare_stats_match_real_stat_calculation_for_stock_and_fitted() {
    let temp = TempDir::new("compare-stock-fitted");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    session.pick_item("muzzle.suppressor").unwrap();
    session.pick_item("barrel.long").unwrap();
    let rows = session.compare_stat_rows(CompareSource::Stock, CompareSource::Current);
    let labels: Vec<&str> = rows.iter().map(|row| row.label).collect();
    assert_eq!(
        labels,
        vec!["Damage", "Accuracy", "Handling", "Range", "Raw damage"]
    );
    let stock = stats::stock_for_name("Duke 556", "rifle");
    let current = stats::apply_effect(stock, stats::effects_for_items(&session.config.items));
    let left = [
        stock.damage,
        stock.accuracy,
        stock.handling,
        stock.range,
        stock.raw_damage,
    ];
    let right = [
        current.damage,
        current.accuracy,
        current.handling,
        current.range,
        current.raw_damage,
    ];
    for (index, row) in rows.iter().enumerate() {
        assert!((row.left - left[index]).abs() < 0.001, "{} left", row.label);
        assert!(
            (row.right - right[index]).abs() < 0.001,
            "{} right",
            row.label
        );
        assert!(
            (row.delta() - (right[index] - left[index])).abs() < 0.001,
            "{} delta",
            row.label
        );
        assert_eq!(row.has_bar(), index < 4);
        assert_eq!(row.max, if index < 4 { 10.0 } else { 0.0 });
    }
    // The right side matches the normal stats panel exactly.
    let panel = session.stat_rows(None);
    for (index, row) in rows.iter().enumerate() {
        assert!((row.right - panel[index].current).abs() < 0.001);
    }
    assert!(rows[1].delta() > 0.0, "suppressor and long barrel raise accuracy");
    assert!(rows[2].delta() < 0.0, "suppressor and long barrel lower handling");
    assert!(rows[3].delta() > 0.0, "long barrel raises range");
    assert_eq!(rows[3].delta_text(), format!("{:+.1}", rows[3].delta()));
}

#[test]
fn compare_stats_between_two_builds_and_last_compared_snapshot() {
    let temp = TempDir::new("compare-builds");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    session.pick_item("muzzle.suppressor").unwrap();
    session.pick_item("barrel.long").unwrap();
    let build_a = session.config.items.clone();
    session.open_compare();
    assert!(session.compare_open);
    assert_eq!(session.compare_left, CompareSource::Stock);
    assert_eq!(session.compare_right, CompareSource::Current);
    assert_eq!(session.last_compared.as_ref(), Some(&build_a));
    session.close_compare();
    assert!(!session.compare_open);

    // Change to build B, then compare it with the last compared build A.
    session.pick_item("muzzle.compensator").unwrap();
    session.pick_item("barrel.short").unwrap();
    session.pick_item("optic.reddot").unwrap();
    let build_b = session.config.items.clone();
    assert_ne!(build_a, build_b);
    session.open_compare();
    assert_eq!(session.last_compared.as_ref(), Some(&build_a));
    let rows = session.compare_stat_rows(CompareSource::Current, CompareSource::LastCompared);
    let stock = stats::stock_for_name("Duke 556", "rifle");
    let a = stats::apply_effect(stock, stats::effects_for_items(&build_a));
    let b = stats::apply_effect(stock, stats::effects_for_items(&build_b));
    assert!((rows[0].left - b.damage).abs() < 0.001);
    assert!((rows[0].right - a.damage).abs() < 0.001);
    assert!((rows[0].delta() - (a.damage - b.damage)).abs() < 0.001);
    assert!((rows[3].left - b.range).abs() < 0.001);
    assert!((rows[3].right - a.range).abs() < 0.001);

    let names_a = session.compare_slot_names(CompareSource::LastCompared);
    let names_b = session.compare_slot_names(CompareSource::Current);
    let find = |names: &[(&'static str, String)], slot: &str| {
        names
            .iter()
            .find(|(name, _)| *name == slot)
            .map(|(_, part)| part.clone())
            .unwrap()
    };
    assert_eq!(names_a.len(), 14);
    assert_eq!(find(&names_a, "muzzle"), "Suppressor");
    assert_eq!(find(&names_a, "barrel"), "Long barrel");
    assert_eq!(find(&names_a, "optic"), "Stock");
    assert_eq!(find(&names_b, "muzzle"), "Compensator");
    assert_eq!(find(&names_b, "barrel"), "Short barrel");
    assert_eq!(find(&names_b, "optic"), "Red dot");
    assert_eq!(find(&names_b, "stock"), "Stock");

    // Closing compare saves build B as the next last compared build.
    session.close_compare();
    assert_eq!(session.last_compared.as_ref(), Some(&build_b));
    session.open_compare();
    assert_eq!(session.last_compared.as_ref(), Some(&build_b));
}

#[test]
fn compare_keyboard_guard_blocks_edits_and_closes_with_c_or_esc() {
    let temp = TempDir::new("compare-guard");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\noptic = \"optic.reddot\"\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    let config_before = fs::read_to_string(temp.path().join("config.toml")).unwrap();
    session.open_compare();
    session.select_slot(0);
    for key in [
        EditorKey::Up,
        EditorKey::Down,
        EditorKey::Left,
        EditorKey::Right,
        EditorKey::Enter,
        EditorKey::Backspace,
        EditorKey::Photo,
        EditorKey::Card,
        EditorKey::Save,
        EditorKey::Background,
        EditorKey::ZoomIn,
        EditorKey::ZoomOut,
    ] {
        assert_eq!(session.handle_key(key), ActionOutcome::NoChange);
        assert!(session.compare_open, "{key:?} closed compare");
        assert_eq!(session.selected_slot(), "muzzle", "{key:?} moved slot");
        assert_eq!(
            session.config.items.get("muzzle").map(String::as_str),
            Some("muzzle.suppressor"),
            "{key:?} changed items"
        );
        assert!(!session.photo.open, "{key:?} opened photo");
    }
    assert_eq!(
        fs::read_to_string(temp.path().join("config.toml")).unwrap(),
        config_before
    );
    assert_eq!(session.handle_key(EditorKey::Compare), ActionOutcome::NoChange);
    assert!(!session.compare_open);
    session.open_compare();
    assert_eq!(session.handle_key(EditorKey::Escape), ActionOutcome::NoChange);
    assert!(!session.compare_open);
}

#[test]
fn editor_keys_map_defaults_and_custom_bindings() {
    let defaults = EditorKeys::default();
    assert_eq!(
        EditorSession::editor_key_for_vk(b'P' as u32, &defaults),
        Some(EditorKey::Photo)
    );
    assert_eq!(EditorSession::editor_key_for_vk(b'R' as u32, &defaults), None);
    assert_eq!(
        EditorSession::editor_key_for_vk(b'L' as u32, &defaults),
        Some(EditorKey::Card)
    );
    assert_eq!(
        EditorSession::editor_key_for_vk(b'B' as u32, &defaults),
        Some(EditorKey::Background)
    );
    assert_eq!(
        EditorSession::editor_key_for_vk(0x0D, &defaults),
        Some(EditorKey::Enter)
    );
    assert_eq!(
        EditorSession::editor_key_for_vk(b'S' as u32, &defaults),
        Some(EditorKey::Save)
    );
    assert_eq!(
        EditorSession::editor_key_for_vk(0x6B, &defaults),
        Some(EditorKey::ZoomIn)
    );
    assert_eq!(
        EditorSession::editor_key_for_vk(0x6D, &defaults),
        Some(EditorKey::ZoomOut)
    );
    assert_eq!(EditorSession::editor_key_for_vk(0x70, &defaults), None);
    let custom = parse_keybinds("editor_photo = Q\neditor_card = K\n").editor;
    assert_eq!(
        EditorSession::editor_key_for_vk(b'Q' as u32, &custom),
        Some(EditorKey::Photo)
    );
    assert_eq!(EditorSession::editor_key_for_vk(b'P' as u32, &custom), None);
    assert_eq!(
        EditorSession::editor_key_for_vk(b'K' as u32, &custom),
        Some(EditorKey::Card)
    );
    assert_eq!(EditorSession::slot_shortcut_for_vk(0x30), Some(9));
    assert_eq!(EditorSession::slot_shortcut_for_vk(0x31), Some(0));
    assert_eq!(EditorSession::slot_shortcut_for_vk(0x39), Some(8));
    assert_eq!(EditorSession::slot_shortcut_for_vk(0x41), None);
}

#[test]
fn compare_identical_builds_show_no_change() {
    let temp = TempDir::new("compare-same");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    session.pick_item("muzzle.suppressor").unwrap();
    session.pick_item("stock.heavy").unwrap();
    session.open_compare();
    for (left, right) in [
        (CompareSource::Current, CompareSource::Current),
        (CompareSource::LastCompared, CompareSource::Current),
        (CompareSource::Stock, CompareSource::Stock),
    ] {
        let rows = session.compare_stat_rows(left, right);
        for row in &rows {
            assert_eq!(row.delta(), 0.0, "{} {left:?} vs {right:?}", row.label);
            assert!(row.delta_text().is_empty(), "{}", row.label);
            assert!((row.left - row.right).abs() < 0.001);
        }
    }
    let stock_names = session.compare_slot_names(CompareSource::Stock);
    assert!(stock_names.iter().all(|(_, name)| name == "Stock"));
}

#[test]
fn compare_layout_and_hit_test_cover_toggle_and_source_buttons() {
    let temp = TempDir::new("compare-layout");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    let normal = EditorLayout::compute(1200.0, 680.0, &session);
    assert!(normal.compare.is_none());
    assert_eq!(
        normal.hit_test(
            normal.compare_toggle.x + 2.0,
            normal.compare_toggle.y + 2.0
        ),
        Some(EditorAction::CompareToggle)
    );
    assert_eq!(
        session.handle_action(EditorAction::CompareToggle),
        ActionOutcome::NoChange
    );
    assert!(session.compare_open);
    let layout = EditorLayout::compute(1200.0, 680.0, &session);
    let compare = layout.compare.as_ref().unwrap();
    assert!(compare.left.rect.right() < compare.delta.x);
    assert!(compare.delta.right() < compare.right.rect.x);
    assert!(compare.left.preview.w > 100.0 && compare.right.preview.w > 100.0);
    assert!(compare.left.stats.h > 0.0 && compare.right.stats.h > 0.0);
    assert!(compare.left.parts.h > 0.0 && compare.right.parts.h > 0.0);
    assert_eq!(compare.left.source_buttons.len(), 3);
    assert_eq!(compare.right.source_buttons.len(), 3);
    for (source, rect) in &compare.left.source_buttons {
        assert_eq!(
            layout.hit_test(rect.x + 2.0, rect.y + 2.0),
            Some(EditorAction::CompareSource(CompareSide::Left, *source))
        );
    }
    for (source, rect) in &compare.right.source_buttons {
        assert_eq!(
            layout.hit_test(rect.x + 2.0, rect.y + 2.0),
            Some(EditorAction::CompareSource(CompareSide::Right, *source))
        );
    }
    let last = compare
        .left
        .source_buttons
        .iter()
        .find(|(source, _)| *source == CompareSource::LastCompared)
        .map(|(_, rect)| *rect)
        .unwrap();
    let action = layout.hit_test(last.x + 2.0, last.y + 2.0).unwrap();
    assert_eq!(session.handle_action(action), ActionOutcome::NoChange);
    assert_eq!(session.compare_left, CompareSource::LastCompared);
    // Esc leaves compare first, then closes the window on the next press.
    assert_eq!(session.handle_key(EditorKey::Escape), ActionOutcome::NoChange);
    assert!(!session.compare_open);
    assert_eq!(session.handle_key(EditorKey::Escape), ActionOutcome::Close);
    // C toggles compare open and closed.
    assert_eq!(session.handle_key(EditorKey::Compare), ActionOutcome::NoChange);
    assert!(session.compare_open);
    assert_eq!(session.handle_key(EditorKey::Compare), ActionOutcome::NoChange);
    assert!(!session.compare_open);
}

#[test]
fn compare_preview_parts_and_bounds_show_fitted_models_on_both_sides() {
    let temp = TempDir::new("compare-preview");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let mut part_bounds = BTreeMap::new();
    part_bounds.insert(model_key64("w_at_pi_suppressor_01"), part_box());
    let mut session = make_session(&temp, text, Some(test_gun_model()), part_bounds);
    session.pick_item("muzzle.suppressor").unwrap();
    session.open_compare();
    let stock_parts = session.compare_preview_parts(CompareSource::Stock);
    let current_parts = session.compare_preview_parts(CompareSource::Current);
    assert!(stock_parts.is_empty());
    assert_eq!(current_parts.len(), 1);
    assert_eq!(current_parts[0].slot, "muzzle");
    assert!(!current_parts[0].box_missing);
    assert!(!current_parts[0].models.is_empty());
    let stock_bounds = session.preview_bounds_for_items(&BTreeMap::new()).unwrap();
    let current_bounds = session.preview_bounds().unwrap();
    let shared = session
        .compare_preview_bounds(CompareSource::Stock, CompareSource::Current)
        .unwrap();
    assert_eq!(
        session.compare_preview_bounds_for_parts(&stock_parts, &current_parts),
        Some(shared)
    );
    assert_eq!(
        session.preview_bounds_for_parts(&current_parts),
        Some(current_bounds)
    );
    for axis in 0..3 {
        assert!(shared.min[axis] <= stock_bounds.min[axis]);
        assert!(shared.min[axis] <= current_bounds.min[axis]);
        assert!(shared.max[axis] >= stock_bounds.max[axis]);
        assert!(shared.max[axis] >= current_bounds.max[axis]);
    }
    let names = session.compare_slot_names(CompareSource::Current);
    assert_eq!(names[0], ("muzzle", "Suppressor".to_string()));
    assert!(names[1..].iter().all(|(_, name)| name == "Stock"));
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
    let no_box = make_session(&temp, text, None, BTreeMap::new());
    assert!(no_box.gun.bounds.is_none());
    assert_eq!(no_box.gun.source, PreviewSource::Missing);
    assert!(no_box.preview_parts().is_empty());
}

#[test]
fn config_renderer_preserves_crlf_and_appends_items_section_when_missing() {
    let existing = "family = \"rifle\"\r\nrounds = 30\r\n[gun_slots]\r\nassault-rifle = [\"muzzle\", \"barrel\", \"optic\", \"underbarrel\", \"laser\", \"magazine\", \"stock\", \"ammo\", \"charm\", \"paint\"]\r\n[guns]\r\n\"Duke 556\" = \"assault-rifle\"\r\n";
    let mut items = BTreeMap::new();
    items.insert("muzzle".to_string(), "muzzle.suppressor".to_string());
    let rendered = render_config_items(existing, &items).unwrap();
    assert!(rendered.contains("\r\n[items]\r\nmuzzle = \"muzzle.suppressor\"\r\n"));
    assert!(rendered.contains("\"Duke 556\" = \"assault-rifle\""));
    assert!(parse_and_plan(&rendered).is_ok());
    let unchanged = render_config_items(existing, &BTreeMap::new()).unwrap();
    assert!(parse_and_plan(&unchanged).is_ok());
    assert!(!unchanged.contains("[items]"));

    let commented = "family = \"rifle\"\nrounds = 30\n[items] # keep\nmuzzle = \"muzzle.suppressor\"\n";
    let rendered = render_config_items(
        commented,
        &BTreeMap::from([("muzzle".to_string(), "muzzle.compensator".to_string())]),
    )
    .unwrap();
    assert!(rendered.contains("[items] # keep"), "{rendered}");
    assert!(rendered.contains("muzzle = \"muzzle.compensator\""), "{rendered}");
    assert_eq!(rendered.matches("[items]").count(), 1, "{rendered}");
    assert!(parse_and_plan(&rendered).is_ok());
    assert!(parse_config("family = \"rifle\"\n[items]\n[items]\n").is_err());
}

#[test]
fn picking_part_preserves_external_config_edit_in_open_session() {
    let temp = TempDir::new("stale-session");
    let mut session = make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    let path = temp.path().join("config.toml");
    let external = BASE_CONFIG.replace(
        "muzzle = \"muzzle.none\"",
        "muzzle = \"muzzle.none\"\nbarrel = \"barrel.long\"",
    );
    fs::write(&path, external).unwrap();
    session.pick_item("muzzle.compensator").unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("barrel = \"barrel.long\""), "{saved}");
    assert!(
        saved.contains("muzzle = \"muzzle.compensator\""),
        "{saved}"
    );
}

#[test]
fn keyboard_navigation_visits_every_slot_and_part_then_stages_and_removes() {
    let temp = TempDir::new("keyboard");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    assert_eq!(session.selected_slot(), "muzzle");

    // Down visits all 14 slots and wraps back to muzzle.
    let mut seen_slots = Vec::new();
    for _ in 0..14 {
        assert_eq!(session.handle_key(EditorKey::Down), ActionOutcome::NoChange);
        seen_slots.push(session.selected_slot());
    }
    assert_eq!(seen_slots.len(), 14);
    assert_eq!(seen_slots[0], "barrel");
    assert_eq!(seen_slots[8], "paint");
    assert_eq!(seen_slots[9], "bipod");
    assert_eq!(seen_slots[10], "bayonet");
    assert_eq!(seen_slots[13], "muzzle");
    assert_eq!(session.handle_key(EditorKey::Up), ActionOutcome::NoChange);
    assert_eq!(session.selected_slot(), "grenade_launcher");

    // In every slot, Right visits every part and wraps; Left goes back.
    let mut total_parts = 0usize;
    for slot_index in 0..14 {
        session.select_slot(slot_index);
        let slot = session.selected_slot();
        let items = session.slot_items(slot);
        let count = items.len();
        assert!(count >= 2, "{slot}: too few parts");
        let first = session.focused_item_id().unwrap().to_string();
        let mut seen = vec![first.clone()];
        for _ in 1..count {
            assert_eq!(
                session.handle_key(EditorKey::Right),
                ActionOutcome::NoChange
            );
            seen.push(session.focused_item_id().unwrap().to_string());
        }
        assert_eq!(
            session.handle_key(EditorKey::Right),
            ActionOutcome::NoChange
        );
        assert_eq!(
            session.focused_item_id(),
            Some(first.as_str()),
            "{slot}: wraps"
        );
        for _ in 0..count {
            assert_eq!(session.handle_key(EditorKey::Left), ActionOutcome::NoChange);
        }
        assert_eq!(session.focused_item_id(), Some(first.as_str()));
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), count, "{slot}: every part reachable");
        total_parts += count;
    }
    assert_eq!(total_parts, 70);

    // Enter stages the focused part, Backspace removes it, Escape closes.
    session.select_slot(0);
    session.handle_key(EditorKey::Right);
    assert_eq!(session.focused_item_id(), Some("muzzle.suppressor"));
    assert_eq!(session.handle_key(EditorKey::Enter), ActionOutcome::Changed);
    assert_eq!(
        session.config.items.get("muzzle").map(String::as_str),
        Some("muzzle.suppressor")
    );
    assert_eq!(session.plan().price, 1400);
    let saved = fs::read_to_string(temp.path().join("config.toml")).unwrap();
    assert!(saved.contains("muzzle = \"muzzle.suppressor\""));
    assert_eq!(
        session.handle_key(EditorKey::Backspace),
        ActionOutcome::Changed
    );
    assert!(!session.config.items.contains_key("muzzle"));
    assert_eq!(session.plan().price, 0);
    assert!(session.notice.as_deref().unwrap_or("").contains("Removed"));
    let saved = fs::read_to_string(temp.path().join("config.toml")).unwrap();
    assert!(!saved.contains("muzzle.suppressor"));
    assert_eq!(
        session.handle_key(EditorKey::Backspace),
        ActionOutcome::NoChange
    );
    assert!(session
        .notice
        .as_deref()
        .unwrap_or("")
        .contains("already stock"));
    assert_eq!(session.handle_key(EditorKey::Escape), ActionOutcome::Close);
}

#[test]
fn window_rect_clamps_for_small_and_offscreen_cases() {
    let normal = WindowRect::fit_to(
        ScreenRect::new(0, 0, 1280, 720),
        WINDOW_PREFERRED_WIDTH,
        WINDOW_PREFERRED_HEIGHT,
        None,
    );
    assert_eq!(
        normal,
        WindowRect {
            x: 40,
            y: 20,
            width: 1200,
            height: 680
        }
    );

    let small = WindowRect::fit_to(ScreenRect::new(0, 0, 1024, 600), 1200, 680, None);
    assert_eq!(small.x, 8);
    assert_eq!(small.y, 8);
    assert!(small.width <= 1008 && small.height <= 584);
    assert!(small.x >= 0 && small.y >= 0);
    assert!(small.x + small.width <= 1024 && small.y + small.height <= 600);

    let tiny = WindowRect::fit_to(ScreenRect::new(-1280, 40, 800, 600), 1200, 680, None);
    assert!(tiny.width <= 784 && tiny.height <= 584);
    assert!(tiny.x >= -1280 && tiny.x + tiny.width <= -480);
    assert!(tiny.y >= 40 && tiny.y + tiny.height <= 640);

    let left = WindowRect::fit_to(
        ScreenRect::new(0, 0, 1280, 720),
        1200,
        680,
        Some((-400, -300)),
    );
    assert_eq!((left.x, left.y), (0, 0));
    let right = WindowRect::fit_to(
        ScreenRect::new(0, 0, 1280, 720),
        1200,
        680,
        Some((5000, 5000)),
    );
    assert_eq!((right.x + right.width, right.y + right.height), (1280, 720));

    let huge = WindowRect {
        x: -999,
        y: 5000,
        width: 4000,
        height: 3000,
    }
    .clamp_to(ScreenRect::new(0, 0, 1280, 720));
    assert_eq!(
        huge,
        WindowRect {
            x: 0,
            y: 0,
            width: 1280,
            height: 720
        }
    );

    // The clamped 1280x720 window still gives a usable Battlefield layout.
    let temp = TempDir::new("small-layout");
    let session = make_session(
        &temp,
        "family = \"rifle\"\nrounds = 30\n[items]\n",
        Some(test_gun_model()),
        BTreeMap::new(),
    );
    let layout = EditorLayout::compute(normal.width as f32, normal.height as f32, &session);
    assert!(layout.preview.w > 600.0 && layout.preview.h > 400.0);
    assert!(layout.hints.y >= layout.preview.bottom());
    for (_, rect) in &layout.slot_cards {
        assert!(rect.y >= 0.0 && rect.bottom() <= normal.height as f32);
    }
    for (_, rect) in &layout.item_cards {
        assert!(rect.x >= layout.items_panel.x && rect.right() <= layout.items_panel.right());
        assert!(rect.y >= layout.items_panel.y && rect.bottom() <= layout.items_panel.bottom());
    }
}

#[test]
fn on_screen_key_hints_and_missing_box_marker_are_plain() {
    for phrase in [
        "Up/Down",
        "Left/Right",
        "Enter",
        "Backspace",
        "C",
        "L: card",
        "Esc",
    ] {
        assert!(KEY_HINTS.contains(phrase), "{phrase}");
    }
    for phrase in ["C", "Esc"] {
        assert!(COMPARE_KEY_HINTS.contains(phrase), "{phrase}");
    }
    let temp = TempDir::new("marker");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    let parts = session.preview_parts();
    assert_eq!(parts.len(), 1);
    let part = &parts[0];
    assert!(part.box_missing, "missing game box is called out");
    assert!(part.models.is_empty(), "no invented box is drawn");
    assert_eq!(part.min, part.anchor);
    assert_eq!(part.max, part.anchor);
    let note = session.missing_box_note().unwrap();
    assert!(note.contains(NO_BOX_NOTE), "{note}");
    assert!(note.contains("Suppressor"), "{note}");
    // A code-shape fallback is not a missing jump-in marker.
    session
        .table
        .insert("muzzle.suppressor".to_string(), String::new());
    let parts = session.preview_parts();
    assert!(!parts[0].box_missing);
    assert!(session.missing_box_note().is_none());
}

#[test]
fn drawn_boxes_match_offline_editor_fixture_for_all_slot_kinds() {
    let fixture = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("editor-offline-fixture.txt"),
    )
    .unwrap();
    let gun_bounds = GunBounds {
        min: [-0.15, -0.062, -0.023],
        max: [0.462, 0.045, 0.023],
    };
    let part_bounds = GunBounds {
        min: [-0.12, -0.03, -0.03],
        max: [0.13, 0.03, 0.03],
    };
    let gun = EditorGun::new(
        "rifle",
        "Offline fixture rifle",
        Some(0x1234),
        Some(GunModel {
            bounds: gun_bounds,
            nodes: BTreeMap::new(),
        }),
        PreviewSource::GameBounds,
        None,
    );
    let fixture_rows: Vec<(String, String, [f32; 6])> = fixture
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let values: Vec<&str> = line.split_whitespace().collect();
            let mut bounds = [0.0f32; 6];
            for (index, value) in bounds.iter_mut().enumerate() {
                *value = values[2 + index].parse().unwrap();
            }
            (values[0].to_string(), values[1].to_string(), bounds)
        })
        .collect();
    assert_eq!(fixture_rows.len(), 13);
    let mut config_text = String::from("family = \"rifle\"\nrounds = 30\n[items]\n");
    for (_, item, _) in &fixture_rows {
        let slot = item.split('.').next().unwrap();
        config_text.push_str(&format!("{slot} = \"{item}\"\n"));
    }
    let config = parse_config(&config_text).unwrap();
    let model_name = "fixture_model";
    let key = model_key64(model_name);
    let models = vec![model_key::NamedModel {
        name: model_name.to_string(),
        key,
    }];
    let mut table = BTreeMap::new();
    for (_, item, _) in &fixture_rows {
        table.insert(item.clone(), model_name.to_string());
    }
    let mut part_box = BTreeMap::new();
    part_box.insert(key, part_bounds);
    let session = EditorSession::new(config, None, gun, models, table, part_box);
    let parts = session.preview_parts();
    assert_eq!(parts.len(), 13);
    for (slot, item, expected) in &fixture_rows {
        let part = parts
            .iter()
            .find(|part| part.slot == *slot && part.item == *item)
            .unwrap_or_else(|| panic!("{slot} {item}: missing preview part"));
        assert!(!part.box_missing, "{slot}: fixture box present");
        assert_eq!(part.models.len(), 1, "{slot}: one fitted model");
        let model = &part.models[0];
        let actual = [
            model.min[0],
            model.min[1],
            model.min[2],
            model.max[0],
            model.max[1],
            model.max[2],
        ];
        for axis in 0..6 {
            assert!(
                (actual[axis] - expected[axis]).abs() < 1e-5,
                "{slot} {item} axis {axis}: editor {actual:?} vs offline {expected:?}"
            );
        }
    }
    // The projection maps those exact model boxes to panel rectangles.
    let view = session.preview_bounds().unwrap();
    let layout = EditorLayout::compute(1200.0, 680.0, &session);
    let projection = PreviewProjection::new(view, layout.preview);
    for part in &parts {
        let model = &part.models[0];
        let rect = projection.rect(model.min, model.max);
        assert!(rect.w > 0.0 && rect.h > 0.0, "{}: drawn box", part.slot);
    }
}

fn pixel(rgb: &[u8], width: u32, x: u32, y: u32) -> (u8, u8, u8) {
    let index = (y as usize * width as usize + x as usize) * 3;
    (rgb[index], rgb[index + 1], rgb[index + 2])
}

fn decode_stored_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    assert_eq!(&bytes[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut idat = Vec::new();
    while pos + 8 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        let data = &bytes[pos + 8..pos + 8 + len];
        if kind == b"IHDR" {
            width = u32::from_be_bytes(data[0..4].try_into().unwrap());
            height = u32::from_be_bytes(data[4..8].try_into().unwrap());
            assert_eq!(data[8], 8, "8-bit channels");
            assert_eq!(data[9], 2, "RGB colour type");
        } else if kind == b"IDAT" {
            idat.extend_from_slice(data);
        }
        pos += 12 + len;
    }
    assert_eq!(&idat[..2], &[0x78, 0x01]);
    let mut raw = Vec::new();
    let mut offset = 2usize;
    loop {
        let header = idat[offset];
        let len = u16::from_le_bytes([idat[offset + 1], idat[offset + 2]]) as usize;
        let nlen = u16::from_le_bytes([idat[offset + 3], idat[offset + 4]]);
        assert_eq!(nlen, !(len as u16));
        raw.extend_from_slice(&idat[offset + 5..offset + 5 + len]);
        offset += 5 + len;
        if header & 1 == 1 {
            break;
        }
    }
    let stride = width as usize * 3 + 1;
    assert_eq!(raw.len(), stride * height as usize);
    let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
    for y in 0..height as usize {
        assert_eq!(raw[y * stride], 0, "filter byte");
        rgb.extend_from_slice(&raw[y * stride + 1..(y + 1) * stride]);
    }
    (width, height, rgb)
}

#[test]
fn extras_default_off_hide_controls_and_make_extra_keys_noops() {
    let temp = TempDir::new("extras-off");
    let settings_path = temp.path().join("settings.ini");
    let settings = "; keep header\nmod_enabled = 1\n\n[extras]\n; keep extras comment\nphoto_mode = 0\nloadout_card = 0\n";
    fs::write(&settings_path, settings).unwrap();
    let text = "family = \"rifle\"\nrounds = 30\n[items]\noptic = \"optic.reddot\"\n";
    let mut part_bounds = BTreeMap::new();
    part_bounds.insert(model_key64("w_at_optic_dot_01"), part_box());
    let mut session = make_session(&temp, text, Some(test_gun_model()), part_bounds);
    session.apply_extras(user_settings::Extras::default());
    session.settings_path = Some(settings_path.clone());
    session.screenshot_dir = Some(temp.path().join("shots"));
    session.select_slot_name("optic");

    let layout = EditorLayout::compute(1200.0, 680.0, &session);
    assert_eq!(layout.photo_toggle, Rect::new(0.0, 0.0, 0.0, 0.0));
    assert_eq!(layout.card_button, Rect::new(0.0, 0.0, 0.0, 0.0));
    let hints = session.key_hints();
    assert!(!hints.contains("P: photo"), "{hints}");
    assert!(!hints.contains("L: card"), "{hints}");
    assert!(hints.contains("C: compare") && hints.contains("Esc: close"), "{hints}");
    assert_eq!(layout.hit_test(layout.compare_toggle.x + 2.0, layout.compare_toggle.y + 2.0), Some(EditorAction::CompareToggle));
    assert_eq!(fs::read_to_string(&settings_path).unwrap(), settings);

    // Photo, card and photo-only keys do nothing and write no files.
    for key in [
        EditorKey::Photo,
        EditorKey::Card,
        EditorKey::Background,
        EditorKey::Save,
    ] {
        assert_eq!(session.handle_key(key), ActionOutcome::NoChange);
    }
    // Enter in the normal editor still stages the focused part (core editor
    // behavior); it never saves a photo while photo mode is off.
    let staged = session.handle_key(EditorKey::Enter);
    assert!(matches!(staged, ActionOutcome::Changed | ActionOutcome::NoChange));
    assert_eq!(session.handle_action(EditorAction::PhotoToggle), ActionOutcome::NoChange);
    assert_eq!(session.handle_action(EditorAction::SaveLoadoutCard), ActionOutcome::NoChange);
    assert!(!session.photo.open);
    assert!(session.save_photo().is_err());
    assert!(session.save_loadout_card().is_err());
    assert!(photo::render_photo_png(&session).is_err());
    assert!(photo::save_photo_at(&mut session, "20261217-024755").is_err());
    assert!(card::render_loadout_card_png(&session).is_err());
    assert!(card::save_loadout_card_at(&mut session, "20261217-024755").is_err());
    assert!(!temp.path().join("shots").exists());

    // Core compare still stays on.
    assert_eq!(session.handle_key(EditorKey::Compare), ActionOutcome::NoChange);
    assert!(session.compare_open);
    assert_eq!(session.handle_key(EditorKey::Compare), ActionOutcome::NoChange);
    assert!(!session.compare_open);
}

#[test]
fn each_extra_toggles_independently_and_disabling_photo_closes_cleanly() {
    let temp = TempDir::new("extras-each");
    let settings_path = temp.path().join("settings.ini");
    let settings = "; keep header\nmod_enabled = 1\n\n[extras]\n; keep extras comment\nphoto_mode = 0\nloadout_card = 0\n";
    fs::write(&settings_path, settings).unwrap();
    let text = "family = \"rifle\"\nrounds = 30\n[items]\noptic = \"optic.reddot\"\n";
    let mut part_bounds = BTreeMap::new();
    part_bounds.insert(model_key64("w_at_optic_dot_01"), part_box());
    let mut session = make_session(&temp, text, Some(test_gun_model()), part_bounds);
    session.settings_path = Some(settings_path.clone());
    session.screenshot_dir = Some(temp.path().join("shots"));
    session.select_slot_name("optic");

    // Photo only: photo button and P/S work; card and L stay off.
    session.apply_extras(user_settings::Extras {
        photo_mode: true,
        ..Default::default()
    });
    let layout = EditorLayout::compute(1200.0, 680.0, &session);
    assert!(layout.photo_toggle.w > 0.0);
    assert_eq!(layout.card_button.w, 0.0);
    let hints = session.key_hints();
    assert!(hints.contains("P: photo") && !hints.contains("L: card"));
    assert_eq!(session.handle_key(EditorKey::Photo), ActionOutcome::NoChange);
    assert!(session.photo.open);
    assert_eq!(session.handle_key(EditorKey::Background), ActionOutcome::NoChange);
    assert_eq!(session.photo.background, PhotoBackground::Light);
    assert_eq!(session.handle_key(EditorKey::Save), ActionOutcome::NoChange);
    assert_eq!(fs::read_dir(temp.path().join("shots")).unwrap().count(), 1);
    assert_eq!(session.handle_key(EditorKey::Card), ActionOutcome::NoChange);
    // Switching photo off while photo mode is open closes it without a half state.
    session.apply_extras(user_settings::Extras::default());
    assert!(!session.photo.open);
    let layout = EditorLayout::compute(1200.0, 680.0, &session);
    assert!(layout.photo.is_none());
    assert_eq!(layout.photo_toggle.w, 0.0);
    assert_eq!(session.handle_key(EditorKey::Photo), ActionOutcome::NoChange);
    assert!(!session.photo.open);

    // Card only: card button and L work; photo stays off.
    session.apply_extras(user_settings::Extras {
        loadout_card: true,
        ..Default::default()
    });
    let layout = EditorLayout::compute(1200.0, 680.0, &session);
    assert!(layout.card_button.w > 0.0);
    assert_eq!(layout.photo_toggle.w, 0.0);
    assert_eq!(session.handle_key(EditorKey::Card), ActionOutcome::NoChange);
    let files: Vec<_> = fs::read_dir(temp.path().join("shots"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    assert!(files.iter().any(|name| name.starts_with("loadout-")), "{files:?}");
    let bytes = card::render_loadout_card_png(&session).unwrap();
    assert!(bytes.len() > 10_000);

    // Turning an extra off clears its leftover notice string.
    assert!(session
        .notice
        .as_deref()
        .is_some_and(|notice| notice.contains("Saved loadout card")));
    session.apply_extras(user_settings::Extras::default());
    assert!(session.notice.is_none());
}

#[test]
fn photo_mode_layout_hides_panels_and_has_button_and_hints() {
    let temp = TempDir::new("photo-layout");
    let mut session = make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    let normal = EditorLayout::compute(1200.0, 680.0, &session);
    assert!(normal.photo.is_none());
    assert!(normal.photo_toggle.w > 0.0);
    assert_eq!(
        normal.hit_test(
            normal.photo_toggle.x + normal.photo_toggle.w / 2.0,
            normal.photo_toggle.y + normal.photo_toggle.h / 2.0
        ),
        Some(EditorAction::PhotoToggle)
    );
    assert_eq!(
        session.handle_action(EditorAction::PhotoToggle),
        ActionOutcome::NoChange
    );
    assert!(session.photo.open);
    let photo = EditorLayout::compute(1200.0, 680.0, &session);
    let layout = photo.photo.as_ref().unwrap();
    assert_eq!(layout.canvas, Rect::new(0.0, 0.0, 1200.0, 680.0));
    assert!(layout.hint.y > layout.canvas.h - 40.0);
    assert!(layout.hint.bottom() <= layout.canvas.h);
    let empty = Rect::new(0.0, 0.0, 0.0, 0.0);
    assert_eq!(photo.header, empty);
    assert_eq!(photo.close, empty);
    assert_eq!(photo.compare_toggle, empty);
    assert_eq!(photo.photo_toggle, empty);
    assert_eq!(photo.card_button, empty);
    assert_eq!(photo.preview, empty);
    assert_eq!(photo.stats, empty);
    assert_eq!(photo.price, empty);
    assert_eq!(photo.items_panel, empty);
    assert_eq!(photo.hints, empty);
    assert!(photo.slot_cards.is_empty());
    assert!(photo.item_cards.is_empty());
    assert!(photo.compare.is_none());
    assert_eq!(photo.hit_test(600.0, 340.0), None);
    assert!(KEY_HINTS.contains("P: photo"));
    for phrase in ["Drag", "Wheel", "B", "Enter/S", "Esc/P"] {
        assert!(PHOTO_KEY_HINTS.contains(phrase), "{phrase}");
    }
    assert_eq!(session.handle_key(EditorKey::Escape), ActionOutcome::NoChange);
    assert!(!session.photo.open);
    assert_eq!(session.handle_key(EditorKey::Escape), ActionOutcome::Close);
    assert_eq!(session.handle_key(EditorKey::Photo), ActionOutcome::NoChange);
    assert!(session.photo.open);
    assert_eq!(session.handle_key(EditorKey::Photo), ActionOutcome::NoChange);
    assert!(!session.photo.open);
}

#[test]
fn photo_framing_pan_zoom_and_background_cycle_stay_in_bounds() {
    let temp = TempDir::new("photo-frame");
    let mut session = make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    session.open_photo();
    let rect = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let base = session.photo_projection(rect).unwrap();
    assert!((base.origin_x - 640.0).abs() < 0.01);
    assert!((base.origin_y - 360.0).abs() < 0.01);
    let view = session.preview_bounds().unwrap();
    let gun_rect = base.rect(view.min, view.max);
    assert!(gun_rect.x >= 36.0 && gun_rect.right() <= 1280.0 - 36.0 + 0.01);
    assert!(gun_rect.y >= 36.0 && gun_rect.bottom() <= 720.0 - 36.0 + 0.01);
    assert!(base.scale > 100.0);
    session.photo.zoom_by(2.0);
    let zoomed = session.photo_projection(rect).unwrap();
    assert!(zoomed.scale > base.scale);
    session.photo.zoom_by(100.0);
    assert_eq!(session.photo.zoom, PHOTO_ZOOM_MAX);
    session.photo.zoom_by(0.0001);
    assert_eq!(session.photo.zoom, PHOTO_ZOOM_MIN);
    session.photo.reset_framing();
    session.photo.pan_by(10.0, -10.0);
    assert_eq!(session.photo.pan_x, PHOTO_PAN_LIMIT);
    assert_eq!(session.photo.pan_y, -PHOTO_PAN_LIMIT);
    let panned = session.photo_projection(rect).unwrap();
    assert!((panned.origin_x - (640.0 + PHOTO_PAN_LIMIT * 1280.0)).abs() < 0.01);
    assert!((panned.origin_y - (360.0 - PHOTO_PAN_LIMIT * 720.0)).abs() < 0.01);
    session.photo.pan_by(-100.0, 100.0);
    assert_eq!(session.photo.pan_x, -PHOTO_PAN_LIMIT);
    assert_eq!(session.photo.pan_y, PHOTO_PAN_LIMIT);
    session.photo.reset_framing();
    session.handle_key(EditorKey::Right);
    assert!(session.photo.pan_x > 0.0);
    session.handle_key(EditorKey::Up);
    assert!(session.photo.pan_y < 0.0);
    let before = session.photo.zoom;
    session.handle_key(EditorKey::ZoomIn);
    assert!(session.photo.zoom > before);
    session.handle_key(EditorKey::ZoomOut);
    assert!((session.photo.zoom - before).abs() < 0.001);
    assert_eq!(session.photo.background, PhotoBackground::Dark);
    assert_eq!(
        session.handle_key(EditorKey::Background),
        ActionOutcome::NoChange
    );
    assert_eq!(session.photo.background, PhotoBackground::Light);
    session.handle_key(EditorKey::Background);
    assert_eq!(session.photo.background, PhotoBackground::Editor);
    session.handle_key(EditorKey::Background);
    assert_eq!(session.photo.background, PhotoBackground::Dark);
    let mut colors = std::collections::BTreeSet::new();
    for background in PhotoBackground::ALL {
        colors.insert(background.rgb());
    }
    assert_eq!(colors.len(), 3);
    session.photo.pan_by(0.2, 0.2);
    session.photo.zoom_by(1.5);
    session.close_photo();
    session.open_photo();
    assert_eq!(session.photo.pan_x, 0.0);
    assert_eq!(session.photo.pan_y, 0.0);
    assert_eq!(session.photo.zoom, 1.0);
}

#[test]
fn photo_file_name_sanitizes_gun_name_and_adds_timestamp() {
    assert_eq!(
        photo::photo_file_name("Duke 556", "20261217-024755"),
        "duke-556_20261217-024755.png"
    );
    assert_eq!(
        photo::photo_file_name("Hawk & Little .38", "20261217-024755"),
        "hawk-little-38_20261217-024755.png"
    );
    assert_eq!(
        photo::photo_file_name("  ", "20261217-024755"),
        "gun_20261217-024755.png"
    );
    assert_eq!(
        photo::photo_file_name("Duke 556", "../bad"),
        "duke-556_bad.png"
    );
    assert_eq!(photo::timestamp_from_unix(0), "19700101-000000");
    assert_eq!(photo::timestamp_from_unix(1_700_000_000), "20231114-221320");
    let now = photo::now_timestamp();
    assert_eq!(now.len(), 15);
    assert_eq!(&now[8..9], "-");
    let temp = TempDir::new("photo-name");
    let dir = temp.path().join("screenshots").join("bolt-on");
    fs::create_dir_all(&dir).unwrap();
    let first = photo::unique_photo_path(&dir, "Duke 556", "20261217-024755");
    assert_eq!(first, dir.join("duke-556_20261217-024755.png"));
    fs::write(&first, b"x").unwrap();
    let second = photo::unique_photo_path(&dir, "Duke 556", "20261217-024755");
    assert_eq!(second, dir.join("duke-556_20261217-024755-2.png"));
}

#[test]
fn photo_save_writes_clean_png_with_fixed_size_and_no_hint() {
    let temp = TempDir::new("photo-save");
    let mut part_bounds = BTreeMap::new();
    part_bounds.insert(model_key64("w_at_pi_suppressor_01"), part_box());
    let text = "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), part_bounds);
    session.screenshot_dir = Some(temp.path().join("screenshots").join("bolt-on"));
    session.open_photo();
    let path = photo::save_photo_at(&mut session, "20261217-024755").unwrap();
    assert_eq!(
        path,
        temp.path()
            .join("screenshots")
            .join("bolt-on")
            .join("duke-556_20261217-024755.png")
    );
    assert!(path.exists());
    assert!(session
        .photo
        .notice
        .as_deref()
        .unwrap_or("")
        .contains("Saved photo"));
    let bytes = fs::read(&path).unwrap();
    assert_eq!(&bytes[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    assert_eq!(
        u32::from_be_bytes(bytes[16..20].try_into().unwrap()),
        PHOTO_WIDTH
    );
    assert_eq!(
        u32::from_be_bytes(bytes[20..24].try_into().unwrap()),
        PHOTO_HEIGHT
    );
    assert!(
        bytes.len() > 100_000 && bytes.len() < 5_000_000,
        "png size {}",
        bytes.len()
    );
    let (width, height, rgb) = decode_stored_png(&bytes);
    assert_eq!((width, height), (PHOTO_WIDTH, PHOTO_HEIGHT));
    let background = PhotoBackground::Dark.rgb();
    assert_eq!(pixel(&rgb, width, 0, 0), background);
    assert_eq!(pixel(&rgb, width, width - 1, height - 1), background);
    assert_eq!(pixel(&rgb, width, width / 2, height - 24), background);
    let mut non_background = 0usize;
    for y in 100..height - 100 {
        for x in 100..width - 100 {
            if pixel(&rgb, width, x, y) != background {
                non_background += 1;
            }
        }
    }
    assert!(non_background > 10_000, "gun drawn: {non_background}");
    let second = photo::save_photo_at(&mut session, "20261217-024755").unwrap();
    assert!(second.ends_with("duke-556_20261217-024755-2.png"));
    session.photo.background = PhotoBackground::Light;
    let light = photo::render_photo_png(&session).unwrap();
    let (light_width, light_height, light_rgb) = decode_stored_png(&light);
    assert_eq!(
        pixel(&light_rgb, light_width, 0, 0),
        PhotoBackground::Light.rgb()
    );
    assert_ne!(pixel(&light_rgb, light_width, 0, 0), background);
    assert_eq!(
        pixel(&light_rgb, light_width, light_width / 2, light_height - 24),
        PhotoBackground::Light.rgb()
    );
    let temp2 = TempDir::new("photo-nogun");
    let mut missing = make_session(&temp2, BASE_CONFIG, None, BTreeMap::new());
    missing.screenshot_dir = Some(temp2.path().join("shots"));
    missing.open_photo();
    assert!(photo::save_photo_at(&mut missing, "20261217-024755").is_err());
    assert!(!temp2
        .path()
        .join("shots")
        .join("duke-556_20261217-024755.png")
        .exists());
}

#[test]
fn loadout_card_button_and_key_save_card_without_changing_config() {
    let temp = TempDir::new("card-button");
    let mut session = make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    session.screenshot_dir = Some(temp.path().join("screenshots").join("bolt-on"));
    let layout = EditorLayout::compute(1200.0, 680.0, &session);
    assert!(layout.card_button.w > 0.0);
    assert!(layout.card_button.right() < layout.photo_toggle.x);
    assert_eq!(
        layout.hit_test(
            layout.card_button.x + layout.card_button.w / 2.0,
            layout.card_button.y + layout.card_button.h / 2.0
        ),
        Some(EditorAction::SaveLoadoutCard)
    );
    let config_before = fs::read(temp.path().join("config.toml")).unwrap();
    assert_eq!(
        session.handle_action(EditorAction::SaveLoadoutCard),
        ActionOutcome::NoChange
    );
    assert!(session
        .notice
        .as_deref()
        .unwrap_or("")
        .contains("Saved loadout card"));
    assert_eq!(
        fs::read(temp.path().join("config.toml")).unwrap(),
        config_before
    );
    let dir = temp.path().join("screenshots").join("bolt-on");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    assert_eq!(
        session.handle_key(EditorKey::Card),
        ActionOutcome::NoChange
    );
    assert!(fs::read_dir(&dir).unwrap().count() >= 2);
    assert_eq!(
        fs::read(temp.path().join("config.toml")).unwrap(),
        config_before
    );
    let count = fs::read_dir(&dir).unwrap().count();
    session.open_photo();
    assert_eq!(
        session.handle_key(EditorKey::Card),
        ActionOutcome::NoChange
    );
    assert_eq!(fs::read_dir(&dir).unwrap().count(), count);
}

#[test]
fn loadout_card_layout_and_stock_gun() {
    let layout =
        card::LoadoutCardLayout::compute(card::CARD_WIDTH as f32, card::CARD_HEIGHT as f32);
    for rect in [
        layout.header,
        layout.gun_panel,
        layout.parts_panel,
        layout.stats_panel,
        layout.footer,
    ] {
        assert!(rect.x >= 0.0 && rect.y >= 0.0);
        assert!(rect.right() <= card::CARD_WIDTH as f32);
        assert!(rect.bottom() <= card::CARD_HEIGHT as f32);
    }
    assert!(layout.gun_panel.right() < layout.parts_panel.x);
    assert!(layout.gun_panel.bottom() < layout.stats_panel.y);
    assert!(layout.parts_panel.bottom() < layout.stats_panel.y);

    let temp = TempDir::new("card-stock");
    let session = make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    let data = card::card_data(&session);
    assert!(data.stock);
    assert!(data.parts.is_empty());
    assert!(data.subtitle().contains("STOCK"));
    assert!(data.plan_changes.is_empty());
    for row in &data.stat_rows {
        assert_eq!(row.delta(), 0.0);
    }
    let bytes = card::render_loadout_card_png(&session).unwrap();
    let (width, height, rgb) = decode_stored_png(&bytes);
    assert_eq!((width, height), (card::CARD_WIDTH, card::CARD_HEIGHT));
    assert_eq!(pixel(&rgb, width, 0, 0), card::CARD_BACKGROUND);
    let mut non_background = 0usize;
    for y in 0..height {
        for x in 0..width {
            if pixel(&rgb, width, x, y) != card::CARD_BACKGROUND {
                non_background += 1;
            }
        }
    }
    assert!(non_background > 10_000, "card drawn: {non_background}");
    assert!(bytes.len() > 10_000 && bytes.len() < 5_000_000);
}

#[test]
fn loadout_card_every_slot_filled_and_long_names() {
    let temp = TempDir::new("card-all-slots");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nbarrel = \"barrel.long\"\noptic = \"optic.reddot\"\nunderbarrel = \"underbarrel.angled\"\nlaser = \"laser.dbla\"\nmagazine = \"magazine.extended\"\nstock = \"stock.heavy\"\nammo = \"ammo.ap\"\ncharm = \"charm.dogtag\"\npaint = \"paint.olive\"\nbipod = \"bipod.harris\"\nbayonet = \"bayonet.blade\"\nflashlight = \"flashlight.torch\"\ngrenade_launcher = \"grenade_launcher.m203\"\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    session.gun.name =
        "Duke 556 Very Long Test Gun Name That Keeps Going Beyond The Header".to_string();
    let data = card::card_data(&session);
    assert!(!data.stock);
    assert_eq!(data.parts.len(), 14);
    for slot in bolt_on_mod::catalogue::SLOTS {
        assert!(data.parts.iter().any(|part| part.slot == slot), "{slot}");
    }
    assert!(data.parts.iter().any(|part| part.name == "Suppressor"));
    assert!(data.parts.iter().any(|part| part.name == "Long barrel"));
    let fitted = card::fit_text("A very long part display name that keeps going", 2, 252.0);
    assert!(fitted.ends_with("..."));
    assert!(card::text_width(&fitted, 2) <= 252.0);
    let bytes = card::render_loadout_card_png(&session).unwrap();
    let (width, height, _) = decode_stored_png(&bytes);
    assert_eq!((width, height), (card::CARD_WIDTH, card::CARD_HEIGHT));
    assert!(bytes.len() > 10_000);
}

#[test]
fn loadout_card_stats_match_panel() {
    let temp = TempDir::new("card-stats");
    let mut part_bounds = BTreeMap::new();
    part_bounds.insert(model_key64("w_at_optic_dot_01"), part_box());
    part_bounds.insert(model_key64("w_at_pi_suppressor_01"), part_box());
    let text = "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\noptic = \"optic.reddot\"\n";
    let session = make_session(&temp, text, Some(test_gun_model()), part_bounds);
    let data = card::card_data(&session);
    assert_eq!(
        data.stat_rows,
        session.compare_stat_rows(CompareSource::Stock, CompareSource::Current)
    );
    let panel_rows = session.stat_rows(None);
    for (index, row) in panel_rows.iter().enumerate() {
        assert!((data.stat_rows[index].right - row.current).abs() < 0.001);
    }
    for label in ["damage", "ads", "noise", "recoil"] {
        assert!(
            data.plan_changes
                .iter()
                .any(|change| change.label == label),
            "{label}"
        );
    }
    let bytes = card::render_loadout_card_png(&session).unwrap();
    let (width, height, _) = decode_stored_png(&bytes);
    assert_eq!((width, height), (card::CARD_WIDTH, card::CARD_HEIGHT));
    assert!(bytes.len() > 10_000);
}

#[test]
fn loadout_card_file_name_and_second_save_suffix() {
    assert_eq!(
        card::loadout_card_file_name("Duke 556", "20261217-024755"),
        "loadout-duke-556_20261217-024755.png"
    );
    assert_eq!(
        card::loadout_card_file_name("Hawk & Little .38", "20261217-024755"),
        "loadout-hawk-little-38_20261217-024755.png"
    );
    assert_eq!(
        card::loadout_card_file_name("  ", "20261217-024755"),
        "loadout-gun_20261217-024755.png"
    );
    assert_eq!(
        card::loadout_card_file_name("Duke 556", "../bad"),
        "loadout-duke-556_bad.png"
    );
    let temp = TempDir::new("card-name");
    let dir = temp.path().join("screenshots").join("bolt-on");
    fs::create_dir_all(&dir).unwrap();
    let first = card::unique_loadout_card_path(&dir, "Duke 556", "20261217-024755");
    assert_eq!(
        first,
        dir.join("loadout-duke-556_20261217-024755.png")
    );
    fs::write(&first, b"x").unwrap();
    let second = card::unique_loadout_card_path(&dir, "Duke 556", "20261217-024755");
    assert_eq!(
        second,
        dir.join("loadout-duke-556_20261217-024755-2.png")
    );
}

#[test]
fn loadout_card_save_writes_1280x720_png_and_does_not_change_settings() {
    let temp = TempDir::new("card-save");
    let settings_path = temp.path().join("settings.ini");
    let settings = "; keep header\nmod_enabled = 1\n";
    fs::write(&settings_path, settings).unwrap();
    let text = "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\noptic = \"optic.reddot\"\n";
    let mut part_bounds = BTreeMap::new();
    part_bounds.insert(model_key64("w_at_optic_dot_01"), part_box());
    part_bounds.insert(model_key64("w_at_pi_suppressor_01"), part_box());
    let mut session = make_session(&temp, text, Some(test_gun_model()), part_bounds);
    session.settings_path = Some(settings_path.clone());
    session.screenshot_dir = Some(temp.path().join("screenshots").join("bolt-on"));
    let config_before = fs::read(temp.path().join("config.toml")).unwrap();
    let settings_before = fs::read(&settings_path).unwrap();
    let config_state = session.config.clone();
    let plan_before = session.plan();
    let path = card::save_loadout_card_at(&mut session, "20261217-024755").unwrap();
    assert_eq!(
        path,
        temp.path()
            .join("screenshots")
            .join("bolt-on")
            .join("loadout-duke-556_20261217-024755.png")
    );
    assert!(path.exists());
    assert!(session
        .notice
        .as_deref()
        .unwrap_or("")
        .contains("Saved loadout card"));
    let bytes = fs::read(&path).unwrap();
    assert_eq!(&bytes[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    assert_eq!(
        u32::from_be_bytes(bytes[16..20].try_into().unwrap()),
        card::CARD_WIDTH
    );
    assert_eq!(
        u32::from_be_bytes(bytes[20..24].try_into().unwrap()),
        card::CARD_HEIGHT
    );
    assert!(
        bytes.len() > 10_000 && bytes.len() < 5_000_000,
        "png size {}",
        bytes.len()
    );
    assert_eq!(
        fs::read(temp.path().join("config.toml")).unwrap(),
        config_before
    );
    assert_eq!(fs::read(&settings_path).unwrap(), settings_before);
    assert_eq!(session.config, config_state);
    assert_eq!(session.plan(), plan_before);
    let second = card::save_loadout_card_at(&mut session, "20261217-024755").unwrap();
    assert_eq!(
        second,
        temp.path()
            .join("screenshots")
            .join("bolt-on")
            .join("loadout-duke-556_20261217-024755-2.png")
    );
    assert!(second.exists());

    let temp2 = TempDir::new("card-nogun");
    let mut missing = make_session(&temp2, BASE_CONFIG, None, BTreeMap::new());
    missing.screenshot_dir = Some(temp2.path().join("shots"));
    assert!(card::save_loadout_card_at(&mut missing, "20261217-024755").is_err());
    assert!(missing
        .notice
        .as_deref()
        .unwrap_or("")
        .contains("no gun model box"));
    assert!(!temp2
        .path()
        .join("shots")
        .join("loadout-duke-556_20261217-024755.png")
        .exists());
}

#[test]
fn held_non_repeatable_editor_keys_run_once() {
    let temp = TempDir::new("key-repeat");
    let mut session = make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    assert_eq!(
        session.handle_key_event(EditorKey::Photo, false),
        ActionOutcome::NoChange
    );
    assert!(session.photo.open);
    assert_eq!(
        session.handle_key_event(EditorKey::Photo, true),
        ActionOutcome::NoChange
    );
    assert!(session.photo.open, "held Photo closed the photo view");
    assert_eq!(
        session.handle_key_event(EditorKey::Escape, false),
        ActionOutcome::NoChange
    );
    assert!(!session.photo.open);
    assert_eq!(
        session.handle_key_event(EditorKey::Escape, true),
        ActionOutcome::NoChange
    );
    assert!(!session.photo.open);

    assert_eq!(
        session.handle_key_event(EditorKey::Compare, false),
        ActionOutcome::NoChange
    );
    assert!(session.compare_open);
    assert_eq!(
        session.handle_key_event(EditorKey::Compare, true),
        ActionOutcome::NoChange
    );
    assert!(session.compare_open);
    assert_eq!(
        session.handle_key_event(EditorKey::Escape, true),
        ActionOutcome::NoChange
    );
    assert!(session.compare_open);
    assert_eq!(
        session.handle_key_event(EditorKey::Escape, false),
        ActionOutcome::NoChange
    );
    assert!(!session.compare_open);
    assert_eq!(
        session.handle_key_event(EditorKey::Escape, true),
        ActionOutcome::NoChange
    );
    assert_eq!(
        session.handle_key_event(EditorKey::Escape, false),
        ActionOutcome::Close
    );

    // Held Enter/Save writes one photo and held Card writes one card.
    let mut photo_session =
        make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    photo_session.screenshot_dir = Some(temp.path().join("photos"));
    photo_session.open_photo();
    assert_eq!(
        photo_session.handle_key_event(EditorKey::Enter, false),
        ActionOutcome::NoChange
    );
    assert_eq!(fs::read_dir(temp.path().join("photos")).unwrap().count(), 1);
    assert_eq!(
        photo_session.handle_key_event(EditorKey::Enter, true),
        ActionOutcome::NoChange
    );
    assert_eq!(
        fs::read_dir(temp.path().join("photos")).unwrap().count(),
        1,
        "held Enter wrote another photo"
    );

    let mut card_session = make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    card_session.screenshot_dir = Some(temp.path().join("cards"));
    assert_eq!(
        card_session.handle_key_event(EditorKey::Card, false),
        ActionOutcome::NoChange
    );
    assert_eq!(fs::read_dir(temp.path().join("cards")).unwrap().count(), 1);
    assert_eq!(
        card_session.handle_key_event(EditorKey::Card, true),
        ActionOutcome::NoChange
    );
    assert_eq!(
        fs::read_dir(temp.path().join("cards")).unwrap().count(),
        1,
        "held Card wrote another card"
    );

    // Photo pan and zoom repeat while held.
    let mut pan_session = make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    pan_session.open_photo();
    assert_eq!(
        pan_session.handle_key_event(EditorKey::Right, true),
        ActionOutcome::NoChange
    );
    assert!(pan_session.photo.pan_x > 0.0);
    let zoom_before = pan_session.photo.zoom;
    assert_eq!(
        pan_session.handle_key_event(EditorKey::ZoomIn, true),
        ActionOutcome::NoChange
    );
    assert!(pan_session.photo.zoom > zoom_before);
}

#[test]
fn minimized_window_rect_and_wm_size_stay_untouched() {
    let screen = ScreenRect::new(0, 0, 1280, 720);
    let minimized = WindowRect {
        x: -32000,
        y: -32000,
        width: 160,
        height: 28,
    };
    assert_eq!(clamp_window_rect(minimized, screen, true), minimized);
    assert_eq!(
        clamp_window_rect(minimized, screen, false),
        WindowRect {
            x: 0,
            y: 0,
            width: 160,
            height: 28,
        }
    );
    assert!(window_size_is_minimized(1));
    assert!(!window_size_is_minimized(0));
    assert!(!window_size_is_minimized(2));
    assert!(mouse_leave_keeps_drag(true));
    assert!(!mouse_leave_keeps_drag(false));
}

#[test]
fn new_slot_items_pick_save_and_parse_round_trip() {
    let temp = TempDir::new("new-slots-roundtrip");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\n";
    let mut session = make_session(&temp, text, Some(test_gun_model()), BTreeMap::new());
    let picks = [
        ("bipod", "bipod.harris"),
        ("bayonet", "bayonet.blade"),
        ("flashlight", "flashlight.torch"),
        ("grenade_launcher", "grenade_launcher.m203"),
    ];
    for (_, item) in picks {
        session.pick_item(item).unwrap_or_else(|why| panic!("{item}: {why}"));
    }
    let path = temp.path().join("config.toml");
    let saved = fs::read_to_string(&path).unwrap();
    for (slot, item) in picks {
        assert!(
            saved.contains(&format!("{slot} = \"{item}\"")),
            "{slot} missing from saved config: {saved}"
        );
    }
    let parsed = parse_config(&saved).unwrap();
    assert_eq!(parsed.family, "rifle");
    for (slot, item) in picks {
        assert_eq!(parsed.items.get(slot).map(String::as_str), Some(item));
    }
    let reloaded = make_session(&temp, &saved, Some(test_gun_model()), BTreeMap::new());
    let parts = reloaded.preview_parts();
    assert_eq!(parts.len(), 4, "four new parts have preview boxes");
    let slots: BTreeMap<&str, &str> = parts
        .iter()
        .map(|part| (part.slot.as_str(), part.item.as_str()))
        .collect();
    for (slot, item) in picks {
        assert_eq!(slots.get(slot).copied(), Some(item), "{slot} preview");
    }
    // Picking a stock choice removes the line on save and still parses.
    let mut session2 = reloaded;
    session2.pick_item("flashlight.none").unwrap();
    let saved2 = fs::read_to_string(&path).unwrap();
    assert!(!saved2.contains("flashlight ="), "{saved2}");
    let parsed2 = parse_config(&saved2).unwrap();
    assert!(!parsed2.items.contains_key("flashlight"));
    assert_eq!(parsed2.items.get("bipod").map(String::as_str), Some("bipod.harris"));
    assert_eq!(
        parsed2.items.get("grenade_launcher").map(String::as_str),
        Some("grenade_launcher.m203")
    );
}

fn gun_fit_session(
    temp: &TempDir,
    text: &str,
    family: &str,
    class: Option<&str>,
    slots: Option<Vec<&str>>,
    detected: bool,
    last_known: bool,
) -> EditorSession {
    let path = temp.path().join("config.toml");
    fs::write(&path, text).unwrap();
    let config = parse_config(text).unwrap();
    let gun = EditorGun::new(
        family,
        "Test gun",
        None,
        Some(test_gun_model()),
        PreviewSource::GameBounds,
        None,
    )
    .with_gun_class(class.map(str::to_string), slots.map(|list| list.into_iter().map(str::to_string).collect()))
    .with_detection(detected, last_known);
    EditorSession::new(
        config,
        Some(path),
        gun,
        model_key::game_model_catalog(),
        table(),
        BTreeMap::new(),
    )
}

#[test]
fn gun_fit_rules_grey_reject_and_ignore_non_fitting_parts_per_family() {
    let temp = TempDir::new("gun-fit-pistol");
    let text = "family = \"pistol\"\nrounds = 15\n[items]\nmuzzle = \"muzzle.suppressor\"\n";
    let path = temp.path().join("config.toml");
    let mut pistol = gun_fit_session(&temp, text, "pistol", None, None, true, false);
    // Simulate a saved selection made under another gun/class, now non-fitting.
    let mut saved_items = pistol.config.items.clone();
    saved_items.insert("barrel".to_string(), "barrel.long".to_string());
    saved_items.insert("stock".to_string(), "stock.heavy".to_string());
    pistol.config.items = saved_items;
    assert!(pistol.gun_supports_slot("muzzle"));
    assert!(pistol.gun_supports_slot("flashlight"));
    assert!(!pistol.gun_supports_slot("barrel"));
    assert!(!pistol.gun_supports_slot("stock"));
    assert!(!pistol.gun_supports_slot("laser"));
    assert!(!pistol.gun_supports_slot("bayonet"));
    let reason = pistol.item_blocked("barrel.long").unwrap();
    assert!(reason.contains("Does not fit pistol"), "{reason}");
    assert!(pistol.item_blocked("muzzle.suppressor").is_none());

    // Non-fitting items cannot be picked or staged and leave the file alone.
    let before = fs::read_to_string(&path).unwrap();
    let err = pistol.pick_item("barrel.long").unwrap_err();
    assert!(err.contains("Does not fit pistol"), "{err}");
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    assert!(!pistol.item_selected("barrel.long"));
    assert!(pistol.select_slot_name("barrel"));
    assert!(!pistol.move_part(1), "all barrel items are non-fitting");
    let stage_err = pistol.stage_focused().unwrap_err();
    assert!(stage_err.contains("Does not fit pistol"), "{stage_err}");
    assert_eq!(fs::read_to_string(&path).unwrap(), before);

    // Non-fitting saved selections are ignored by stats, compare, placements and preview.
    assert_eq!(pistol.fitted_items().len(), 1);
    assert_eq!(
        pistol.fitted_items().get("muzzle").map(String::as_str),
        Some("muzzle.suppressor")
    );
    assert!(!pistol
        .compare_items(CompareSource::Current)
        .contains_key("barrel"));
    assert!(pistol.preview_parts().iter().all(|part| part.slot != "barrel" && part.slot != "stock"));
    assert!(pistol.preview_parts().iter().any(|part| part.slot == "muzzle"));
    assert!(pistol.placements().iter().all(|part| part.slot != "barrel" && part.slot != "stock"));
    let card = card::card_data(&pistol);
    assert!(card.parts.iter().all(|part| part.slot != "barrel" && part.slot != "stock"));
    assert!(card.parts.iter().any(|part| part.slot == "muzzle"));
    let current_stats = pistol.stat_values(None).0;
    let blocked_preview = pistol.stat_values(Some("barrel.long"));
    assert_eq!(blocked_preview.0, blocked_preview.1);
    assert_eq!(blocked_preview.0, current_stats);
    let clean = gun_fit_session(
        &temp,
        "family = \"pistol\"\nrounds = 15\n[items]\nmuzzle = \"muzzle.suppressor\"\n",
        "pistol",
        None,
        None,
        true,
        false,
    );
    assert_eq!(pistol.plan(), clean.plan());
    assert_eq!(pistol.compare_items(CompareSource::Current), clean.compare_items(CompareSource::Current));

    // Revolver class uses its exact slot list even though the family is pistol.
    let revolver = gun_fit_session(
        &temp,
        "family = \"pistol\"\nrounds = 12\n[items]\n",
        "pistol",
        Some("revolver"),
        Some(vec!["muzzle", "optic", "laser", "ammo", "charm", "paint", "flashlight"]),
        true,
        false,
    );
    assert!(revolver.gun_supports_slot("muzzle"));
    assert!(!revolver.gun_supports_slot("magazine"));
    let revolver_reason = revolver.item_blocked("magazine.extended").unwrap();
    assert!(revolver_reason.contains("Does not fit this gun (revolver)"), "{revolver_reason}");
    assert!(revolver.item_blocked("muzzle.suppressor").is_none());

    // Shotgun supports bayonet, launcher, magazine, stock, barrel, laser and
    // underbarrel, but rejects bipod.
    let shotgun = gun_fit_session(
        &temp,
        "family = \"shotgun\"\nrounds = 6\n[items]\n",
        "shotgun",
        None,
        None,
        true,
        false,
    );
    assert!(shotgun.gun_supports_slot("bayonet"));
    assert!(shotgun.gun_supports_slot("grenade_launcher"));
    assert!(shotgun.gun_supports_slot("magazine"));
    assert!(shotgun.gun_supports_slot("stock"));
    assert!(shotgun.gun_supports_slot("barrel"));
    assert!(shotgun.gun_supports_slot("laser"));
    assert!(shotgun.gun_supports_slot("underbarrel"));
    assert!(!shotgun.gun_supports_slot("bipod"));
    assert!(shotgun.item_blocked("bayonet.blade").is_none());
    assert!(shotgun.item_blocked("magazine.extended").is_none());
    assert!(shotgun.item_blocked("barrel.long").is_none());
    assert!(shotgun.item_blocked("stock.folding").is_none());
    assert!(shotgun.item_blocked("laser.dbla").is_none());
    assert!(shotgun.item_blocked("bipod.harris").is_some());

    // Launcher class keeps only its exact slots.
    let launcher = gun_fit_session(
        &temp,
        "family = \"rifle\"\nrounds = 1\n[items]\n",
        "rifle",
        Some("launcher"),
        Some(vec!["muzzle", "optic", "ammo", "charm", "paint", "flashlight"]),
        true,
        false,
    );
    assert!(launcher.gun_supports_slot("muzzle"));
    assert!(!launcher.gun_supports_slot("bayonet"));
    assert!(!launcher.gun_supports_slot("magazine"));
    assert!(launcher
        .item_blocked("bayonet.blade")
        .unwrap()
        .contains("Does not fit this gun (launcher)"));

    // Last-known fallback and no-gun behavior, plus live gun refresh.
    let mut unknown = gun_fit_session(
        &temp,
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\nbarrel = \"barrel.long\"\n",
        "rifle",
        None,
        None,
        false,
        false,
    );
    assert_eq!(unknown.gun_fit_label(), "No gun detected");
    assert!(unknown
        .item_blocked("muzzle.suppressor")
        .unwrap()
        .contains("No gun detected"));
    assert!(unknown.fitted_items().is_empty());
    assert!(unknown.compare_items(CompareSource::Current).is_empty());
    let last = EditorGun::new(
        "rifle",
        "Last rifle",
        None,
        Some(test_gun_model()),
        PreviewSource::GameBounds,
        None,
    )
    .with_detection(true, true);
    unknown.apply_gun(last.clone(), true);
    assert!(unknown.gun.last_known);
    assert!(unknown.item_blocked("barrel.long").is_none());
    assert_eq!(unknown.fitted_items().len(), 2);
    unknown.apply_gun(last, false);
    assert!(unknown
        .item_blocked("barrel.long")
        .unwrap()
        .contains("Gun turned off"));
    assert!(unknown.fitted_items().is_empty());
    assert!(unknown.plan().price == 0);
}

#[test]
fn greyed_config_parts_do_not_block_a_fitting_part_on_conflict() {
    let temp = TempDir::new("greyed-conflict");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\nbarrel = \"barrel.short\"\n";
    let path = temp.path().join("config.toml");
    let launcher = gun_fit_session(
        &temp,
        text,
        "rifle",
        Some("launcher"),
        Some(vec!["muzzle", "optic", "underbarrel", "ammo", "charm", "paint", "flashlight"]),
        true,
        false,
    );
    assert!(launcher.gun_supports_slot("underbarrel"));
    assert!(!launcher.gun_supports_slot("barrel"));
    assert_eq!(launcher.fitted_items().len(), 0);
    assert!(
        launcher.item_blocked("underbarrel.bipod").is_none(),
        "greyed barrel blocked a fitting bipod: {:?}",
        launcher.item_blocked("underbarrel.bipod")
    );
    let current = launcher.stat_values(None).0;
    let preview = launcher.stat_values(Some("underbarrel.angled")).1;
    assert_ne!(preview, current, "fitting underbarrel contributed nothing");
    assert_eq!(launcher.plan().price, 0);
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn editor_blocks_items_that_do_not_fit_the_config_family() {
    let temp = TempDir::new("config-family-fit");
    let text = "family = \"pistol\"\nrounds = 15\n[items]\n";
    let path = temp.path().join("config.toml");
    let mut session = gun_fit_session(&temp, text, "rifle", None, None, true, false);
    assert!(session
        .item_blocked("muzzle.suppressor")
        .is_none());
    let reason = session.item_blocked("barrel.long").unwrap();
    assert!(
        reason.contains("Does not fit config family (pistol)"),
        "{reason}"
    );
    assert!(session
        .item_blocked("barrel.none")
        .unwrap()
        .contains("Does not fit config family (pistol)"));
    let before = fs::read_to_string(&path).unwrap();
    let err = session.pick_item("barrel.long").unwrap_err();
    assert!(err.contains("Does not fit config family (pistol)"), "{err}");
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    assert!(!session.config.items.contains_key("barrel"));
}

#[test]
fn editor_refuses_to_remove_or_stage_a_greyed_slot_or_item() {
    let temp = TempDir::new("greyed-remove");
    let text = "family = \"rifle\"\nrounds = 30\n[items]\nbarrel = \"barrel.long\"\nmuzzle = \"muzzle.suppressor\"\n";
    let path = temp.path().join("config.toml");
    let mut pistol = gun_fit_session(&temp, text, "pistol", None, None, true, false);
    assert!(pistol.select_slot_name("barrel"));
    let before = fs::read_to_string(&path).unwrap();
    assert_eq!(
        pistol.handle_key(EditorKey::Backspace),
        ActionOutcome::NoChange
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    assert!(pistol.notice.as_deref().unwrap_or("").contains("Does not fit"));
    assert_eq!(
        pistol.handle_key(EditorKey::Enter),
        ActionOutcome::NoChange
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), before);

    // A gun turned off in settings.ini is greyed too: no remove, no stage.
    let last = EditorGun::new(
        "pistol",
        "Blocked pistol",
        None,
        Some(test_gun_model()),
        PreviewSource::GameBounds,
        None,
    );
    pistol.apply_gun(last.clone(), false);
    assert!(pistol.select_slot_name("muzzle"));
    let before_blocked = fs::read_to_string(&path).unwrap();
    assert_eq!(
        pistol.handle_key(EditorKey::Backspace),
        ActionOutcome::NoChange
    );
    assert_eq!(
        pistol.handle_key(EditorKey::Enter),
        ActionOutcome::NoChange
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), before_blocked);
    assert!(pistol.config.items.contains_key("muzzle"));
    assert!(pistol
        .notice
        .as_deref()
        .unwrap_or("")
        .contains("Gun turned off"));

    // No gun detected: every slot is greyed, so remove and stage are refused.
    let temp2 = TempDir::new("greyed-no-gun");
    let mut unknown = gun_fit_session(&temp2, text, "rifle", None, None, false, false);
    assert!(unknown.select_slot_name("muzzle"));
    assert_eq!(
        unknown.handle_key(EditorKey::Backspace),
        ActionOutcome::NoChange
    );
    assert_eq!(
        unknown.handle_key(EditorKey::Enter),
        ActionOutcome::NoChange
    );
    assert!(unknown.config.items.contains_key("muzzle"));
    assert!(unknown
        .notice
        .as_deref()
        .unwrap_or("")
        .contains("No gun detected"));
}

#[test]
fn editor_layout_clamps_long_item_lists_and_small_windows() {
    let temp = TempDir::new("small-layout-clamp");
    let mut session = make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    assert!(session.select_slot_name("optic"));
    for (width, height) in [
        (320.0_f32, 320.0_f32),
        (640.0, 320.0),
        (320.0, 240.0),
        (640.0, 240.0),
    ] {
        let layout = EditorLayout::compute(width, height, &session);
        assert!(
            layout.preview.right() <= width + 0.01,
            "{width}x{height}: preview right {}",
            layout.preview.right()
        );
        for (_, rect) in &layout.slot_cards {
            assert!(
                rect.x >= 0.0 && rect.right() <= width + 0.01 && rect.bottom() <= height + 0.01,
                "{width}x{height}: slot card outside window {rect:?}"
            );
        }
        assert_eq!(
            layout.item_cards.len(),
            session.slot_items("optic").len(),
            "{width}x{height}: every part needs a card"
        );
        for (id, rect) in &layout.item_cards {
            assert!(
                rect.x >= layout.items_panel.x - 0.01
                    && rect.right() <= layout.items_panel.right() + 0.01
                    && rect.y >= layout.items_panel.y - 0.01
                    && rect.bottom() <= layout.items_panel.bottom() + 0.01,
                "{width}x{height}: card {id} outside item panel {rect:?} in {:?}",
                layout.items_panel
            );
            assert!(
                rect.bottom() <= height + 0.01,
                "{width}x{height}: card {id} below window"
            );
            let hit = layout.hit_test(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
            assert_eq!(hit, Some(EditorAction::PickItem(id.clone())));
        }
        assert!(
            layout.hints.bottom() <= height + 0.01,
            "{width}x{height}: hints below window"
        );
        assert!(
            layout.preview.bottom() <= layout.stats.y + 0.01,
            "{width}x{height}: preview overlaps stats"
        );
    }
}

#[test]
fn small_window_compare_layout_keeps_both_panels_inside_the_window() {
    let temp = TempDir::new("small-compare-layout");
    let mut session = make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    session.open_compare();
    for (width, height) in [(320.0_f32, 240.0_f32), (640.0, 240.0), (640.0, 320.0)] {
        let layout = EditorLayout::compute(width, height, &session);
        let compare = layout.compare.as_ref().unwrap();
        for panel in [&compare.left, &compare.right] {
            assert!(
                panel.rect.x >= 0.0 && panel.rect.right() <= width + 0.01,
                "{width}x{height}: compare panel outside width"
            );
            assert!(
                panel.rect.bottom() <= height + 0.01,
                "{width}x{height}: compare panel below window"
            );
            assert!(
                panel.parts.bottom() <= panel.rect.bottom() + 0.01,
                "{width}x{height}: parts box below compare panel {panel:?}"
            );
            for (source, rect) in &panel.source_buttons {
                assert!(
                    rect.right() <= panel.rect.right() + 0.01 && rect.bottom() <= height + 0.01,
                    "{width}x{height}: source button {source:?} outside panel {rect:?}"
                );
            }
        }
        assert!(compare.delta.bottom() <= height + 0.01);
    }
}

#[test]
fn reload_preserves_editor_state_and_applies_config_keys_effects_and_extras() {
    let temp = TempDir::new("editor-reload-state");
    let mut session = make_session(&temp, BASE_CONFIG, Some(test_gun_model()), BTreeMap::new());
    session.select_slot_name("barrel");
    assert!(session.move_part(1));
    let focused_before = session.focused_item_id().unwrap().to_string();
    session.open_compare();
    let snapshot_before = session.last_compared.clone();
    assert!(session.compare_open);

    let new_config = parse_config(
        "family = \"rifle\"\nrounds = 30\n[items]\nbarrel = \"barrel.long\"\nmuzzle = \"muzzle.suppressor\"\n",
    )
    .unwrap();
    let keys = EditorKeys {
        compare: b'X' as u32,
        photo: b'Q' as u32,
        ..Default::default()
    };
    let mut effects = stats::PartEffects::default();
    effects.set("muzzle.suppressor", stats::EffectField::Damage, 2.0);
    let table = table();
    let reload = EditorReload {
        config: new_config.clone(),
        keys: keys.clone(),
        part_effects: effects.clone(),
        extras: user_settings::Extras {
            badge: true,
            photo_mode: true,
            loadout_card: true,
        },
        mod_enabled: true,
        gun_allowed: true,
        only_listed: true,
        table: table.clone(),
    };
    assert!(session.apply_reload(reload.clone()));
    assert_eq!(session.selected_slot(), "barrel");
    assert_eq!(session.focused_item_id(), Some(focused_before.as_str()));
    assert!(session.compare_open, "reload closed compare");
    assert_eq!(session.last_compared, snapshot_before);
    assert_eq!(session.config.items, new_config.items);
    assert_eq!(session.keys, keys);
    assert_eq!(session.part_effects, effects);
    assert_eq!(session.extras, reload.extras);
    assert!(session.only_listed);
    assert_eq!(session.table, table);
    assert!(
        session.selected_item_id("barrel") == Some("barrel.long")
            || session.config.items.get("barrel").map(String::as_str) == Some("barrel.long")
    );
    assert!(!session.apply_reload(reload), "unchanged reload reported a change");

    // An open photo view closes cleanly when F3 turns photo mode off.
    session.close_compare();
    assert!(session.open_photo());
    let photo_off = EditorReload {
        config: new_config,
        keys,
        part_effects: effects,
        extras: user_settings::Extras {
            badge: true,
            photo_mode: false,
            loadout_card: true,
        },
        mod_enabled: true,
        gun_allowed: true,
        only_listed: true,
        table,
    };
    assert!(session.apply_reload(photo_off.clone()));
    assert!(!session.photo.open, "photo stayed open after reload disabled it");
    assert_eq!(session.selected_slot(), "barrel");
    assert_eq!(session.focused_item_id(), Some(focused_before.as_str()));
    assert!(!session.apply_reload(photo_off));
}

#[test]
fn dpi_scaling_keeps_96_and_scales_badge_and_text_sizes() {
    assert_eq!(scale_for_dpi(120, 96), 120);
    assert_eq!(scale_for_dpi(26, 96), 26);
    assert_eq!(scale_for_dpi(12, 96), 12);
    assert_eq!(scale_for_dpi(120, 144), 180);
    assert_eq!(scale_for_dpi(26, 144), 39);
    assert_eq!(scale_for_dpi(12, 144), 18);
    assert_eq!(scale_for_dpi(120, 192), 240);
    assert_eq!(scale_for_dpi(13, 144), 20);
    assert_eq!(scale_for_dpi(0, 144), 0);
    assert_eq!(scale_for_dpi(10, 0), 10);
    assert_eq!(scale_for_dpi(10, 72), 10);
}
