// SPDX-License-Identifier: GPL-3.0-or-later
//! Loadout card export for the in-mod attachment editor.
//!
//! A card is one 1280x720 PNG with the gun side view, the gun name, every
//! fitted add-on part by slot and display name, and the changed stats. It
//! reuses the photo mode offscreen renderer and never changes the loadout,
//! `settings.ini` or the game.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config;
use crate::editor::{
    pretty_item_name, pretty_slot, CompareSource, CompareStatRow, EditorSession, Rect,
};
use crate::photo::{self, Canvas, PhotoState};
use crate::weapon::STAT_NAMES;

pub const CARD_WIDTH: u32 = 1280;
pub const CARD_HEIGHT: u32 = 720;
pub const CARD_BACKGROUND: (u8, u8, u8) = (21, 23, 26);
pub const CARD_PANEL: (u8, u8, u8) = (24, 27, 31);
pub const CARD_BORDER: (u8, u8, u8) = (52, 57, 63);
pub const CARD_TEXT: (u8, u8, u8) = (205, 210, 214);
pub const CARD_MUTED: (u8, u8, u8) = (132, 140, 148);
pub const CARD_ACCENT: (u8, u8, u8) = (164, 174, 148);
pub const CARD_WARN: (u8, u8, u8) = (188, 146, 128);

#[derive(Clone, Debug, PartialEq)]
pub struct LoadoutCardLayout {
    pub header: Rect,
    pub gun_name: Rect,
    pub subtitle: Rect,
    pub brand: Rect,
    pub gun_panel: Rect,
    pub parts_panel: Rect,
    pub stats_panel: Rect,
    pub footer: Rect,
}

