// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-optic reticle choice: parsing, defaults and shared drawing geometry.
//!
//! The game has no verified reticle, HUD or render hook, so the chosen reticle
//! is drawn only in Bolt-On's own editor views (preview, compare, photo mode,
//! loadout card and the optic slot card) and recorded in the log and F10
//! readout. It is not drawn over the live aimed view; see docs/ROADMAP.md.

use std::collections::BTreeMap;
use std::ops::Deref;

use crate::config::{is_stock_item, item_by_id};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reticle {
    Crosshair,
    Dot,
    Holo,
    Chevron,
    Ring,
}

impl Reticle {
    pub const ALL: [Reticle; 5] = [
        Reticle::Crosshair,
        Reticle::Dot,
        Reticle::Holo,
        Reticle::Chevron,
        Reticle::Ring,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Reticle::Crosshair => "crosshair",
            Reticle::Dot => "dot",
            Reticle::Holo => "holo",
            Reticle::Chevron => "chevron",
            Reticle::Ring => "ring",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Reticle::Crosshair => "Crosshair",
            Reticle::Dot => "Dot",
            Reticle::Holo => "Holo",
            Reticle::Chevron => "Chevron",
            Reticle::Ring => "Ring",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "crosshair" | "cross" | "cross-hair" | "cross_hair" => Some(Reticle::Crosshair),
            "dot" | "reddot" | "red-dot" | "red_dot" => Some(Reticle::Dot),
            "holo" | "holographic" | "hologram" => Some(Reticle::Holo),
            "chevron" | "chev" => Some(Reticle::Chevron),
            "ring" | "circle" => Some(Reticle::Ring),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        let index = Self::ALL
            .iter()
            .position(|entry| *entry == self)
            .unwrap_or(0);
        Self::ALL[(index + 1) % Self::ALL.len()]
    }

    /// Sane stock-like default for an optic id.
    pub fn default_for_optic(optic_id: &str) -> Self {
        match optic_id.trim().to_ascii_lowercase().as_str() {
            "optic.reddot" | "optic.micro" | "optic.canted" => Reticle::Dot,
            "optic.holo" => Reticle::Holo,
            "optic.prism2x" => Reticle::Chevron,
            _ => Reticle::Crosshair,
        }
    }
}

/// Resolve the reticle for a fitted optic. Returns `None` when no optic is
/// fitted or the optic is stock (iron sights). A missing entry in the
/// `[reticles]` table uses the optic's built-in default.
pub fn resolve(optic_id: Option<&str>, reticles: &BTreeMap<String, Reticle>) -> Option<Reticle> {
    let id = optic_id?.trim().to_ascii_lowercase();
    if id.is_empty() || is_stock_item(&id) {
        return None;
    }
    let item = item_by_id(&id)?;
    if item.slot != "optic" {
        return None;
    }
    Some(
        reticles
            .get(&id)
            .copied()
            .unwrap_or_else(|| Reticle::default_for_optic(&id)),
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReticleMark {
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    },
    Dot {
        x: f32,
        y: f32,
        r: f32,
    },
}

pub const MAX_RETICLE_MARKS: usize = 29;

/// Fixed-size reticle marks so drawing does not allocate on every paint.
#[derive(Clone, Copy)]
pub struct ReticleMarks {
    marks: [ReticleMark; MAX_RETICLE_MARKS],
    len: usize,
}

impl ReticleMarks {
    fn new() -> Self {
        Self {
            marks: [ReticleMark::Dot {
                x: 0.0,
                y: 0.0,
                r: 0.0,
            }; MAX_RETICLE_MARKS],
            len: 0,
        }
    }

    fn push(&mut self, mark: ReticleMark) {
        if self.len < MAX_RETICLE_MARKS {
            self.marks[self.len] = mark;
            self.len += 1;
        }
    }

    pub fn as_slice(&self) -> &[ReticleMark] {
        &self.marks[..self.len]
    }
}

impl Deref for ReticleMarks {
    type Target = [ReticleMark];

    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl std::fmt::Debug for ReticleMarks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.as_slice().fmt(f)
    }
}

