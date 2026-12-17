// SPDX-License-Identifier: GPL-3.0-or-later
//! Offscreen screenshot test for the in-game editor window. The test renders
//! the same layout, preview projection and fitted model boxes as the Windows
//! GDI painter into a small indexed PNG under `docs/preview/`. It needs no
//! display or graphics driver, so it runs on the Linux and Windows CI jobs.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use bolt_on_mod::config::parse_config;
use bolt_on_mod::editor::{
    EditorGun, EditorLayout, EditorSession, PreviewProjection, PreviewSource, Rect, ScreenRect,
    WindowRect, COMPARE_KEY_HINTS, KEY_HINTS, WINDOW_PREFERRED_HEIGHT, WINDOW_PREFERRED_WIDTH,
};
use bolt_on_mod::glb::GunModel;
use bolt_on_mod::model_key::{self, load_attachment_model_table, model_key64};
use bolt_on_mod::shape::GunBounds;

type Rgb = (u8, u8, u8);

const BG: Rgb = (21, 23, 26);
const DESKTOP: Rgb = (10, 12, 14);
const PANEL: Rgb = (29, 32, 36);
const PANEL_DARK: Rgb = (24, 27, 31);
const CARD: Rgb = (35, 39, 44);
const CARD_HOVER: Rgb = (43, 48, 54);
const CARD_SELECTED: Rgb = (52, 60, 54);
const BORDER: Rgb = (52, 57, 63);
const BORDER_SELECTED: Rgb = (126, 136, 118);
const TEXT: Rgb = (205, 210, 214);
const MUTED: Rgb = (132, 140, 148);
const ACCENT: Rgb = (164, 174, 148);
const GUN_BODY: Rgb = (78, 83, 88);
const GUN_LIGHT: Rgb = (96, 102, 108);
const GUN_DARK: Rgb = (55, 59, 63);
const GUN_EDGE: Rgb = (116, 123, 130);
const PART: Rgb = (139, 146, 153);
const PART_DARK: Rgb = (100, 106, 113);
const SELECTED_PART: Rgb = (196, 185, 154);
const WARN: Rgb = (188, 146, 128);

struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
    palette: Vec<Rgb>,
}

impl Canvas {
    fn new(width: usize, height: usize, fill: Rgb) -> Self {
        let mut canvas = Self {
            width,
            height,
            pixels: vec![0; width * height],
            palette: Vec::new(),
        };
        let index = canvas.color(fill);
        canvas.pixels.fill(index);
        canvas
    }

    fn color(&mut self, rgb: Rgb) -> u8 {
        if let Some(index) = self.palette.iter().position(|color| *color == rgb) {
            return index as u8;
        }
        assert!(self.palette.len() < 256, "palette overflow");
        self.palette.push(rgb);
        (self.palette.len() - 1) as u8
    }

    fn px(&mut self, x: i32, y: i32, rgb: Rgb) {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return;
        }
        let index = self.color(rgb);
        self.pixels[y as usize * self.width + x as usize] = index;
    }

    fn fill(&mut self, rect: Rect, rgb: Rgb) {
        let x0 = rect.x.round() as i32;
        let y0 = rect.y.round() as i32;
        let x1 = (rect.x + rect.w).round() as i32;
        let y1 = (rect.y + rect.h).round() as i32;
        let index = self.color(rgb);
        for y in y0.max(0)..y1.min(self.height as i32) {
            for x in x0.max(0)..x1.min(self.width as i32) {
                self.pixels[y as usize * self.width + x as usize] = index;
            }
        }
    }

    fn frame(&mut self, rect: Rect, rgb: Rgb) {
        let x0 = rect.x.round() as i32;
        let y0 = rect.y.round() as i32;
        let x1 = (rect.x + rect.w).round() as i32;
        let y1 = (rect.y + rect.h).round() as i32;
        for x in x0..=x1 {
            self.px(x, y0, rgb);
            self.px(x, y1, rgb);
        }
        for y in y0..=y1 {
            self.px(x0, y, rgb);
            self.px(x1, y, rgb);
        }
    }

    fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, rgb: Rgb) {
        let dx = (x2 - x1).abs();
        let dy = -(y2 - y1).abs();
        let sx = if x1 < x2 { 1 } else { -1 };
        let sy = if y1 < y2 { 1 } else { -1 };
        let mut err = dx + dy;
        let (mut x, mut y) = (x1, y1);
        loop {
            self.px(x, y, rgb);
            if x == x2 && y == y2 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    fn text(&mut self, text: &str, x: f32, y: f32, scale: i32, rgb: Rgb) {
        let mut cursor = x.round() as i32;
        let top = y.round() as i32;
        for ch in text.chars() {
            let glyph = glyph(ch.to_ascii_uppercase());
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..5 {
                    if bits & (1 << (4 - col)) != 0 {
                        for sy in 0..scale {
                            for sx in 0..scale {
                                self.px(
                                    cursor + col * scale + sx,
                                    top + row as i32 * scale + sy,
                                    rgb,
                                );
                            }
                        }
                    }
                }
            }
            cursor += 6 * scale;
        }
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
        '.' | '·' => [0, 0, 0, 0, 0, 0x06, 0x06],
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
        '>' => [0x10, 0x08, 0x04, 0x02, 0x04, 0x08, 0x10],
        '<' => [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02],
        _ => [0; 7],
    }
}

