//! Cards by the edges of their icons. A card's colours change with the game's gamma and brightness, its glow and the
//! flashes crossing it; the shape of its icon doesn't. Each icon is compared by the correlation of its edge strength
//! with a template learned from recorded games (data/scan/icons.json), which ignores what those change. Tested on
//! recorded games the templates hadn't seen (Nov 2, 2026): 92% right at every gamma and brightness tried, where the
//! colour match of cards.rs fell to 23% at gamma 0.6. Cards sharing one icon are told apart by their title, text or
//! colours and family symbols (`read_no_text`).

use crate::layout::CardPos;
use crate::pixels::{hsv, patch, Img, Rect};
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
/// The icons within this of the best are compared further.
const CLOSE: f64 = 0.12;
/// One further off joins them when its colours fit this well and theirs don't: a German title on three lines reaches up
/// to its icon, and took a card 0.13 under one that looks like it (Pure Leech, 0.998 against Compound Leech's 0.96).
const FAR: f64 = 0.15;
const FAR_COLOURS: f64 = 0.99;
/// A title shape fitting this well names its card: on recorded games the right one's fit was 0.89 at the median in
/// English, and under 0.75 for nine cards in ten in German, Russian and Chinese. This far ahead of the next, it's sure.
const TITLE_FIT: f64 = 0.85;
const TITLE_GAP: f64 = 0.1;
/// An icon's colours: blocks of this many cells, stored as bytes in these steps (data/scan/iconColours.json); the lift
/// keeps dark pixels' ratios from running wild.
const COLOUR_X: usize = 5;
const COLOUR_Y: usize = 6;
const COLOUR_CELLS: usize = 10;
const COLOUR_STEPS: f32 = 40.0;
const COLOUR_LIFT: f32 = 12.0;
/// Colours fitting this well, by this much over the next card's, are sure.
const COLOUR_FIT: f64 = 0.9;
const COLOUR_GAP: f64 = 0.05;
/// Where a card's family symbols may be (reference px), its width when nothing lies over the card, and how much of it
/// the next card takes along with its glow, which a blue card's would pass as Aemberon's symbol.
const SYMBOLS: Rect = Rect::new(-110.0, -40.0, 220.0, 170.0);
const SYMBOLS_W: f64 = 220.0;
const SYMBOLS_COVERED: f64 = 45.0;
/// How far left of a card a long line of its text can run (a Russian Slender-Limb Powder's, with the symbol in it).
const SYMBOLS_SPILL: f64 = 80.0;
/// A symbol's pixels are at least this bright against the brightest of its text (the top `SYMBOLS_TOP` of it), which
/// holds as the game's brightness or a smaller picture dims them.
const SYMBOLS_V: f64 = 0.3;
const SYMBOLS_TOP: usize = 100;
/// Aemberon's blue symbol, in reference pixels, over recorded cards under every change of picture tried: at least 55
/// with it, at most 34 without. Between "none" and "some", or past the top of a symbol's size, it isn't sure.
const BLUE_MIN: f64 = 44.0;
const BLUE_NONE: f64 = 15.0;
const BLUE_SOME: f64 = 50.0;
const BLUE_MAX: f64 = 600.0;
/// The least of the gold or purple symbol that's sure (at least 115 and 14 on the same cards, the other being 0).
const SYMBOL_MIN: f64 = 40.0;
/// Where a card's text would go on under a short one, and how much bright there is on a plain Potion Kit (Small): its
/// gold shows as bright as anything when no white text stands there, as it does on the rare one's longer text (at least
/// 1900 on the games in other languages against at most 650, on English ones 453 to 2684 against 405 to 1065).
const KIT_LINES: Rect = Rect::new(-110.0, 45.0, 220.0, 40.0);
const KIT_PLAIN: f64 = 1100.0;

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

/// Each cell of the area around a card's icon: its mean colour.
pub fn colour_area(img: &Img, c: &CardPos, k: f64) -> Vec<[f32; 3]> {
    let p = patch(img, c.cx, c.cy, c.angle, Rect::new(AREA.x * k, AREA.y * k, AREA.w * k, AREA.h * k), 1.0);
    let mut sum = vec![[0f32; 3]; AREA_W * AREA_H];
    let mut n = vec![0f32; AREA_W * AREA_H];
    for y in 0..p.height {
        for x in 0..p.width {
            let (r, g, b) = p.px(x, y);
            let cell = ((y * AREA_H) / p.height).min(AREA_H - 1) * AREA_W + ((x * AREA_W) / p.width).min(AREA_W - 1);
            sum[cell][0] += r as f32;
            sum[cell][1] += g as f32;
            sum[cell][2] += b as f32;
            n[cell] += 1.0;
        }
    }
    for (v, n) in sum.iter_mut().zip(&n) {
        for a in v.iter_mut() {
            *a /= n.max(1.0);
        }
    }
    sum
}