impl LoadoutCardLayout {
    pub fn compute(width: f32, height: f32) -> Self {
        let width = width.max(640.0);
        let height = height.max(360.0);
        let margin = 40.0f32;
        let inner_w = width - margin * 2.0;
        let header = Rect::new(margin, 28.0, inner_w, 72.0);
        let gun_name = Rect::new(margin, 30.0, (inner_w - 220.0).max(120.0), 40.0);
        let subtitle = Rect::new(margin, 74.0, (inner_w - 220.0).max(120.0), 22.0);
        let brand = Rect::new(width - margin - 200.0, 36.0, 200.0, 24.0);
        let top = 112.0f32;
        let top_h = ((height - top - 40.0) * 0.55).clamp(220.0, 320.0);
        let parts_w = (inner_w * 0.36).clamp(320.0, 460.0);
        let gun_w = (inner_w - parts_w - 24.0).max(240.0);
        let gun_panel = Rect::new(margin, top, gun_w, top_h);
        let parts_panel = Rect::new(gun_panel.right() + 24.0, top, parts_w, top_h);
        let stats_y = top + top_h + 20.0;
        let stats_panel = Rect::new(
            margin,
            stats_y,
            inner_w,
            (height - stats_y - 40.0).max(120.0),
        );
        let footer = Rect::new(margin, height - 30.0, inner_w, 18.0);
        Self {
            header,
            gun_name,
            subtitle,
            brand,
            gun_panel,
            parts_panel,
            stats_panel,
            footer,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CardPart {
    pub slot: &'static str,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CardPlanChange {
    pub label: &'static str,
    pub value: f32,
    pub delta: f32,
    pub absolute: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoadoutCardData {
    pub gun_name: String,
    pub family: String,
    pub stock: bool,
    pub parts: Vec<CardPart>,
    pub stat_rows: [CompareStatRow; 5],
    pub plan_changes: Vec<CardPlanChange>,
}

impl LoadoutCardData {
    pub fn subtitle(&self) -> String {
        let family = self.family.to_ascii_uppercase();
        if self.stock {
            format!("{family}  /  STOCK BUILD")
        } else {
            format!("{family}  /  {} PARTS", self.parts.len())
        }
    }
}

/// Collect the card text and stat rows from the current editor session. This
/// is read-only: it never writes files or changes the session.
pub fn card_data(session: &EditorSession) -> LoadoutCardData {
    let parts: Vec<CardPart> = crate::catalogue::SLOTS
        .iter()
        .filter_map(|slot| {
            let id = session.config.items.get(*slot)?;
            if config::is_stock_item(id) {
                return None;
            }
            Some(CardPart {
                slot,
                name: pretty_item_name(id).to_string(),
            })
        })
        .collect();
    let stock = parts.is_empty();
    let stat_rows = session.compare_stat_rows(CompareSource::Stock, CompareSource::Current);
    let stock_plan = config::plan_for_items_with_effects(
        &BTreeMap::new(),
        session.config.rounds,
        &session.config.optic_zoom,
        &session.part_effects,
    )
    .unwrap_or_else(|_| session.plan());
    let fitted_plan = session.plan();
    let plan_changes = STAT_NAMES
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            let stock_value = stock_plan.stats[index];
            let fitted_value = fitted_plan.stats[index];
            let delta = fitted_value - stock_value;
            if !delta.is_finite() || delta.abs() < 0.005 {
                return None;
            }
            Some(CardPlanChange {
                label: name,
                value: fitted_value,
                delta,
                absolute: *name == "zoom" || *name == "pen",
            })
        })
        .collect();
    LoadoutCardData {
        gun_name: session.gun.name.clone(),
        family: session.gun.family.clone(),
        stock,
        parts,
        stat_rows,
        plan_changes,
    }
}

pub fn loadout_card_file_name(gun_name: &str, timestamp: &str) -> String {
    let stamp: String = timestamp
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_')
        .collect();
    let stamp = if stamp.is_empty() {
        "card".to_string()
    } else {
        stamp
    };
    format!("loadout-{}_{}.png", photo::slug(gun_name), stamp)
}

pub fn unique_loadout_card_path(dir: &Path, gun_name: &str, timestamp: &str) -> PathBuf {
    let base = loadout_card_file_name(gun_name, timestamp);
    let first = dir.join(&base);
    if !first.exists() {
        return first;
    }
    let stem = base.strip_suffix(".png").unwrap_or(&base);
    for index in 2..10_000u32 {
        let candidate = dir.join(format!("{stem}-{index}.png"));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{stem}-10000.png"))
}

pub fn save_loadout_card(session: &mut EditorSession) -> Result<PathBuf, String> {
    let timestamp = photo::now_timestamp();
    save_loadout_card_at(session, &timestamp)
}

pub fn save_loadout_card_at(
    session: &mut EditorSession,
    timestamp: &str,
) -> Result<PathBuf, String> {
    if !session.extras.loadout_card {
        return Err("loadout card is off in settings.ini [extras]".to_string());
    }
    let result: Result<PathBuf, String> = (|| {
        let bytes = render_loadout_card_png(session)?;
        let dir = session
            .screenshot_dir
            .clone()
            .unwrap_or_else(|| PathBuf::from("screenshots").join("bolt-on"));
        fs::create_dir_all(&dir).map_err(|why| format!("cannot create {}: {why}", dir.display()))?;
        let path = unique_loadout_card_path(&dir, &session.gun.name, timestamp);
        fs::write(&path, bytes).map_err(|why| format!("cannot write {}: {why}", path.display()))?;
        Ok(path)
    })();
    match &result {
        Ok(path) => session.notice = Some(format!("Saved loadout card: {}", path.display())),
        Err(why) => session.notice = Some(why.clone()),
    }
    result
}

/// Render one 1280x720 loadout card PNG. The card is read-only and uses the
/// photo mode side-view renderer for the gun, fitted parts and reticle.
pub fn render_loadout_card_png(session: &EditorSession) -> Result<Vec<u8>, String> {
    if !session.extras.loadout_card {
        return Err("loadout card is off in settings.ini [extras]".to_string());
    }
    let gun = session
        .gun
        .bounds
        .filter(|bounds| bounds.is_sane())
        .ok_or_else(|| "no gun model box from the game yet; loadout card not saved".to_string())?;
    let parts = session.preview_parts();
    let view = session
        .preview_bounds_for_parts(&parts)
        .ok_or_else(|| "no gun model box from the game yet; loadout card not saved".to_string())?;
    let data = card_data(session);
    let layout = LoadoutCardLayout::compute(CARD_WIDTH as f32, CARD_HEIGHT as f32);
    let mut canvas = Canvas::new(
        CARD_WIDTH as usize,
        CARD_HEIGHT as usize,
        CARD_BACKGROUND,
    );
    for panel in [layout.gun_panel, layout.parts_panel, layout.stats_panel] {
        canvas.fill_rect(panel, CARD_PANEL);
        canvas.stroke_rect(panel, CARD_BORDER);
    }
    draw_fitted_text(&mut canvas, &data.gun_name, layout.gun_name, 3, CARD_TEXT);
    draw_fitted_text(&mut canvas, &data.subtitle(), layout.subtitle, 2, CARD_ACCENT);
    draw_fitted_text_right(&mut canvas, "BOLT-ON", layout.brand, 2, CARD_ACCENT);
    let scene_rect = layout.gun_panel.inset(14.0);
    let projection = photo::photo_projection(view, scene_rect, &PhotoState::default());
    photo::draw_scene(
        &mut canvas,
        &projection,
        gun,
        &parts,
        session.current_reticle(),
        CARD_PANEL,
    );
    draw_parts(&mut canvas, &layout, &data);
    draw_stats(&mut canvas, &layout, &data);
    draw_fitted_text(
        &mut canvas,
        "BOLT-ON LOADOUT CARD",
        layout.footer,
        1,
        CARD_MUTED,
    );
    Ok(photo::encode_png(
        CARD_WIDTH,
        CARD_HEIGHT,
        &canvas.pixels,
    ))
}

fn draw_parts(canvas: &mut Canvas, layout: &LoadoutCardLayout, data: &LoadoutCardData) {
    let panel = layout.parts_panel;
    draw_text(
        canvas,
        "FITTED PARTS",
        panel.x + 16.0,
        panel.y + 12.0,
        2,
        CARD_ACCENT,
    );
    if data.stock {
        draw_text(
            canvas,
            "STOCK BUILD",
            panel.x + 16.0,
            panel.y + 56.0,
            2,
            CARD_TEXT,
        );
        draw_text(
            canvas,
            "NO ADD-ON PARTS FITTED",
            panel.x + 16.0,
            panel.y + 84.0,
            2,
            CARD_MUTED,
        );
        return;
    }
    let list_top = panel.y + 44.0;
    let list_h = (panel.bottom() - 12.0 - list_top).max(20.0);
    let row_h = (list_h / data.parts.len().max(1) as f32).clamp(16.0, 24.0);
    let slot_w = 148.0f32;
    let name_x = panel.x + 16.0 + slot_w;
    let name_w = (panel.right() - 16.0 - name_x).max(40.0);
    for (index, part) in data.parts.iter().enumerate() {
        let y = list_top + index as f32 * row_h;
        draw_fitted_text(
            canvas,
            &pretty_slot(part.slot).to_uppercase(),
            Rect::new(panel.x + 16.0, y, slot_w - 8.0, row_h),
            2,
            CARD_MUTED,
        );
        draw_fitted_text(
            canvas,
            &part.name,
            Rect::new(name_x, y, name_w, row_h),
            2,
            CARD_TEXT,
        );
    }
}

fn draw_stats(canvas: &mut Canvas, layout: &LoadoutCardLayout, data: &LoadoutCardData) {
    let panel = layout.stats_panel;
    draw_text(
        canvas,
        "STATS",
        panel.x + 16.0,
        panel.y + 12.0,
        2,
        CARD_ACCENT,
    );
    let left_x = panel.x + 16.0;
    let row_h = ((panel.h - 48.0) / 5.0).clamp(20.0, 30.0);
    let label_w = 150.0f32;
    let bar_x = left_x + label_w + 8.0;
    let bar_w = 200.0f32;
    let value_x = left_x + 420.0;
    let delta_x = left_x + 486.0;
    for (index, row) in data.stat_rows.iter().enumerate() {
        let y = panel.y + 42.0 + index as f32 * row_h;
        draw_fitted_text(
            canvas,
            row.label,
            Rect::new(left_x, y, label_w, row_h),
            2,
            CARD_MUTED,
        );
        if row.has_bar() {
            let bar_y = y + row_h / 2.0 - 5.0;
            canvas.fill_rect(Rect::new(bar_x, bar_y, bar_w, 10.0), CARD_BACKGROUND);
            let width = bar_w * (row.right / row.max).clamp(0.0, 1.0);
            canvas.fill_rect(Rect::new(bar_x, bar_y, width, 10.0), CARD_ACCENT);
        }
        draw_fitted_text(
            canvas,
            &row.right_text(),
            Rect::new(value_x, y, 60.0, row_h),
            2,
            CARD_TEXT,
        );
        let delta = row.delta_text();
        if !delta.is_empty() {
            let color = if row.delta() > 0.0 {
                CARD_ACCENT
            } else {
                CARD_WARN
            };
            draw_fitted_text(
                canvas,
                &delta,
                Rect::new(delta_x, y, 60.0, row_h),
                2,
                color,
            );
        }
    }
    let right_x = panel.x + 600.0;
    draw_text(
        canvas,
        "PLAN CHANGES",
        right_x,
        panel.y + 12.0,
        2,
        CARD_MUTED,
    );
    if data.plan_changes.is_empty() {
        draw_text(
            canvas,
            "NO STAT CHANGES",
            right_x,
            panel.y + 48.0,
            2,
            CARD_MUTED,
        );
        return;
    }
    let col_w = ((panel.right() - 16.0 - right_x) / 2.0).max(120.0);
    let row_h = 24.0f32;
    let top = panel.y + 42.0;
    for (index, change) in data.plan_changes.iter().enumerate() {
        let col = index % 2;
        let row = index / 2;
        let x = right_x + col as f32 * col_w;
        let y = top + row as f32 * row_h;
        let text = plan_change_text(change);
        draw_fitted_text(
            canvas,
            &text,
            Rect::new(x, y, col_w - 8.0, row_h),
            2,
            CARD_TEXT,
        );
    }
}

fn plan_change_text(change: &CardPlanChange) -> String {
    let label = change.label.to_ascii_uppercase();
    if change.absolute {
        format!("{label} {:.2} ({:+.2})", change.value, change.delta)
    } else {
        format!("{label} {:.0} ({:+.0})", change.value, change.delta)
    }
}

fn draw_fitted_text(
    canvas: &mut Canvas,
    text: &str,
    rect: Rect,
    scale: i32,
    color: (u8, u8, u8),
) {
    let fitted = fit_text(text, scale, rect.w);
    let text_h = 7.0 * scale as f32;
    let y = rect.y + ((rect.h - text_h) / 2.0).max(0.0);
    draw_text(canvas, &fitted, rect.x, y, scale, color);
}

fn draw_fitted_text_right(
    canvas: &mut Canvas,
    text: &str,
    rect: Rect,
    scale: i32,
    color: (u8, u8, u8),
) {
    let fitted = fit_text(text, scale, rect.w);
    let width = text_width(&fitted, scale);
    let text_h = 7.0 * scale as f32;
    let y = rect.y + ((rect.h - text_h) / 2.0).max(0.0);
    draw_text(canvas, &fitted, rect.right() - width, y, scale, color);
}

pub fn text_width(text: &str, scale: i32) -> f32 {
    text.chars().count() as f32 * 6.0 * scale as f32
}

pub fn fit_text(text: &str, scale: i32, max_width: f32) -> String {
    let clean: String = text
        .chars()
        .map(|ch| {
            let upper = ch.to_ascii_uppercase();
            if upper.is_ascii() {
                upper
            } else {
                '?'
            }
        })
        .collect();
    let advance = 6.0 * scale as f32;
    let max_chars = (max_width / advance).floor().max(0.0) as usize;
    if clean.chars().count() <= max_chars {
        return clean;
    }
    if max_chars <= 3 {
        return ".".repeat(max_chars);
    }
    let keep = max_chars - 3;
    let mut out: String = clean.chars().take(keep).collect();
    out.push_str("...");
    out
}

fn draw_text(
    canvas: &mut Canvas,
    text: &str,
    x: f32,
    y: f32,
    scale: i32,
    color: (u8, u8, u8),
) {
    let scale = scale.max(1);
    let mut cursor = x.round() as i32;
    let top = y.round() as i32;
    for ch in text.chars() {
        let glyph = glyph(ch.to_ascii_uppercase());
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            canvas.set(
                                cursor + col * scale + sx,
                                top + row as i32 * scale + sy,
                                color,
                            );
                        }
                    }
                }
            }
        }
        cursor += 6 * scale;
    }
}

