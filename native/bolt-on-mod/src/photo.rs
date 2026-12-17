// SPDX-License-Identifier: GPL-3.0-or-later
//! Photo mode for the in-mod attachment editor.
//!
//! Photo mode is a pure state and layout layer shared by the Windows panel and
//! the offscreen PNG renderer. The live GDI panel cannot capture only the gun
//! area cleanly, so a saved picture is rendered offscreen in the same side-view
//! style at 1280x720 with no panels, buttons, hint line or window frame.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::editor::{EditorSession, PreviewProjection, Rect};
use crate::reticle::{self, Reticle};
use crate::shape::{GunBounds, ShapeKind};

pub const PHOTO_WIDTH: u32 = 1280;
pub const PHOTO_HEIGHT: u32 = 720;
pub const PHOTO_PAN_LIMIT: f32 = 0.45;
pub const PHOTO_ZOOM_MIN: f32 = 0.5;
pub const PHOTO_ZOOM_MAX: f32 = 3.0;
pub const PHOTO_ZOOM_STEP: f32 = 1.15;
pub const PHOTO_PAN_STEP: f32 = 0.04;
pub const PHOTO_KEY_HINTS: &str =
    "Drag: move  ·  Wheel: zoom  ·  B: background  ·  Enter/S: save  ·  Esc/P: back";

const COLOR_GUN_BODY: (u8, u8, u8) = (78, 83, 88);
const COLOR_GUN_LIGHT: (u8, u8, u8) = (96, 102, 108);
const COLOR_GUN_DARK: (u8, u8, u8) = (55, 59, 63);
const COLOR_GUN_EDGE: (u8, u8, u8) = (116, 123, 130);
const COLOR_PART: (u8, u8, u8) = (139, 146, 153);
const COLOR_PART_DARK: (u8, u8, u8) = (100, 106, 113);
const COLOR_PART_EDGE: (u8, u8, u8) = (177, 184, 190);
const COLOR_WARN: (u8, u8, u8) = (188, 146, 128);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhotoBackground {
    Dark,
    Light,
    Editor,
}

