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
/// Where a card's title and first lines may be, and the grid they're read into (3 px a cell), for telling apart the
/// potions that look alike with no text reader (data/scan/titleShapes.json; a template is this much smaller than it).
const TITLE_AREA: Rect = Rect::new(-140.0, -75.0, 270.0, 150.0);
pub const TITLE_AREA_W: usize = 90;
pub const TITLE_AREA_H: usize = 50;
pub const TITLE_W: usize = 80;
pub const TITLE_H: usize = 40;
/// The icons within this of the best are compared by their titles; a title this far ahead of the next is sure.
const CLOSE: f64 = 0.12;
const TITLE_GAP: f64 = 0.1;

/// The edges of the area around a card's icon, straightened: the log of their strength, as gamma and brightness scale
/// it, so they only shift what the correlation ignores.
pub fn edges(img: &Img, c: &CardPos, k: f64) -> Vec<f32> {
    edges_in(img, c, k, AREA, AREA_W, AREA_H)
}

/// The same around a card's title and first lines.
pub fn title_edges(img: &Img, c: &CardPos, k: f64) -> Vec<f32> {
    edges_in(img, c, k, TITLE_AREA, TITLE_AREA_W, TITLE_AREA_H)
}

fn edges_in(img: &Img, c: &CardPos, k: f64, area: Rect, area_w: usize, area_h: usize) -> Vec<f32> {
    let p = patch(img, c.cx, c.cy, c.angle, Rect::new(area.x * k, area.y * k, area.w * k, area.h * k), 1.0);
    let mut grey = vec![0f32; area_w * area_h];
    let mut n = vec![0f32; area_w * area_h];
    for y in 0..p.height {
        for x in 0..p.width {
            let (r, g, b) = p.px(x, y);
            let cell = ((y * area_h) / p.height).min(area_h - 1) * area_w + ((x * area_w) / p.width).min(area_w - 1);
            grey[cell] += 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
            n[cell] += 1.0;
        }
    }
    for (v, n) in grey.iter_mut().zip(&n) {
        *v /= n.max(1.0);
    }
    let mut out = vec![0f32; area_w * area_h];
    for y in 1..area_h - 1 {
        for x in 1..area_w - 1 {
            let at = |dx: usize, dy: usize| grey[(y + dy - 1) * area_w + x + dx - 1];
            let gx = at(2, 0) + 2.0 * at(2, 1) + at(2, 2) - at(0, 0) - 2.0 * at(0, 1) - at(0, 2);
            let gy = at(0, 2) + 2.0 * at(1, 2) + at(2, 2) - at(0, 0) - 2.0 * at(1, 0) - at(2, 0);
            out[y * area_w + x] = (1.0 + (gx * gx + gy * gy).sqrt()).ln();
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
    fit_at(area, AREA_W, t, ICON_W, ICON_H, x, y)
}

fn fit_at(area: &[f32], area_w: usize, t: &[f32], w: usize, h: usize, x: usize, y: usize) -> f32 {
    let (mut sum, mut sq, mut with) = (0f32, 0f32, 0f32);
    for j in 0..h {
        let row = &area[(y + j) * area_w + x..(y + j) * area_w + x + w];
        for (a, b) in row.iter().zip(&t[j * w..(j + 1) * w]) {
            sum += a;
            sq += a * a;
            with += a * b;
        }
    }
    with / (sq - sum * sum / (w * h) as f32).max(1e-3).sqrt()
}

/// A title template's best correlation over its area, and where.
pub fn title_best(area: &[f32], t: &[f32]) -> (f32, usize, usize) {
    let mut b = (f32::NEG_INFINITY, 0, 0);
    for y in 0..=TITLE_AREA_H - TITLE_H {
        for x in 0..=TITLE_AREA_W - TITLE_W {
            let s = fit_at(area, TITLE_AREA_W, t, TITLE_W, TITLE_H, x, y);
            if s > b.0 {
                b = (s, x, y);
            }
        }
    }
    b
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

fn parsed(m: &BTreeMap<String, String>) -> Templates {
    m.iter()
        .map(|(name, hex)| {
            let cells = hex.as_bytes().chunks(2).map(|h| u8::from_str_radix(std::str::from_utf8(h).unwrap(), 16).unwrap() as f32).collect();
            (name.clone(), normed(cells))
        })
        .collect()
}

fn title_shapes() -> &'static Templates {
    static TITLES: OnceLock<Templates> = OnceLock::new();
    TITLES.get_or_init(|| parsed(&serde_json::from_str(include_str!("../../../data/scan/titleShapes.json")).expect("titleShapes.json")))
}

fn templates(phase: &str) -> &'static Templates {
    static ICONS: OnceLock<(Templates, Templates)> = OnceLock::new();
    let (potion, instrument) = ICONS.get_or_init(|| {
        let file: File = serde_json::from_str(include_str!("../../../data/scan/icons.json")).expect("icons.json");
        (parsed(&file.potion), parsed(&file.instrument))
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

/// As `read`, with no text to go by: many potions share a bottle (the Slender-Limb Powders one icon), so those whose
/// icons fit about as well are told apart by the shape of their title and first lines. Tested on games the templates
/// hadn't seen (Nov 3, 2026): 93.2% of potions right, 90.9% by the icon alone.
pub fn read_no_text(img: &Img, c: &CardPos, k: f64, phase: &str) -> Option<IconRead> {
    let mut icon = read(img, c, k, phase)?;
    let top = icon.ranks[0].1;
    let close = icon.ranks.iter().take_while(|r| r.1 >= top - CLOSE).count();
    if phase != "potion" || close < 2 {
        return Some(icon);
    }
    let area = title_edges(img, c, k);
    let mut fits: Vec<(usize, f64)> = (0..close)
        .filter_map(|i| title_shapes().iter().find(|t| t.0 == icon.ranks[i].0).map(|t| (i, title_best(&area, &t.1).0 as f64)))
        .collect();
    fits.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let Some(&(chosen, fit)) = fits.first() else {
        icon.sure = false;
        return Some(icon);
    };
    let picked = icon.ranks.remove(chosen);
    icon.ranks.insert(0, picked);
    icon.sure = icon.known && fits.get(1).is_some_and(|n| fit - n.1 >= TITLE_GAP);
    Some(icon)
}