fn offset(rect: Rect, ox: f32, oy: f32) -> Rect {
    Rect::new(rect.x + ox, rect.y + oy, rect.w, rect.h)
}

fn draw_reticle(
    canvas: &mut Canvas,
    reticle: bolt_on_mod::reticle::Reticle,
    cx: f32,
    cy: f32,
    radius: f32,
    background: Rgb,
) {
    let (main, halo) = bolt_on_mod::reticle::colors(background);
    for mark in bolt_on_mod::reticle::marks(reticle, cx, cy, radius) {
        match mark {
            bolt_on_mod::reticle::ReticleMark::Line { x1, y1, x2, y2 } => {
                for (dx, dy) in [
                    (0.0, 0.0),
                    (1.0, 0.0),
                    (-1.0, 0.0),
                    (0.0, 1.0),
                    (0.0, -1.0),
                ] {
                    canvas.line(
                        (x1 + dx).round() as i32,
                        (y1 + dy).round() as i32,
                        (x2 + dx).round() as i32,
                        (y2 + dy).round() as i32,
                        halo,
                    );
                }
                canvas.line(
                    x1.round() as i32,
                    y1.round() as i32,
                    x2.round() as i32,
                    y2.round() as i32,
                    main,
                );
            }
            bolt_on_mod::reticle::ReticleMark::Dot { x, y, r } => {
                let r = r.max(1.0);
                let x0 = (x - r - 1.0).floor() as i32;
                let x1 = (x + r + 1.0).ceil() as i32;
                let y0 = (y - r - 1.0).floor() as i32;
                let y1 = (y + r + 1.0).ceil() as i32;
                for yy in y0..=y1 {
                    for xx in x0..=x1 {
                        let dx = xx as f32 + 0.5 - x;
                        let dy = yy as f32 + 0.5 - y;
                        if dx * dx + dy * dy <= (r + 1.0) * (r + 1.0) {
                            canvas.px(xx, yy, halo);
                        }
                    }
                }
                for yy in y0..=y1 {
                    for xx in x0..=x1 {
                        let dx = xx as f32 + 0.5 - x;
                        let dy = yy as f32 + 0.5 - y;
                        if dx * dx + dy * dy <= r * r {
                            canvas.px(xx, yy, main);
                        }
                    }
                }
            }
        }
    }
}