impl PhotoBackground {
    pub const ALL: [PhotoBackground; 3] = [
        PhotoBackground::Dark,
        PhotoBackground::Light,
        PhotoBackground::Editor,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PhotoBackground::Dark => "dark",
            PhotoBackground::Light => "light",
            PhotoBackground::Editor => "editor",
        }
    }

    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            PhotoBackground::Dark => (10, 12, 14),
            PhotoBackground::Light => (232, 234, 236),
            PhotoBackground::Editor => (21, 23, 26),
        }
    }

    pub fn hint_rgb(self) -> (u8, u8, u8) {
        match self {
            PhotoBackground::Light => (70, 76, 82),
            PhotoBackground::Dark | PhotoBackground::Editor => (132, 140, 148),
        }
    }

    pub fn next(self) -> Self {
        match self {
            PhotoBackground::Dark => PhotoBackground::Light,
            PhotoBackground::Light => PhotoBackground::Editor,
            PhotoBackground::Editor => PhotoBackground::Dark,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhotoState {
    pub open: bool,
    pub background: PhotoBackground,
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    pub notice: Option<String>,
}

impl Default for PhotoState {
    fn default() -> Self {
        Self {
            open: false,
            background: PhotoBackground::Dark,
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            notice: None,
        }
    }
}

impl PhotoState {
    pub fn reset_framing(&mut self) {
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.zoom = 1.0;
    }

    pub fn pan_by(&mut self, dx: f32, dy: f32) {
        if dx.is_finite() {
            self.pan_x = (self.pan_x + dx).clamp(-PHOTO_PAN_LIMIT, PHOTO_PAN_LIMIT);
        }
        if dy.is_finite() {
            self.pan_y = (self.pan_y + dy).clamp(-PHOTO_PAN_LIMIT, PHOTO_PAN_LIMIT);
        }
    }

    pub fn zoom_by(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.zoom = (self.zoom * factor).clamp(PHOTO_ZOOM_MIN, PHOTO_ZOOM_MAX);
        }
    }

    pub fn cycle_background(&mut self) -> PhotoBackground {
        self.background = self.background.next();
        self.background
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhotoLayout {
    pub canvas: Rect,
    pub hint: Rect,
}

/// Project the gun and fitted parts into the photo canvas with the current
/// pan and zoom. The gun is centred at the default framing.
pub fn photo_projection(view: GunBounds, rect: Rect, state: &PhotoState) -> PreviewProjection {
    let pad = 36.0f32;
    let avail_w = (rect.w - pad * 2.0).max(20.0);
    let avail_h = (rect.h - pad * 2.0).max(20.0);
    let span_x = (view.max[0] - view.min[0]).abs().max(0.001);
    let span_y = (view.max[1] - view.min[1]).abs().max(0.001);
    let fit = (avail_w / span_x).min(avail_h / span_y).max(0.0001);
    let zoom = if state.zoom.is_finite() {
        state.zoom.clamp(PHOTO_ZOOM_MIN, PHOTO_ZOOM_MAX)
    } else {
        1.0
    };
    let pan_x = if state.pan_x.is_finite() {
        state.pan_x.clamp(-PHOTO_PAN_LIMIT, PHOTO_PAN_LIMIT)
    } else {
        0.0
    };
    let pan_y = if state.pan_y.is_finite() {
        state.pan_y.clamp(-PHOTO_PAN_LIMIT, PHOTO_PAN_LIMIT)
    } else {
        0.0
    };
    PreviewProjection {
        scale: fit * zoom,
        origin_x: rect.x + rect.w / 2.0 + pan_x * rect.w,
        origin_y: rect.y + rect.h / 2.0 + pan_y * rect.h,
        center_x: (view.min[0] + view.max[0]) / 2.0,
        center_y: (view.min[1] + view.max[1]) / 2.0,
    }
}

pub(crate) fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "gun".to_string()
    } else {
        out
    }
}

pub fn photo_file_name(gun_name: &str, timestamp: &str) -> String {
    let stamp: String = timestamp
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_')
        .collect();
    let stamp = if stamp.is_empty() {
        "photo".to_string()
    } else {
        stamp
    };
    format!("{}_{}.png", slug(gun_name), stamp)
}

/// UTC timestamp in `YYYYMMDD-HHMMSS` form for file names.
pub fn timestamp_from_unix(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

pub fn now_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    timestamp_from_unix(secs)
}

pub fn unique_photo_path(dir: &Path, gun_name: &str, timestamp: &str) -> PathBuf {
    let base = photo_file_name(gun_name, timestamp);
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

pub fn save_photo(session: &mut EditorSession) -> Result<PathBuf, String> {
    let timestamp = now_timestamp();
    save_photo_at(session, &timestamp)
}

pub fn save_photo_at(session: &mut EditorSession, timestamp: &str) -> Result<PathBuf, String> {
    if !session.extras.photo_mode {
        return Err("photo mode is off in settings.ini [extras]".to_string());
    }
    let result: Result<PathBuf, String> = (|| {
        let bytes = render_photo_png(session)?;
        let dir = session
            .screenshot_dir
            .clone()
            .unwrap_or_else(|| PathBuf::from("screenshots").join("bolt-on"));
        fs::create_dir_all(&dir).map_err(|why| format!("cannot create {}: {why}", dir.display()))?;
        let path = unique_photo_path(&dir, &session.gun.name, timestamp);
        fs::write(&path, bytes).map_err(|why| format!("cannot write {}: {why}", path.display()))?;
        Ok(path)
    })();
    match &result {
        Ok(path) => session.photo.notice = Some(format!("Saved photo: {}", path.display())),
        Err(why) => session.photo.notice = Some(why.clone()),
    }
    result
}

/// Render the current build offscreen at 1280x720 with no UI or hint line.
pub fn render_photo_png(session: &EditorSession) -> Result<Vec<u8>, String> {
    if !session.extras.photo_mode {
        return Err("photo mode is off in settings.ini [extras]".to_string());
    }
    let gun = session
        .gun
        .bounds
        .filter(|bounds| bounds.is_sane())
        .ok_or_else(|| "no gun model box from the game yet; photo not saved".to_string())?;
    let mut canvas = Canvas::new(
        PHOTO_WIDTH as usize,
        PHOTO_HEIGHT as usize,
        session.photo.background.rgb(),
    );
    let rect = Rect::new(0.0, 0.0, PHOTO_WIDTH as f32, PHOTO_HEIGHT as f32);
    let parts = session.preview_parts();
    let view = session
        .preview_bounds_for_parts(&parts)
        .ok_or_else(|| "no gun model box from the game yet; photo not saved".to_string())?;
    let projection = photo_projection(view, rect, &session.photo);
    draw_scene(
        &mut canvas,
        &projection,
        gun,
        &parts,
        session.current_reticle(),
        session.photo.background.rgb(),
    );
    Ok(encode_png(PHOTO_WIDTH, PHOTO_HEIGHT, &canvas.pixels))
}

/// Draw the gun, fitted parts and chosen reticle into a canvas with a given
/// projection. Shared by photo mode and the loadout card renderer.
pub(crate) fn draw_scene(
    canvas: &mut Canvas,
    projection: &PreviewProjection,
    gun: GunBounds,
    parts: &[crate::editor::PreviewPart],
    reticle: Option<Reticle>,
    background: (u8, u8, u8),
) {
    draw_gun(canvas, projection, gun);
    for part in parts {
        draw_part(canvas, projection, part, background);
    }
    if let Some(reticle) = reticle {
        if let Some((cx, cy, radius)) =
            crate::editor::reticle_placement_for_parts(parts, projection)
        {
            draw_reticle(canvas, reticle, cx, cy, radius, background);
        }
    }
}

fn draw_gun(canvas: &mut Canvas, projection: &PreviewProjection, gun: GunBounds) {
    let x0 = gun.min[0];
    let y0 = gun.min[1];
    let lx = gun.length().max(0.001);
    let ly = gun.height().max(0.001);
    let px = |f: f32| projection.sx(x0 + lx * f);
    let py = |f: f32| projection.sy(y0 + ly * f);
    let polygon = |points: &[(f32, f32)]| -> Vec<(f32, f32)> {
        points.iter().map(|(fx, fy)| (px(*fx), py(*fy))).collect()
    };
    let body = polygon(&[
        (0.20, 0.28),
        (0.57, 0.28),
        (0.60, 0.50),
        (0.57, 0.70),
        (0.26, 0.70),
        (0.20, 0.56),
    ]);
    canvas.fill_polygon(&body, COLOR_GUN_BODY);
    let stock = polygon(&[
        (0.02, 0.34),
        (0.21, 0.28),
        (0.21, 0.64),
        (0.05, 0.76),
        (0.00, 0.68),
    ]);
    canvas.fill_polygon(&stock, COLOR_GUN_DARK);
    let barrel = Rect::new(
        px(0.56),
        py(0.56),
        (px(0.94) - px(0.56)).abs(),
        (py(0.43) - py(0.56)).abs().max(3.0),
    );
    canvas.fill_rect(barrel, COLOR_GUN_LIGHT);
    let handguard = Rect::new(
        px(0.50),
        py(0.64),
        (px(0.79) - px(0.50)).abs(),
        (py(0.34) - py(0.64)).abs(),
    );
    canvas.fill_rect(handguard, COLOR_GUN_DARK);
    let grip = polygon(&[
        (0.27, 0.31),
        (0.36, 0.31),
        (0.33, 0.03),
        (0.35, 0.00),
        (0.26, 0.02),
    ]);
    canvas.fill_polygon(&grip, COLOR_GUN_DARK);
    let trigger = Rect::new(
        px(0.37),
        py(0.28),
        (px(0.48) - px(0.37)).abs(),
        (py(0.17) - py(0.28)).abs().max(3.0),
    );
    canvas.fill_rect(trigger, COLOR_GUN_DARK);
    canvas.line(
        px(0.22),
        py(0.70),
        px(0.56),
        py(0.70),
        COLOR_GUN_EDGE,
    );
    canvas.line(
        px(0.22),
        py(0.56),
        px(0.56),
        py(0.56),
        COLOR_GUN_EDGE,
    );
}

fn draw_part(
    canvas: &mut Canvas,
    projection: &PreviewProjection,
    part: &crate::editor::PreviewPart,
    background: (u8, u8, u8),
) {
    if part.box_missing {
        let (mx, my) = projection.point(part.anchor);
        canvas.stroke_rect(Rect::new(mx - 6.0, my - 6.0, 12.0, 12.0), COLOR_WARN);
        canvas.line(mx - 4.0, my, mx + 4.0, my, COLOR_WARN);
        canvas.line(mx, my - 4.0, mx, my + 4.0, COLOR_WARN);
        return;
    }
    if part.models.is_empty() {
        let rect = projection.rect(part.min, part.max);
        let fill = if part.uses_game_model() {
            COLOR_PART
        } else {
            COLOR_PART_DARK
        };
        paint_part_shape(canvas, rect, part.kind, fill, background);
        return;
    }
    for model in &part.models {
        let rect = projection.rect(model.min, model.max);
        let fill = if model.tint != [1.0, 1.0, 1.0, 1.0] {
            tint_rgb(model.tint)
        } else if part.uses_game_model() {
            COLOR_PART
        } else {
            COLOR_PART_DARK
        };
        paint_part_shape(canvas, rect, model.kind, fill, background);
    }
}

fn draw_reticle(
    canvas: &mut Canvas,
    reticle: Reticle,
    cx: f32,
    cy: f32,
    radius: f32,
    background: (u8, u8, u8),
) {
    let (main, halo) = reticle::colors(background);
    for mark in reticle::marks(reticle, cx, cy, radius) {
        match mark {
            reticle::ReticleMark::Line { x1, y1, x2, y2 } => {
                for (dx, dy) in [
                    (0.0, 0.0),
                    (1.0, 0.0),
                    (-1.0, 0.0),
                    (0.0, 1.0),
                    (0.0, -1.0),
                ] {
                    canvas.line(x1 + dx, y1 + dy, x2 + dx, y2 + dy, halo);
                }
                canvas.line(x1, y1, x2, y2, main);
            }
            reticle::ReticleMark::Dot { x, y, r } => {
                canvas.fill_circle(x, y, r + 1.0, halo);
                canvas.fill_circle(x, y, r, main);
            }
        }
    }
}

fn tint_rgb(tint: [f32; 4]) -> (u8, u8, u8) {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    (channel(tint[0]), channel(tint[1]), channel(tint[2]))
}

fn paint_part_shape(
    canvas: &mut Canvas,
    rect: Rect,
    kind: ShapeKind,
    fill: (u8, u8, u8),
    background: (u8, u8, u8),
) {
    let r = Rect::new(
        rect.x.round(),
        rect.y.round(),
        rect.w.max(5.0).round(),
        rect.h.max(3.0).round(),
    );
    match kind {
        ShapeKind::Tube => {
            canvas.fill_rect(r, fill);
            canvas.line(
                r.x + 3.0,
                r.y + r.h / 2.0,
                r.right() - 3.0,
                r.y + r.h / 2.0,
                COLOR_GUN_DARK,
            );
        }
        ShapeKind::Ring => {
            canvas.fill_rect(r, fill);
            let hole = r.inset((r.h * 0.28).clamp(1.5, 5.0));
            canvas.fill_rect(hole, background);
        }
        ShapeKind::Stick => {
            canvas.fill_rect(r, fill);
            canvas.line(
                r.x + r.w / 2.0,
                r.y + 2.0,
                r.x + r.w / 2.0,
                r.bottom() - 2.0,
                COLOR_PART_EDGE,
            );
        }
        ShapeKind::Block | ShapeKind::Box => {
            canvas.fill_rect(r, fill);
            let inset = Rect::new(
                r.x + 2.0,
                r.y + 2.0,
                (r.w - 4.0).max(1.0),
                (r.h - 4.0).max(1.0),
            );
            canvas.fill_rect(inset, COLOR_PART_DARK);
        }
    }
}

pub(crate) struct Canvas {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) pixels: Vec<u8>,
}

impl Canvas {
    pub(crate) fn new(width: usize, height: usize, background: (u8, u8, u8)) -> Self {
        let mut row = Vec::with_capacity(width * 3);
        for _ in 0..width {
            row.extend_from_slice(&[background.0, background.1, background.2]);
        }
        let mut pixels = Vec::with_capacity(width * height * 3);
        for _ in 0..height {
            pixels.extend_from_slice(&row);
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    pub(crate) fn set(&mut self, x: i32, y: i32, color: (u8, u8, u8)) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let index = (y as usize * self.width + x as usize) * 3;
        self.pixels[index] = color.0;
        self.pixels[index + 1] = color.1;
        self.pixels[index + 2] = color.2;
    }

    pub(crate) fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, color: (u8, u8, u8)) {
        let r = r.max(0.5);
        let x0 = (cx - r).floor() as i32;
        let x1 = (cx + r).ceil() as i32;
        let y0 = (cy - r).floor() as i32;
        let y1 = (cy + r).ceil() as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                if dx * dx + dy * dy <= r * r {
                    self.set(x, y, color);
                }
            }
        }
    }

    pub(crate) fn fill_rect(&mut self, rect: Rect, color: (u8, u8, u8)) {
        let x0 = (rect.x.round() as i32).clamp(0, self.width as i32);
        let y0 = (rect.y.round() as i32).clamp(0, self.height as i32);
        let x1 = ((rect.x + rect.w).round() as i32).clamp(0, self.width as i32);
        let y1 = ((rect.y + rect.h).round() as i32).clamp(0, self.height as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let pixel = [color.0, color.1, color.2];
        let (x0, x1) = (x0 as usize, x1 as usize);
        for y in y0 as usize..y1 as usize {
            let start = (y * self.width + x0) * 3;
            let end = (y * self.width + x1) * 3;
            for out in self.pixels[start..end].chunks_exact_mut(3) {
                out.copy_from_slice(&pixel);
            }
        }
    }

    pub(crate) fn stroke_rect(&mut self, rect: Rect, color: (u8, u8, u8)) {
        let x0 = rect.x.round() as i32;
        let y0 = rect.y.round() as i32;
        let x1 = (rect.x + rect.w).round() as i32;
        let y1 = (rect.y + rect.h).round() as i32;
        self.line(x0 as f32, y0 as f32, x1 as f32, y0 as f32, color);
        self.line(x0 as f32, y1 as f32, x1 as f32, y1 as f32, color);
        self.line(x0 as f32, y0 as f32, x0 as f32, y1 as f32, color);
        self.line(x1 as f32, y0 as f32, x1 as f32, y1 as f32, color);
    }

    pub(crate) fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: (u8, u8, u8)) {
        let mut x0 = x0.round() as i32;
        let mut y0 = y0.round() as i32;
        let x1 = x1.round() as i32;
        let y1 = y1.round() as i32;
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    pub(crate) fn fill_polygon(&mut self, points: &[(f32, f32)], color: (u8, u8, u8)) {
        if points.len() < 3 {
            return;
        }
        let min_y = points
            .iter()
            .map(|(_, y)| *y)
            .fold(f32::INFINITY, f32::min)
            .floor() as i32;
        let max_y = points
            .iter()
            .map(|(_, y)| *y)
            .fold(f32::NEG_INFINITY, f32::max)
            .ceil() as i32;
        let min_x = points
            .iter()
            .map(|(x, _)| *x)
            .fold(f32::INFINITY, f32::min)
            .floor() as i32;
        let max_x = points
            .iter()
            .map(|(x, _)| *x)
            .fold(f32::NEG_INFINITY, f32::max)
            .ceil() as i32;
        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let mut inside = false;
                let mut j = points.len() - 1;
                for i in 0..points.len() {
                    let (xi, yi) = points[i];
                    let (xj, yj) = points[j];
                    if ((yi > py) != (yj > py))
                        && (px < (xj - xi) * (py - yi) / (yj - yi) + xi)
                    {
                        inside = !inside;
                    }
                    j = i;
                }
                if inside {
                    self.set(x, y, color);
                }
            }
        }
    }
}