/// An icon's place as blocks of log colour ratios (red and blue against green): brightness leaves them alone, and gamma
/// only scales them, which their cosine ignores.
pub fn colour_map(area: &[[f32; 3]], x: usize, y: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(COLOUR_X * COLOUR_Y * 2);
    for by in 0..COLOUR_Y {
        for bx in 0..COLOUR_X {
            let mut m = [0f32; 3];
            for j in 0..COLOUR_CELLS {
                for i in 0..COLOUR_CELLS {
                    let v = area[(y + by * COLOUR_CELLS + j) * AREA_W + x + bx * COLOUR_CELLS + i];
                    for (a, b) in m.iter_mut().zip(&v) {
                        *a += b;
                    }
                }
            }
            let n = (COLOUR_CELLS * COLOUR_CELLS) as f32;
            out.push(((m[0] / n + COLOUR_LIFT) / (m[1] / n + COLOUR_LIFT)).ln());
            out.push(((m[2] / n + COLOUR_LIFT) / (m[1] / n + COLOUR_LIFT)).ln());
        }
    }
    out
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let (mut with, mut p, mut q) = (0f32, 0f32, 0f32);
    for (x, y) in a.iter().zip(b) {
        with += x * y;
        p += x * x;
        q += y * y;
    }
    with / (p * q).sqrt().max(1e-6)
}

fn colour_maps() -> &'static BTreeMap<String, Vec<f32>> {
    static MAPS: OnceLock<BTreeMap<String, Vec<f32>>> = OnceLock::new();
    MAPS.get_or_init(|| {
        let file: BTreeMap<String, String> = serde_json::from_str(include_str!("../../../data/scan/iconColours.json")).expect("iconColours.json");
        file.into_iter().map(|(name, hex)| (name, hex.as_bytes().chunks(2).map(|h| (u8::from_str_radix(std::str::from_utf8(h).unwrap(), 16).unwrap() as f32 - 128.0) / COLOUR_STEPS).collect())).collect()
    })
}

/// How much of each family's symbol shows in the part of a card's text not under the next card (`next`), in reference
/// pixels. Symbols keep their colours in every language, and the rest of a plain card's text has none of these.
struct Symbols {
    bone_sentry: f64,
    pest: f64,
    aemberon: f64,
}

fn symbols(img: &Img, c: &CardPos, k: f64, next: Option<&CardPos>, spill: f64) -> Symbols {
    let shows = next.map_or(SYMBOLS_W, |n| ((n.cx - c.cx) / k).min(SYMBOLS_W) - SYMBOLS_COVERED).max(0.0);
    let p = patch(img, c.cx, c.cy, c.angle, Rect::new((SYMBOLS.x - spill) * k, SYMBOLS.y * k, (shows + spill) * k, SYMBOLS.h * k), 1.0);
    let mut pixels: Vec<_> = (0..p.height).flat_map(|y| (0..p.width).map(move |x| (x, y))).map(|(x, y)| { let (r, g, b) = p.px(x, y); hsv(r, g, b) }).collect();
    pixels.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    let top = pixels.get(pixels.len() / SYMBOLS_TOP).map_or(1.0, |p| p.2);
    let (mut gold, mut purple, mut blue) = (0usize, 0usize, 0usize);
    for &(h, s, v) in &pixels {
        if v < SYMBOLS_V * top {
            continue;
        }
        // as tanks.rs tells a monster's family
        if s >= 0.5 && (35.0..=65.0).contains(&h) {
            gold += 1;
        } else if s >= 0.4 && (255.0..=305.0).contains(&h) {
            purple += 1;
        } else if s >= 0.3 && (190.0..=240.0).contains(&h) {
            blue += 1;
        }
    }
    let px = |n: usize| n as f64 / (k * k);
    Symbols { bone_sentry: px(gold), pest: px(purple), aemberon: px(blue) }
}

/// Which of a card's two versions its symbols show, and whether they show it cleanly. Agito's red is left out, as red
/// hearts and links stand in every text: no blue means Agito.
fn version(s: &Symbols, a: &str, b: &str) -> (bool, bool) {
    let family = |n: &str| n.rsplit_once(" - ").map_or("", |x| x.1).to_string();
    let (fa, fb) = (family(a), family(b));
    if fa == "Aemberon" || fb == "Aemberon" {
        let is_blue = s.aemberon >= BLUE_MIN;
        return (is_blue == (fa == "Aemberon"), s.aemberon <= BLUE_NONE || (BLUE_SOME..=BLUE_MAX).contains(&s.aemberon));
    }
    let (ca, cb) = (if fa == "Pest" { s.pest } else { s.bone_sentry }, if fb == "Pest" { s.pest } else { s.bone_sentry });
    (ca >= cb, ca.max(cb) >= SYMBOL_MIN && ca.min(cb) <= ca.max(cb) / 4.0)
}