fn crc32(data: &[u8]) -> u32 {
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

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn write_png(path: &PathBuf, canvas: &Canvas) {
    let mut raw = Vec::with_capacity((canvas.width + 1) * canvas.height);
    for y in 0..canvas.height {
        raw.push(0);
        let start = y * canvas.width;
        raw.extend_from_slice(&canvas.pixels[start..start + canvas.width]);
    }
    let mut zlib = vec![0x78, 0x01];
    let mut offset = 0usize;
    while offset < raw.len() {
        let len = (raw.len() - offset).min(60_000);
        let last = offset + len == raw.len();
        zlib.push(if last { 1 } else { 0 });
        let len16 = len as u16;
        zlib.extend_from_slice(&len16.to_le_bytes());
        zlib.extend_from_slice(&(!len16).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(canvas.width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(canvas.height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 3, 0, 0, 0]);
    png_chunk(&mut out, b"IHDR", &ihdr);
    let mut plte = Vec::with_capacity(canvas.palette.len() * 3);
    for (r, g, b) in &canvas.palette {
        plte.extend_from_slice(&[*r, *g, *b]);
    }
    png_chunk(&mut out, b"PLTE", &plte);
    png_chunk(&mut out, b"IDAT", &zlib);
    png_chunk(&mut out, b"IEND", &[]);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, out).unwrap();
}

fn session_for_screenshot() -> EditorSession {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let config = parse_config(
        "family = \"rifle\"\nrounds = 30\n[items]\nmuzzle = \"muzzle.suppressor\"\noptic = \"optic.reddot\"\n",
    )
    .unwrap();
    let gun = EditorGun::new(
        "rifle",
        "Duke 556",
        Some(0x1234_5678_9ABC_DEF0),
        Some(GunModel {
            bounds: GunBounds {
                min: [-0.15, -0.062, -0.023],
                max: [0.462, 0.045, 0.023],
            },
            nodes: BTreeMap::new(),
        }),
        PreviewSource::GameBounds,
        None,
    );
    let table = load_attachment_model_table(Some(&repo)).0;
    let mut part_bounds = BTreeMap::new();
    part_bounds.insert(
        model_key64("w_at_pi_suppressor_01"),
        GunBounds {
            min: [-0.12, -0.03, -0.03],
            max: [0.13, 0.03, 0.03],
        },
    );
    part_bounds.insert(
        model_key64("w_at_optic_dot_01"),
        GunBounds {
            min: [-0.08, -0.02, -0.02],
            max: [0.08, 0.02, 0.02],
        },
    );
    let mut session = EditorSession::new(
        config,
        None,
        gun,
        model_key::game_model_catalog(),
        table,
        part_bounds,
    );
    session.extras = bolt_on_mod::user_settings::Extras::ALL_ON;
    session.select_slot(0);
    session
}

#[test]
fn editor_window_offscreen_screenshot_saved_under_docs_preview() {
    let screen = ScreenRect::new(0, 0, 1280, 720);
    let window = WindowRect::fit_to(
        screen,
        WINDOW_PREFERRED_WIDTH,
        WINDOW_PREFERRED_HEIGHT,
        None,
    );
    assert_eq!(
        window,
        WindowRect {
            x: 40,
            y: 20,
            width: 1200,
            height: 680
        }
    );
    let session = session_for_screenshot();
    let layout = EditorLayout::compute(window.width as f32, window.height as f32, &session);
    assert!(layout.preview.w > 600.0 && layout.preview.h > 400.0);
    assert!(session.missing_box_note().is_none());

    let mut canvas = Canvas::new(1280, 720, DESKTOP);
    let ox = window.x as f32;
    let oy = window.y as f32;
    canvas.fill(offset(Rect::new(0.0, 0.0, 1200.0, 680.0), ox, oy), BG);
    canvas.frame(offset(Rect::new(0.0, 0.0, 1200.0, 680.0), ox, oy), BORDER);
    canvas.fill(offset(layout.header, ox, oy), PANEL_DARK);
    canvas.line(
        ox as i32,
        (oy + layout.header.bottom()) as i32,
        (ox + 1200.0) as i32,
        (oy + layout.header.bottom()) as i32,
        BORDER,
    );
    canvas.text(
        "BOLT-ON / ATTACHMENTS",
        ox + layout.header.x + 12.0,
        oy + layout.header.y + 12.0,
        1,
        ACCENT,
    );
    canvas.text(
        "DUKE 556 · RIFLE · REAL GUN BOX (SIDE VIEW)",
        ox + layout.header.x + 250.0,
        oy + layout.header.y + 14.0,
        1,
        MUTED,
    );
    canvas.fill(offset(layout.card_button, ox, oy), CARD);
    canvas.frame(offset(layout.card_button, ox, oy), BORDER);
    canvas.text(
        "LOADOUT CARD L",
        ox + layout.card_button.x + 9.0,
        oy + layout.card_button.y + 10.0,
        1,
        TEXT,
    );
    canvas.fill(offset(layout.photo_toggle, ox, oy), CARD);
    canvas.frame(offset(layout.photo_toggle, ox, oy), BORDER);
    canvas.text(
        "PHOTO P",
        ox + layout.photo_toggle.x + 9.0,
        oy + layout.photo_toggle.y + 10.0,
        1,
        TEXT,
    );
    canvas.fill(offset(layout.compare_toggle, ox, oy), CARD);
    canvas.frame(offset(layout.compare_toggle, ox, oy), BORDER);
    canvas.text(
        "COMPARE C",
        ox + layout.compare_toggle.x + 9.0,
        oy + layout.compare_toggle.y + 10.0,
        1,
        TEXT,
    );
    canvas.fill(offset(layout.close, ox, oy), CARD);
    canvas.frame(offset(layout.close, ox, oy), BORDER);
    canvas.text(
        "ESC CLOSE",
        ox + layout.close.x + 9.0,
        oy + layout.close.y + 10.0,
        1,
        TEXT,
    );

    canvas.fill(offset(layout.preview, ox, oy), PANEL_DARK);
    canvas.frame(offset(layout.preview, ox, oy), BORDER);
    canvas.text(
        "HELD GUN · SIDE VIEW",
        ox + layout.preview.x + 14.0,
        oy + layout.preview.y + 12.0,
        1,
        MUTED,
    );
    let view = session.preview_bounds().unwrap();
    let projection = PreviewProjection::new(view, layout.preview);
    let gun = session.gun.bounds.unwrap();
    let gun_rect = offset(projection.rect(gun.min, gun.max), ox, oy);
    canvas.fill(gun_rect, GUN_BODY);
    canvas.frame(gun_rect, GUN_EDGE);
    let body = Rect::new(
        gun_rect.x + gun_rect.w * 0.20,
        gun_rect.y + gun_rect.h * 0.28,
        gun_rect.w * 0.40,
        gun_rect.h * 0.42,
    );
    canvas.fill(body, GUN_BODY);
    let barrel = Rect::new(
        gun_rect.x + gun_rect.w * 0.56,
        gun_rect.y + gun_rect.h * 0.43,
        gun_rect.w * 0.38,
        gun_rect.h * 0.13,
    );
    canvas.fill(barrel, GUN_LIGHT);
    let stock = Rect::new(
        gun_rect.x + gun_rect.w * 0.02,
        gun_rect.y + gun_rect.h * 0.28,
        gun_rect.w * 0.19,
        gun_rect.h * 0.44,
    );
    canvas.fill(stock, GUN_DARK);
    let selected_slot = session.selected_slot();
    for part in session.preview_parts() {
        let selected = part.slot == selected_slot;
        if part.box_missing {
            let (mx, my) = projection.point(part.anchor);
            let color = if selected { SELECTED_PART } else { WARN };
            let marker = offset(Rect::new(mx - 6.0, my - 6.0, 12.0, 12.0), ox, oy);
            canvas.frame(marker, color);
            canvas.line(
                (ox + mx - 4.0) as i32,
                (oy + my) as i32,
                (ox + mx + 4.0) as i32,
                (oy + my) as i32,
                color,
            );
            canvas.line(
                (ox + mx) as i32,
                (oy + my - 4.0) as i32,
                (ox + mx) as i32,
                (oy + my + 4.0) as i32,
                color,
            );
            continue;
        }
        for model in &part.models {
            let rect = offset(projection.rect(model.min, model.max), ox, oy);
            let fill = if selected { SELECTED_PART } else { PART };
            canvas.fill(rect, fill);
            canvas.frame(rect, if selected { BORDER_SELECTED } else { GUN_EDGE });
        }
        if part.models.is_empty() {
            let rect = offset(projection.rect(part.min, part.max), ox, oy);
            canvas.fill(rect, if selected { SELECTED_PART } else { PART_DARK });
        }
    }
    if let Some(reticle) = session.current_reticle() {
        if let Some((cx, cy, radius)) = bolt_on_mod::editor::reticle_placement_for_parts(
            &session.preview_parts(),
            &projection,
        ) {
            draw_reticle(&mut canvas, reticle, ox + cx, oy + cy, radius, PANEL_DARK);
        }
    }
    canvas.text(
        &format!(
            "{} · GAME MODEL BOX",
            session.selected_detail().to_uppercase()
        ),
        ox + layout.preview.x + 14.0,
        oy + layout.preview.bottom() - 22.0,
        1,
        MUTED,
    );

    for (index, rect) in &layout.slot_cards {
        let slot = bolt_on_mod::catalogue::SLOTS[*index];
        let selected = session.selected_slot == *index;
        let rect = offset(*rect, ox, oy);
        canvas.fill(rect, if selected { CARD_SELECTED } else { CARD });
        canvas.frame(rect, if selected { BORDER_SELECTED } else { BORDER });
        canvas.text(
            bolt_on_mod::editor::pretty_slot(slot),
            rect.x + 8.0,
            rect.y + 8.0,
            1,
            if selected { ACCENT } else { MUTED },
        );
        let current = session
            .selected_item_id(slot)
            .map(bolt_on_mod::editor::pretty_item_name)
            .unwrap_or("Stock");
        canvas.text(&current, rect.x + 8.0, rect.y + 24.0, 1, TEXT);
        if slot == "optic" {
            if let Some(reticle) = session.current_reticle() {
                let (cx, cy, radius) = bolt_on_mod::editor::slot_card_reticle_placement(rect);
                draw_reticle(&mut canvas, reticle, cx, cy, radius, CARD);
            }
        }
    }

    let items_panel = offset(layout.items_panel, ox, oy);
    canvas.fill(items_panel, PANEL_DARK);
    canvas.frame(items_panel, BORDER);
    canvas.text(
        &format!(
            "{} · PICK A PART",
            bolt_on_mod::editor::pretty_slot(session.selected_slot()).to_uppercase()
        ),
        items_panel.x + 8.0,
        items_panel.y + 9.0,
        1,
        ACCENT,
    );
    let fitted = session
        .selected_item_id(session.selected_slot())
        .map(bolt_on_mod::editor::pretty_item_name)
        .unwrap_or("Stock");
    canvas.text(
        &format!("FITTED: {fitted}"),
        items_panel.x + 8.0,
        items_panel.y + 25.0,
        1,
        TEXT,
    );
    if let (Some(button), Some(reticle)) =
        (&layout.reticle_button, session.current_reticle())
    {
        let button = offset(*button, ox, oy);
        canvas.fill(button, CARD);
        canvas.frame(button, BORDER);
        canvas.text(
            &format!("RETICLE: {}", reticle.label().to_uppercase()),
            button.x + 5.0,
            button.y + 6.0,
            1,
            TEXT,
        );
    }
    for (id, rect) in &layout.item_cards {
        let Some(item) = bolt_on_mod::config::item_by_id(id) else {
            continue;
        };
        let selected = session.item_selected(id);
        let focused = session.item_focused(id);
        let blocked = session.item_blocked(id);
        let rect = offset(*rect, ox, oy);
        let bg = if selected {
            CARD_SELECTED
        } else if focused {
            CARD_HOVER
        } else {
            CARD
        };
        canvas.fill(rect, bg);
        canvas.frame(
            rect,
            if focused {
                ACCENT
            } else if selected {
                BORDER_SELECTED
            } else {
                BORDER
            },
        );
        let color = if blocked.is_some() {
            MUTED
        } else if selected || focused {
            TEXT
        } else {
            MUTED
        };
        canvas.text(
            bolt_on_mod::editor::pretty_item_name(item.id),
            rect.x + 7.0,
            rect.y + 7.0,
            1,
            color,
        );
        let price = if item.price > 0 {
            item.price.to_string()
        } else {
            "STOCK".to_string()
        };
        canvas.text(
            &price,
            rect.x + rect.w - 7.0 - price.len() as f32 * 6.0,
            rect.y + 7.0,
            1,
            ACCENT,
        );
        canvas.text(
            &bolt_on_mod::editor::item_effect_summary(item),
            rect.x + 7.0,
            rect.y + 23.0,
            1,
            if blocked.is_some() { WARN } else { MUTED },
        );
    }

    let stats = offset(layout.stats, ox, oy);
    canvas.fill(stats, PANEL_DARK);
    canvas.frame(stats, BORDER);
    let price_rect = offset(layout.price, ox, oy);
    canvas.fill(price_rect, PANEL);
    canvas.frame(price_rect, BORDER);
    let rows = session.stat_rows(Some("muzzle.compensator"));
    for (index, row) in rows.iter().enumerate() {
        let x = ox + layout.stats.x + 10.0;
        let y = oy + layout.stats.y + 6.0 + index as f32 * 18.0;
        canvas.text(row.label, x, y, 1, MUTED);
        if row.has_bar() {
            let bar_x = x + 86.0;
            let bar_w = (ox + layout.price.x - 94.0 - bar_x - 8.0).max(60.0);
            canvas.fill(Rect::new(bar_x, y + 5.0, bar_w, 6.0), (35, 39, 44));
            let current_w = bar_w * (row.current / row.max).clamp(0.0, 1.0);
            let preview_w = bar_w * (row.preview / row.max).clamp(0.0, 1.0);
            canvas.fill(Rect::new(bar_x, y + 5.0, current_w, 6.0), ACCENT);
            if row.preview > row.current + 0.05 {
                canvas.fill(
                    Rect::new(bar_x + current_w, y + 5.0, (preview_w - current_w).max(0.0), 6.0),
                    BORDER_SELECTED,
                );
            } else if row.preview < row.current - 0.05 {
                canvas.fill(
                    Rect::new(bar_x + preview_w, y + 5.0, (current_w - preview_w).max(0.0), 6.0),
                    WARN,
                );
            }
        }
        let value = row.value_text();
        canvas.text(
            &value,
            ox + layout.price.x - 94.0,
            y,
            1,
            TEXT,
        );
        let delta = row.delta_text();
        if !delta.is_empty() {
            canvas.text(
                &delta,
                ox + layout.price.x - 42.0,
                y,
                1,
                if row.delta() > 0.0 { ACCENT } else { WARN },
            );
        }
    }
    let plan = session.plan();
    canvas.text("PRICE", price_rect.x + 8.0, price_rect.y + 6.0, 1, MUTED);
    canvas.text(
        &plan.price.to_string(),
        price_rect.x + 8.0,
        price_rect.y + 22.0,
        2,
        ACCENT,
    );
    if let Some(rounds) = plan.rounds {
        canvas.text(
            &format!("{rounds} ROUNDS"),
            price_rect.x + 8.0,
            price_rect.y + 42.0,
            1,
            MUTED,
        );
    }
    canvas.fill(offset(layout.hints, ox, oy), PANEL_DARK);
    canvas.text(
        KEY_HINTS,
        ox + layout.hints.x + 8.0,
        oy + layout.hints.y + 7.0,
        1,
        MUTED,
    );

    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("docs")
        .join("preview")
        .join("editor-window-1280x720.png");
    write_png(&path, &canvas);
    let bytes = fs::read(&path).unwrap();
    assert_eq!(
        &bytes[..8],
        &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]
    );
    assert_eq!(&bytes[16..24], &[0, 0, 5, 0, 0, 0, 2, 208], "1280x720 PNG");
    assert!(canvas.palette.len() > 6);
    assert!(
        canvas.palette.contains(&(232, 234, 237)),
        "reticle drawn in preview and slot card"
    );
    assert!(bytes.len() > 10_000);
}

#[test]
fn editor_compare_offscreen_screenshot_saved_under_docs_preview() {
    let screen = ScreenRect::new(0, 0, 1280, 720);
    let window = WindowRect::fit_to(
        screen,
        WINDOW_PREFERRED_WIDTH,
        WINDOW_PREFERRED_HEIGHT,
        None,
    );
    let mut session = session_for_screenshot();
    session.open_compare();
    let layout = EditorLayout::compute(window.width as f32, window.height as f32, &session);
    let compare = layout.compare.as_ref().unwrap();
    let ox = window.x as f32;
    let oy = window.y as f32;
    let mut canvas = Canvas::new(1280, 720, DESKTOP);
    canvas.fill(offset(Rect::new(0.0, 0.0, 1200.0, 680.0), ox, oy), BG);
    canvas.frame(offset(Rect::new(0.0, 0.0, 1200.0, 680.0), ox, oy), BORDER);
    canvas.fill(offset(layout.header, ox, oy), PANEL_DARK);
    canvas.line(
        ox as i32,
        (oy + layout.header.bottom()) as i32,
        (ox + 1200.0) as i32,
        (oy + layout.header.bottom()) as i32,
        BORDER,
    );
    canvas.text(
        "BOLT-ON / ATTACHMENTS",
        ox + layout.header.x + 12.0,
        oy + layout.header.y + 12.0,
        1,
        ACCENT,
    );
    canvas.text(
        "DUKE 556 · RIFLE · REAL GUN BOX (SIDE VIEW)",
        ox + layout.header.x + 250.0,
        oy + layout.header.y + 14.0,
        1,
        MUTED,
    );
    canvas.fill(offset(layout.card_button, ox, oy), CARD);
    canvas.frame(offset(layout.card_button, ox, oy), BORDER);
    canvas.text(
        "LOADOUT CARD L",
        ox + layout.card_button.x + 9.0,
        oy + layout.card_button.y + 10.0,
        1,
        TEXT,
    );
    canvas.fill(offset(layout.photo_toggle, ox, oy), CARD);
    canvas.frame(offset(layout.photo_toggle, ox, oy), BORDER);
    canvas.text(
        "PHOTO P",
        ox + layout.photo_toggle.x + 9.0,
        oy + layout.photo_toggle.y + 10.0,
        1,
        TEXT,
    );
    canvas.fill(offset(layout.compare_toggle, ox, oy), CARD);
    canvas.frame(offset(layout.compare_toggle, ox, oy), BORDER);
    canvas.text(
        "BACK C",
        ox + layout.compare_toggle.x + 9.0,
        oy + layout.compare_toggle.y + 10.0,
        1,
        TEXT,
    );
    canvas.fill(offset(layout.close, ox, oy), CARD);
    canvas.frame(offset(layout.close, ox, oy), BORDER);
    canvas.text(
        "CLOSE",
        ox + layout.close.x + 9.0,
        oy + layout.close.y + 10.0,
        1,
        TEXT,
    );

    let rows = session.compare_stat_rows(session.compare_left, session.compare_right);
    let view = session
        .compare_preview_bounds(session.compare_left, session.compare_right)
        .unwrap();
    let gun = session.gun.bounds.unwrap();
    for (panel, source, is_left) in [
        (&compare.left, session.compare_left, true),
        (&compare.right, session.compare_right, false),
    ] {
        let rect = offset(panel.rect, ox, oy);
        canvas.fill(rect, PANEL_DARK);
        canvas.frame(rect, BORDER);
        for (button_source, button_rect) in &panel.source_buttons {
            let button = offset(*button_rect, ox, oy);
            let selected = *button_source == source;
            canvas.fill(button, if selected { CARD_SELECTED } else { CARD });
            canvas.frame(button, if selected { BORDER_SELECTED } else { BORDER });
            canvas.text(
                button_source.label(),
                button.x + 6.0,
                button.y + 8.0,
                1,
                if selected { TEXT } else { MUTED },
            );
        }
        let preview = offset(panel.preview, ox, oy);
        canvas.fill(preview, BG);
        canvas.frame(preview, BORDER);
        let projection = PreviewProjection::new(view, panel.preview);
        let gun_rect = offset(projection.rect(gun.min, gun.max), ox, oy);
        canvas.fill(gun_rect, GUN_BODY);
        canvas.frame(gun_rect, GUN_EDGE);
        let barrel = Rect::new(
            gun_rect.x + gun_rect.w * 0.56,
            gun_rect.y + gun_rect.h * 0.43,
            gun_rect.w * 0.38,
            gun_rect.h * 0.13,
        );
        canvas.fill(barrel, GUN_LIGHT);
        let stock = Rect::new(
            gun_rect.x + gun_rect.w * 0.02,
            gun_rect.y + gun_rect.h * 0.28,
            gun_rect.w * 0.19,
            gun_rect.h * 0.44,
        );
        canvas.fill(stock, GUN_DARK);
        for part in session.compare_preview_parts(source) {
            for model in &part.models {
                let part_rect = offset(projection.rect(model.min, model.max), ox, oy);
                canvas.fill(part_rect, PART);
                canvas.frame(part_rect, GUN_EDGE);
            }
        }
        if let Some(reticle) = session.reticle_for_source(source) {
            if let Some((cx, cy, radius)) = bolt_on_mod::editor::reticle_placement_for_parts(
                &session.compare_preview_parts(source),
                &projection,
            ) {
                draw_reticle(&mut canvas, reticle, ox + cx, oy + cy, radius, BG);
            }
        }
        let stats = offset(panel.stats, ox, oy);
        canvas.fill(stats, PANEL);
        canvas.frame(stats, BORDER);
        let row_h = ((panel.stats.h - 8.0) / 5.0).max(10.0);
        let label_w = (panel.stats.w * 0.20).clamp(52.0, 84.0);
        let value_w = 44.0;
        let bar_x = panel.stats.x + 8.0 + label_w + 4.0;
        let value_x = panel.stats.right() - 8.0 - value_w;
        let bar_w = (value_x - bar_x - 6.0).max(24.0);
        for (index, row) in rows.iter().enumerate() {
            let y = panel.stats.y + 4.0 + index as f32 * row_h;
            canvas.text(
                row.label,
                ox + panel.stats.x + 8.0,
                oy + y + 3.0,
                1,
                MUTED,
            );
            let value = if is_left { row.left } else { row.right };
            if row.has_bar() {
                let bar_y = y + row_h / 2.0 - 3.0;
                canvas.fill(
                    Rect::new(ox + bar_x, oy + bar_y, bar_w, 6.0),
                    CARD,
                );
                canvas.fill(
                    Rect::new(
                        ox + bar_x,
                        oy + bar_y,
                        bar_w * (value / row.max).clamp(0.0, 1.0),
                        6.0,
                    ),
                    ACCENT,
                );
            }
            canvas.text(
                &if is_left {
                    row.left_text()
                } else {
                    row.right_text()
                },
                ox + value_x,
                oy + y + 3.0,
                1,
                TEXT,
            );
        }
        let parts = offset(panel.parts, ox, oy);
        canvas.fill(parts, PANEL);
        canvas.frame(parts, BORDER);
        canvas.text("FITTED PARTS", parts.x + 8.0, parts.y + 6.0, 1, MUTED);
        let names = session.compare_slot_names(source);
        let list_y = panel.parts.y + 16.0;
        let list_h = (panel.parts.bottom() - 4.0 - list_y).max(20.0);
        let slot_h = (list_h / names.len().max(1) as f32).clamp(10.0, 18.0);
        let slot_label_w = (panel.parts.w * 0.30).clamp(52.0, 92.0);
        for (index, (slot, name)) in names.iter().enumerate() {
            let y = list_y + index as f32 * slot_h;
            canvas.text(
                &bolt_on_mod::editor::pretty_slot(slot).to_uppercase(),
                ox + panel.parts.x + 8.0,
                oy + y + 3.0,
                1,
                MUTED,
            );
            canvas.text(
                name,
                ox + panel.parts.x + 8.0 + slot_label_w + 4.0,
                oy + y + 3.0,
                1,
                if name == "Stock" { MUTED } else { TEXT },
            );
        }
    }
    let stats = compare.left.stats;
    let row_h = ((stats.h - 8.0) / 5.0).max(10.0);
    canvas.text(
        "CHANGE",
        ox + compare.delta.x,
        oy + compare.left.source_buttons[0].1.y + 8.0,
        1,
        MUTED,
    );
    for (index, row) in rows.iter().enumerate() {
        let y = stats.y + 4.0 + index as f32 * row_h;
        let delta = row.delta_text();
        let (text, color) = if delta.is_empty() {
            ("0.0".to_string(), MUTED)
        } else if row.delta() > 0.0 {
            (delta, ACCENT)
        } else {
            (delta, WARN)
        };
        canvas.text(&text, ox + compare.delta.x, oy + y + 3.0, 1, color);
    }
    canvas.fill(offset(layout.hints, ox, oy), PANEL_DARK);
    canvas.text(
        COMPARE_KEY_HINTS,
        ox + layout.hints.x + 8.0,
        oy + layout.hints.y + 7.0,
        1,
        MUTED,
    );

    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("docs")
        .join("preview")
        .join("editor-compare-1280x720.png");
    write_png(&path, &canvas);
    let bytes = fs::read(&path).unwrap();
    assert_eq!(
        &bytes[..8],
        &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]
    );
    assert_eq!(&bytes[16..24], &[0, 0, 5, 0, 0, 0, 2, 208], "1280x720 PNG");
    assert!(canvas.palette.len() > 6);
    assert!(
        canvas.palette.contains(&(232, 234, 237)),
        "reticle drawn in compare"
    );
    assert!(bytes.len() > 10_000);
}

#[test]
fn loadout_card_preview_saved_under_docs_preview() {
    let session = session_for_screenshot();
    let bytes = bolt_on_mod::card::render_loadout_card_png(&session).unwrap();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("docs")
        .join("preview")
        .join("loadout-card-1280x720.png");
    fs::write(&path, &bytes).unwrap();
    assert_eq!(&bytes[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    assert_eq!(&bytes[16..24], &[0, 0, 5, 0, 0, 0, 2, 208], "1280x720 PNG");
    assert!(bytes.len() > 10_000 && bytes.len() < 5_000_000);
}