const fn crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut index = 0usize;
    while index < 256 {
        let mut crc = index as u32;
        let mut bit = 0;
        while bit < 8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            bit += 1;
        }
        table[index] = crc;
        index += 1;
    }
    table
}

const CRC32_TABLE: [u32; 256] = crc32_table();

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in data {
        let index = ((crc ^ *byte as u32) & 0xFF) as usize;
        crc = (crc >> 8) ^ CRC32_TABLE[index];
    }
    !crc
}

fn adler32_update(a: u32, b: u32, data: &[u8]) -> (u32, u32) {
    let mut s1 = a as u64;
    let mut s2 = b as u64;
    for chunk in data.chunks(5552) {
        for byte in chunk {
            s1 += *byte as u64;
            s2 += s1;
        }
        s1 %= 65_521;
        s2 %= 65_521;
    }
    (s1 as u32, s2 as u32)
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

pub(crate) fn encode_png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let stride = width as usize * 3;
    let raw_len = (stride + 1) * height as usize;
    let block_count = raw_len.div_ceil(65_535).max(1);
    let mut zlib = Vec::with_capacity(2 + raw_len + block_count * 5 + 4);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let mut offset = 0usize;
    let (mut a, mut b) = (1u32, 0u32);
    while offset < raw_len {
        let len = (raw_len - offset).min(65_535);
        let last = offset + len == raw_len;
        zlib.push(if last { 1 } else { 0 });
        let len16 = len as u16;
        zlib.extend_from_slice(&len16.to_le_bytes());
        zlib.extend_from_slice(&(!len16).to_le_bytes());
        let mut copied = 0usize;
        while copied < len {
            let pos = offset + copied;
            let row = pos / (stride + 1);
            let in_row = pos % (stride + 1);
            if in_row == 0 {
                zlib.push(0);
                a = (a + 0) % 65_521;
                b = (b + a) % 65_521;
                copied += 1;
            } else {
                let src = row * stride + (in_row - 1);
                let take = (stride + 1 - in_row).min(len - copied);
                let chunk = &rgb[src..src + take];
                zlib.extend_from_slice(chunk);
                (a, b) = adler32_update(a, b, chunk);
                copied += take;
            }
        }
        offset += len;
    }
    let adler = (b << 16) | a;
    zlib.extend_from_slice(&adler.to_be_bytes());

    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    png_chunk(&mut out, b"IHDR", &ihdr);
    png_chunk(&mut out, b"IDAT", &zlib);
    png_chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
        let stride = width as usize * 3;
        let mut raw = Vec::with_capacity((stride + 1) * height as usize);
        for y in 0..height as usize {
            raw.push(0);
            let start = y * stride;
            raw.extend_from_slice(&rgb[start..start + stride]);
        }
        let mut zlib = vec![0x78, 0x01];
        let mut offset = 0usize;
        while offset < raw.len() {
            let len = (raw.len() - offset).min(65_535);
            let last = offset + len == raw.len();
            zlib.push(if last { 1 } else { 0 });
            let len16 = len as u16;
            zlib.extend_from_slice(&len16.to_le_bytes());
            zlib.extend_from_slice(&(!len16).to_le_bytes());
            zlib.extend_from_slice(&raw[offset..offset + len]);
            offset += len;
        }
        let (mut a, mut b) = (1u32, 0u32);
        for byte in &raw {
            a = (a + *byte as u32) % 65_521;
            b = (b + a) % 65_521;
        }
        zlib.extend_from_slice(&(((b << 16) | a).to_be_bytes()));
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        png_chunk(&mut out, b"IHDR", &ihdr);
        png_chunk(&mut out, b"IDAT", &zlib);
        png_chunk(&mut out, b"IEND", &[]);
        out
    }

    fn crc32_bitwise(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for byte in data {
            crc ^= *byte as u32;
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    #[test]
    fn crc32_table_matches_bitwise_and_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let rgb: Vec<u8> = (0..4096).map(|index| (index * 73 % 251) as u8).collect();
        assert_eq!(crc32(&rgb), crc32_bitwise(&rgb));
    }

    #[test]
    fn streaming_png_encoder_matches_reference_bytes() {
        for (width, height) in [(3u32, 2u32), (17, 5), (320, 80)] {
            let rgb: Vec<u8> = (0..width as usize * height as usize * 3)
                .map(|index| (index * 37 % 251) as u8)
                .collect();
            assert_eq!(
                encode_png(width, height, &rgb),
                reference_png(width, height, &rgb),
                "{width}x{height}"
            );
        }
    }

    #[test]
    fn fill_rect_clips_and_matches_set_pixels() {
        let mut fast = Canvas::new(8, 5, (1, 2, 3));
        let mut slow = Canvas::new(8, 5, (1, 2, 3));
        let rect = Rect::new(-2.0, 1.0, 6.0, 9.0);
        fast.fill_rect(rect, (9, 8, 7));
        let x0 = rect.x.round() as i32;
        let y0 = rect.y.round() as i32;
        let x1 = (rect.x + rect.w).round() as i32;
        let y1 = (rect.y + rect.h).round() as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                slow.set(x, y, (9, 8, 7));
            }
        }
        assert_eq!(fast.pixels, slow.pixels);
    }

    #[test]
    #[ignore]
    fn photo_canvas_and_png_benchmark() {
        let iterations = 20u32;
        let start = std::time::Instant::now();
        for _ in 0..iterations {
            let mut canvas = Canvas::new(1280, 720, (10, 12, 14));
            for index in 0..30 {
                canvas.fill_rect(
                    Rect::new(40.0 + index as f32 * 18.0, 80.0, 220.0, 120.0),
                    (90, 96, 104),
                );
            }
            let bytes = encode_png(1280, 720, &canvas.pixels);
            std::hint::black_box(bytes);
        }
        let elapsed = start.elapsed();
        eprintln!(
            "photo canvas+png: {} runs, average {:?}",
            iterations,
            elapsed / iterations
        );
    }
}