/// Whether a Potion Kit (Small) is the plain one rather than the rare one, which look alike: by how little of its text
/// there is.
fn plain_kit(img: &Img, c: &CardPos, k: f64, next: Option<&CardPos>) -> bool {
    let shows = next.map_or(KIT_LINES.w, |n| ((n.cx - c.cx) / k).min(KIT_LINES.w) - SYMBOLS_COVERED).max(0.0);
    let p = patch(img, c.cx, c.cy, c.angle, Rect::new(KIT_LINES.x * k, KIT_LINES.y * k, shows * k, KIT_LINES.h * k), 1.0);
    let mut v: Vec<_> = (0..p.height).flat_map(|y| (0..p.width).map(move |x| (x, y))).map(|(x, y)| { let (r, g, b) = p.px(x, y); hsv(r, g, b).2 }).collect();
    v.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let top = v.get(v.len() / SYMBOLS_TOP).copied().unwrap_or(1.0);
    v.iter().filter(|&&x| x >= 0.75 * top).count() as f64 / (k * k) >= KIT_PLAIN
}

fn base(name: &str) -> &str {
    name.rsplit_once(" - ").map_or(name, |x| x.0)
}

/// As `read`, with no text to go by, in any language. Many potions share a bottle: those whose icons fit about as well
/// are told apart by a title shape that fits very well (only an English client's does), else by the colours around the
/// icon, which hold both the liquid and the card's rarity. Two versions of a card share all of that, so the family
/// symbol in the text tells them. `next`: the card lying over this one's right side. Tested on real games of other
/// languages (German, Russian and Traditional Chinese, Nov 4, 2026, none of them learned from).
pub fn read_no_text(img: &Img, c: &CardPos, k: f64, phase: &str, next: Option<&CardPos>) -> Option<IconRead> {
    let mut icon = read(img, c, k, phase)?;
    if phase != "potion" {
        return Some(icon);
    }
    let top = icon.ranks[0].1;
    let close = icon.ranks.iter().take_while(|r| r.1 >= top - CLOSE).count();
    let titles = title_edges(img, c, k);
    let edge = edges(img, c, k);
    let colours = colour_area(img, c, k);
    let title_fit = |n: &str| title_shapes().iter().find(|t| t.0 == n).map_or(-1.0, |t| title_best(&titles, &t.1).0 as f64);
    let colour_fit = |n: &str| -> f64 {
        let Some(t) = templates(phase).iter().find(|t| t.0 == n) else { return -1.0 };
        let (_, x, y) = best(&edge, &t.1);
        colour_maps().get(n).map_or(-1.0, |m| cosine(&colour_map(&colours, x, y), m) as f64)
    };
    // the candidates, by their place among the ranks
    let mut at: Vec<usize> = (0..close).collect();
    if !icon.ranks[..close].iter().any(|r| colour_fit(&r.0) >= FAR_COLOURS) {
        at.extend((close..icon.ranks.len()).take_while(|&i| icon.ranks[i].1 >= top - FAR).filter(|&i| colour_fit(&icon.ranks[i].0) >= FAR_COLOURS));
    }
    if at.len() < 2 {
        return Some(icon);
    }
    let names: Vec<String> = at.iter().map(|&i| icon.ranks[i].0.clone()).collect();
    let by = |fit: &dyn Fn(&str) -> f64| -> Vec<(usize, f64)> {
        let mut v: Vec<(usize, f64)> = names.iter().enumerate().map(|(i, n)| (i, fit(n))).collect();
        v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        v
    };
    let titled = by(&title_fit);
    let (mut chosen, mut sure) = if titled[0].1 >= TITLE_FIT {
        (titled[0].0, titled.get(1).is_some_and(|n| titled[0].1 - n.1 >= TITLE_GAP))
    } else {
        let coloured = by(&colour_fit);
        let (first, fit) = coloured[0];
        // the next that isn't this card's other version
        let next_best = coloured.iter().find(|x| base(&names[x.0]) != base(&names[first])).map_or(-1.0, |x| x.1);
        (first, fit >= COLOUR_FIT && fit - next_best >= COLOUR_GAP)
    };
    // the two small kits share a bag and a colour
    if titled[0].1 < TITLE_FIT && names[chosen].ends_with("Potion Kit (Small)") {
        let want = if plain_kit(img, c, k, next) { "Potion Kit (Small)" } else { "Rare Potion Kit (Small)" };
        if let Some(i) = names.iter().position(|n| n == want) {
            chosen = i;
        }
    }
    if let Some(twin) = (0..names.len()).find(|&i| i != chosen && base(&names[i]) == base(&names[chosen]) && names[i].contains(" - ")) {
        let mut seen = symbols(img, c, k, next, 0.0);
        if seen.bone_sentry == 0.0 && seen.pest == 0.0 {
            let wide = symbols(img, c, k, next, SYMBOLS_SPILL);
            (seen.bone_sentry, seen.pest) = (wide.bone_sentry, wide.pest);
        }
        let (first, clean) = version(&seen, &names[chosen], &names[twin]);
        if !first {
            chosen = twin;
        }
        sure = sure && clean;
    }
    let picked = icon.ranks.remove(at[chosen]);
    icon.ranks.insert(0, picked);
    icon.sure = icon.known && sure;
    Some(icon)
}
