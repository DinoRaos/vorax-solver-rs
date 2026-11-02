//! Cards by the edges of their icons. A card's colours change with the game's gamma and brightness, its glow and the
//! flashes crossing it; the shape of its icon doesn't. Each icon is compared by the correlation of its edge strength
//! with a template learned from recorded games (data/scan/icons.json), which ignores what those change. Tested on
//! recorded games the templates hadn't seen (Nov 2, 2026): 92% right at every gamma and brightness tried, where the
//! colour match of cards.rs fell to 23% at gamma 0.6. Cards sharing one icon (the Slender-Limb Powders) need their
//! title or text to tell them apart.

use crate::layout::CardPos;
use crate::pixels::{patch, Img, Rect};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Where a card's icon may be, around its usual place (reference px), and the grid it's read into (2 px a cell).
const AREA: Rect = Rect::new(-98.0, -191.0, 196.0, 174.0);
pub const AREA_W: usize = 98;
pub const AREA_H: usize = 87;
/// An icon's template, in cells of that grid.
pub const ICON_W: usize = 50;
pub const ICON_H: usize = 60;
/// A template read as sure: this well, and by this much over the next card's.
const SURE: f64 = 0.8;
const GAP: f64 = 0.08;
/// Under this it's no card with a template (one never recorded, or a flash over the icon).
const KNOWN: f64 = 0.7;

/// The edges of the area around a card's icon, straightened: the log of their strength, as gamma and brightness scale
/// it, so they only shift what the correlation ignores.
pub fn edges(img: &Img, c: &CardPos, k: f64) -> Vec<f32> {
    let p = patch(img, c.cx, c.cy, c.angle, Rect::new(AREA.x * k, AREA.y * k, AREA.w * k, AREA.h * k), 1.0);
    let mut grey = vec![0f32; AREA_W * AREA_H];
    let mut n = vec![0f32; AREA_W * AREA_H];
    for y in 0..p.height {
        for x in 0..p.width {
            let (r, g, b) = p.px(x, y);
            let cell = ((y * AREA_H) / p.height).min(AREA_H - 1) * AREA_W + ((x * AREA_W) / p.width).min(AREA_W - 1);
            grey[cell] += 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
            n[cell] += 1.0;
        }
    }
    for (v, n) in grey.iter_mut().zip(&n) {
        *v /= n.max(1.0);
    }
    let mut out = vec![0f32; AREA_W * AREA_H];
    for y in 1..AREA_H - 1 {
        for x in 1..AREA_W - 1 {
            let at = |dx: usize, dy: usize| grey[(y + dy - 1) * AREA_W + x + dx - 1];
            let gx = at(2, 0) + 2.0 * at(2, 1) + at(2, 2) - at(0, 0) - 2.0 * at(0, 1) - at(0, 2);
            let gy = at(0, 2) + 2.0 * at(1, 2) + at(2, 2) - at(0, 0) - 2.0 * at(1, 0) - at(2, 0);
            out[y * AREA_W + x] = (1.0 + (gx * gx + gy * gy).sqrt()).ln();
        }
    }
    out
}

/// A template's cells zero-mean and of unit length.
pub fn normed(mut v: Vec<f32>) -> Vec<f32> {
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    let mut len = 0.0;
    for a in v.iter_mut() {
        *a -= mean;
        len += *a * *a;
    }
    let len = len.sqrt().max(1e-6);
    for a in v.iter_mut() {
        *a /= len;
    }
    v
}

/// The correlation of a template at one place of an area.
fn at(area: &[f32], t: &[f32], x: usize, y: usize) -> f32 {
    let (mut sum, mut sq, mut with) = (0f32, 0f32, 0f32);
    for j in 0..ICON_H {
        let row = &area[(y + j) * AREA_W + x..(y + j) * AREA_W + x + ICON_W];
        for (a, b) in row.iter().zip(&t[j * ICON_W..(j + 1) * ICON_W]) {
            sum += a;
            sq += a * a;
            with += a * b;
        }
    }
    with / (sq - sum * sum / (ICON_W * ICON_H) as f32).max(1e-3).sqrt()
}

/// A template's best correlation over an area, and where: every third cell, then around the best.
pub fn best(area: &[f32], t: &[f32]) -> (f32, usize, usize) {
    let mut b = (f32::NEG_INFINITY, 0, 0);
    for y in (0..=AREA_H - ICON_H).step_by(3) {
        for x in (0..=AREA_W - ICON_W).step_by(3) {
            let s = at(area, t, x, y);
            if s > b.0 {
                b = (s, x, y);
            }
        }
    }
    let (bx, by) = (b.1, b.2);
    for y in by.saturating_sub(2)..=(by + 2).min(AREA_H - ICON_H) {
        for x in bx.saturating_sub(2)..=(bx + 2).min(AREA_W - ICON_W) {
            let s = at(area, t, x, y);
            if s > b.0 {
                b = (s, x, y);
            }
        }
    }
    b
}

#[derive(Deserialize)]
struct File {
    potion: BTreeMap<String, String>,
    instrument: BTreeMap<String, String>,
}

type Templates = Vec<(String, Vec<f32>)>;

fn templates(phase: &str) -> &'static Templates {
    static ICONS: OnceLock<(Templates, Templates)> = OnceLock::new();
    let (potion, instrument) = ICONS.get_or_init(|| {
        let file: File = serde_json::from_str(include_str!("../../../data/scan/icons.json")).expect("icons.json");
        let read = |m: &BTreeMap<String, String>| -> Templates {
            m.iter()
                .map(|(name, hex)| {
                    let cells = hex.as_bytes().chunks(2).map(|h| u8::from_str_radix(std::str::from_utf8(h).unwrap(), 16).unwrap() as f32).collect();
                    (name.clone(), normed(cells))
                })
                .collect()
        };
        (read(&file.potion), read(&file.instrument))
    });
    if phase == "potion" {
        potion
    } else {
        instrument
    }
}

/// A template as stored: its cells as bytes in hex.
pub fn stored(t: &[f32]) -> String {
    let top = t.iter().fold(1e-6f32, |m, v| m.max(v.abs()));
    t.iter().map(|v| format!("{:02x}", (128.0 + v / top * 127.0).round() as u8)).collect()
}

pub struct IconRead {
    /// the cards with a template, best first
    pub ranks: Vec<(String, f64)>,
    pub sure: bool,
    pub known: bool,
}

/// The cards of a kind of pick ranked by the icon at a card position; none where no template is on file.
pub fn read(img: &Img, c: &CardPos, k: f64, phase: &str) -> Option<IconRead> {
    use rayon::prelude::*;
    let area = edges(img, c, k);
    let mut ranks: Vec<(String, f64)> = templates(phase).par_iter().map(|(n, t)| (n.clone(), best(&area, t).0 as f64)).collect();
    ranks.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let top = ranks.first()?.1;
    let next = ranks.get(1).map_or(0.0, |r| r.1);
    Some(IconRead { sure: top >= SURE && top - next >= GAP, known: top >= KNOWN, ranks })
}