fn glyph(ch: char) -> [u8; 7] {
    match ch {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x1F],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '.' => [0, 0, 0, 0, 0, 0x06, 0x06],
        ',' => [0, 0, 0, 0, 0x06, 0x04, 0x08],
        ':' => [0, 0x06, 0x06, 0, 0x06, 0x06, 0],
        ';' => [0, 0x06, 0x06, 0, 0x06, 0x04, 0x08],
        '-' => [0, 0, 0, 0x1F, 0, 0, 0],
        '+' => [0, 0x04, 0x04, 0x1F, 0x04, 0x04, 0],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '\'' => [0x04, 0x04, 0x08, 0, 0, 0, 0],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '=' => [0, 0x1F, 0, 0x1F, 0, 0, 0],
        '&' => [0x0C, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0D],
        '%' => [0x19, 0x19, 0x02, 0x04, 0x08, 0x13, 0x13],
        '#' => [0x0A, 0x0A, 0x1F, 0x0A, 0x1F, 0x0A, 0x0A],
        '_' => [0, 0, 0, 0, 0, 0, 0x1F],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0, 0x04],
        '?' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0, 0x04],
        ' ' => [0; 7],
        _ => [0x0E, 0x11, 0x01, 0x02, 0x04, 0, 0x04],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_text_truncates_long_names_with_ellipsis() {
        let fitted = fit_text("A very long gun name that keeps going", 2, 120.0);
        assert!(fitted.ends_with("..."));
        assert!(text_width(&fitted, 2) <= 120.0);
        assert_eq!(fit_text("Duke 556", 2, 200.0), "DUKE 556");
        assert_eq!(fit_text("", 2, 200.0), "");
    }

    #[test]
    fn layout_keeps_all_panels_inside_the_card() {
        let layout = LoadoutCardLayout::compute(CARD_WIDTH as f32, CARD_HEIGHT as f32);
        for rect in [
            layout.header,
            layout.gun_panel,
            layout.parts_panel,
            layout.stats_panel,
            layout.footer,
        ] {
            assert!(rect.x >= 0.0 && rect.y >= 0.0);
            assert!(rect.right() <= CARD_WIDTH as f32);
            assert!(rect.bottom() <= CARD_HEIGHT as f32);
        }
        assert!(layout.gun_panel.right() < layout.parts_panel.x);
        assert!(layout.gun_panel.bottom() < layout.stats_panel.y);
        assert!(layout.parts_panel.bottom() < layout.stats_panel.y);
    }
}