impl IntoIterator for ReticleMarks {
    type Item = ReticleMark;
    type IntoIter = std::iter::Take<std::array::IntoIter<ReticleMark, MAX_RETICLE_MARKS>>;

    fn into_iter(self) -> Self::IntoIter {
        self.marks.into_iter().take(self.len)
    }
}

impl<'a> IntoIterator for &'a ReticleMarks {
    type Item = &'a ReticleMark;
    type IntoIter = std::slice::Iter<'a, ReticleMark>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

fn push_line(
    out: &mut ReticleMarks,
    cx: f32,
    cy: f32,
    radius: f32,
    start: (f32, f32),
    end: (f32, f32),
) {
    out.push(ReticleMark::Line {
        x1: cx + start.0 * radius,
        y1: cy + start.1 * radius,
        x2: cx + end.0 * radius,
        y2: cy + end.1 * radius,
    });
}

fn push_ring(
    out: &mut ReticleMarks,
    cx: f32,
    cy: f32,
    radius: f32,
    ring_radius: f32,
    segments: usize,
) {
    let mut previous = (cx + ring_radius * radius, cy);
    for index in 1..=segments {
        let angle = std::f32::consts::TAU * index as f32 / segments as f32;
        let point = (
            cx + angle.cos() * ring_radius * radius,
            cy + angle.sin() * ring_radius * radius,
        );
        out.push(ReticleMark::Line {
            x1: previous.0,
            y1: previous.1,
            x2: point.0,
            y2: point.1,
        });
        previous = point;
    }
}

/// Shared reticle geometry in panel pixels. `radius` is the half-size of the
/// reticle; the marks stay inside the square `cx ± radius`, `cy ± radius`.
pub fn marks(reticle: Reticle, cx: f32, cy: f32, radius: f32) -> ReticleMarks {
    let radius = radius.max(2.0);
    let mut out = ReticleMarks::new();
    match reticle {
        Reticle::Crosshair => {
            push_line(&mut out, cx, cy, radius, (-1.0, 0.0), (-0.28, 0.0));
            push_line(&mut out, cx, cy, radius, (0.28, 0.0), (1.0, 0.0));
            push_line(&mut out, cx, cy, radius, (0.0, -1.0), (0.0, -0.28));
            push_line(&mut out, cx, cy, radius, (0.0, 0.28), (0.0, 1.0));
        }
        Reticle::Dot => {
            out.push(ReticleMark::Dot {
                x: cx,
                y: cy,
                r: (radius * 0.16).max(1.2),
            });
        }
        Reticle::Holo => {
            push_ring(&mut out, cx, cy, radius, 0.78, 24);
            out.push(ReticleMark::Dot {
                x: cx,
                y: cy,
                r: (radius * 0.10).max(1.0),
            });
            push_line(&mut out, cx, cy, radius, (0.0, -1.0), (0.0, -0.78));
            push_line(&mut out, cx, cy, radius, (0.0, 0.78), (0.0, 1.0));
            push_line(&mut out, cx, cy, radius, (-1.0, 0.0), (-0.78, 0.0));
            push_line(&mut out, cx, cy, radius, (0.78, 0.0), (1.0, 0.0));
        }
        Reticle::Chevron => {
            push_line(&mut out, cx, cy, radius, (-0.62, 0.34), (0.0, -0.36));
            push_line(&mut out, cx, cy, radius, (0.0, -0.36), (0.62, 0.34));
        }
        Reticle::Ring => {
            push_ring(&mut out, cx, cy, radius, 0.82, 24);
            out.push(ReticleMark::Dot {
                x: cx,
                y: cy,
                r: (radius * 0.12).max(1.0),
            });
        }
    }
    out
}

/// Main and halo colours for a background. Light backgrounds get a dark
/// reticle, dark backgrounds get a light one; the halo keeps it readable on
/// mixed gun/optic colours.
pub fn colors(background: (u8, u8, u8)) -> ((u8, u8, u8), (u8, u8, u8)) {
    let (r, g, b) = background;
    let luma = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
    if luma >= 128.0 {
        ((28, 30, 33), (236, 238, 240))
    } else {
        ((232, 234, 237), (16, 18, 20))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_names_aliases_and_rejects_bad_values() {
        assert_eq!(Reticle::parse("crosshair"), Some(Reticle::Crosshair));
        assert_eq!(Reticle::parse(" Cross "), Some(Reticle::Crosshair));
        assert_eq!(Reticle::parse("DOT"), Some(Reticle::Dot));
        assert_eq!(Reticle::parse("red-dot"), Some(Reticle::Dot));
        assert_eq!(Reticle::parse("holographic"), Some(Reticle::Holo));
        assert_eq!(Reticle::parse("chev"), Some(Reticle::Chevron));
        assert_eq!(Reticle::parse("circle"), Some(Reticle::Ring));
        assert_eq!(Reticle::parse("laser"), None);
        assert_eq!(Reticle::parse(""), None);
        for reticle in Reticle::ALL {
            assert_eq!(Reticle::parse(reticle.id()), Some(reticle));
            assert_eq!(Reticle::parse(reticle.label()), Some(reticle));
        }
    }

    #[test]
    fn defaults_and_resolution_cover_every_optic_and_no_optic() {
        assert_eq!(Reticle::default_for_optic("optic.reddot"), Reticle::Dot);
        assert_eq!(Reticle::default_for_optic("optic.holo"), Reticle::Holo);
        assert_eq!(
            Reticle::default_for_optic("optic.prism2x"),
            Reticle::Chevron
        );
        assert_eq!(
            Reticle::default_for_optic("optic.scope4x"),
            Reticle::Crosshair
        );
        assert_eq!(
            Reticle::default_for_optic("optic.scope8x"),
            Reticle::Crosshair
        );
        assert_eq!(
            Reticle::default_for_optic("optic.thermal"),
            Reticle::Crosshair
        );
        assert_eq!(
            Reticle::default_for_optic("optic.nightvision"),
            Reticle::Crosshair
        );
        assert_eq!(Reticle::default_for_optic("optic.canted"), Reticle::Dot);
        assert_eq!(Reticle::default_for_optic("optic.micro"), Reticle::Dot);
        let mut table = BTreeMap::new();
        table.insert("optic.reddot".to_string(), Reticle::Ring);
        assert_eq!(resolve(Some("optic.reddot"), &table), Some(Reticle::Ring));
        assert_eq!(resolve(Some("optic.holo"), &table), Some(Reticle::Holo));
        assert_eq!(resolve(Some("optic.irons"), &table), None);
        assert_eq!(resolve(None, &table), None);
        assert_eq!(resolve(Some("muzzle.suppressor"), &table), None);
    }

    #[test]
    fn every_reticle_has_marks_and_readable_colours() {
        let mut shapes = Vec::new();
        for reticle in Reticle::ALL {
            let marks = marks(reticle, 100.0, 100.0, 20.0);
            assert!(!marks.is_empty(), "{}", reticle.id());
            for mark in &marks {
                match *mark {
                    ReticleMark::Line { x1, y1, x2, y2 } => {
                        assert!((79.0..=121.0).contains(&x1));
                        assert!((79.0..=121.0).contains(&y1));
                        assert!((79.0..=121.0).contains(&x2));
                        assert!((79.0..=121.0).contains(&y2));
                    }
                    ReticleMark::Dot { x, y, r } => {
                        assert!((79.0..=121.0).contains(&x));
                        assert!((79.0..=121.0).contains(&y));
                        assert!((1.0..=20.0).contains(&r));
                    }
                }
            }
            shapes.push(format!("{marks:?}"));
        }
        shapes.sort();
        shapes.dedup();
        assert_eq!(
            shapes.len(),
            Reticle::ALL.len(),
            "reticles must look different"
        );
        let (dark_main, _) = colors((10, 12, 14));
        let (light_main, _) = colors((232, 234, 236));
        assert!(dark_main.0 > 200 && dark_main.1 > 200 && dark_main.2 > 200);
        assert!(light_main.0 < 60 && light_main.1 < 60 && light_main.2 < 60);
        assert_eq!(marks(Reticle::Holo, 0.0, 0.0, 20.0).len(), MAX_RETICLE_MARKS);
        assert_eq!(marks(Reticle::Ring, 0.0, 0.0, 20.0).len(), 25);
    }
}
