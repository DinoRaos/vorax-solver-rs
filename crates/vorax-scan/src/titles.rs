//! The cards' printed names (src/solver/scan/titles.ts), read by a text reader (OCR) and matched to the known
//! names. A clearly read name outranks the picture match; when two names fit about as well, the picture picks
//! between them; when nothing is read, the picture's answer stands.

use crate::cards::read_at;
use crate::data::ScanData;
use crate::icons;
use crate::layout::{card_face, layout_at, CardPos};
use crate::pixels::{clamp_u8, patch, Img, Rect};
use crate::reading::{FieldRead, Fields, Problem, Reading};
use std::collections::HashMap;

const MIN_Q: f64 = 6.0;
const GAP: f64 = 3.0;

fn letters(t: &str) -> Vec<char> {
    t.to_lowercase().chars().filter(|c| c.is_ascii_lowercase()).collect()
}

/// For each start of p, the fewest edits that match it somewhere inside t.
fn prefix_costs(p: &[char], t: &[char]) -> Vec<usize> {
    let mut prev = vec![0usize; t.len() + 1];
    let mut best = vec![0];
    for i in 1..=p.len() {
        let mut row = vec![i; t.len() + 1];
        for j in 1..=t.len() {
            row[j] = (prev[j] + 1).min(row[j - 1] + 1).min(prev[j - 1] + usize::from(p[i - 1] != t[j - 1]));
        }
        best.push(*row.iter().min().unwrap());
        prev = row;
    }
    best
}

/// How much of a name the text shows: its letters matched, less two per mistake, less a half per missing letter at its end.
pub fn name_fit(name: &str, text: &str) -> f64 {
    let p = letters(name);
    let t = letters(text);
    if t.is_empty() {
        return f64::NEG_INFINITY;
    }
    let c = prefix_costs(&p, &t);
    let mut q = f64::NEG_INFINITY;
    for i in p.len().min(6)..=p.len() {
        q = q.max(i as f64 - 2.0 * c[i] as f64 - 0.5 * (p.len() - i) as f64);
    }
    q
}

const TITLE_AREA: Rect = Rect::new(-140.0, -110.0, 280.0, 150.0);
const ZOOM: f64 = 2.0;
const BLUR: usize = 8;

/// A card's title area, straightened and enlarged, as dark text on white.
pub fn title_crop(img: &Img, c: &CardPos, k: f64) -> Img {
    let r = Rect::new(TITLE_AREA.x * ZOOM, TITLE_AREA.y * ZOOM, TITLE_AREA.w * ZOOM, TITLE_AREA.h * ZOOM);
    let p = patch(img, c.cx, c.cy, c.angle, r, k / ZOOM);
    let (w, h) = (p.width, p.height);
    let g: Vec<f32> = (0..w * h).map(|i| p.data[i * 4].max(p.data[i * 4 + 1]).max(p.data[i * 4 + 2]) as f32).collect();
    let mut sum = vec![0f64; (w + 1) * (h + 1)];
    for y in 0..h {
        for x in 0..w {
            sum[(y + 1) * (w + 1) + x + 1] = g[y * w + x] as f64 + sum[y * (w + 1) + x + 1] + sum[(y + 1) * (w + 1) + x] - sum[y * (w + 1) + x];
        }
    }
    let mut lift = vec![0f32; w * h];
    let mut top = 1.0f64;
    for y in 0..h {
        for x in 0..w {
            let (x0, x1, y0, y1) = (x.saturating_sub(BLUR), w.min(x + BLUR + 1), y.saturating_sub(BLUR), h.min(y + BLUR + 1));
            let mean = (sum[y1 * (w + 1) + x1] - sum[y0 * (w + 1) + x1] - sum[y1 * (w + 1) + x0] + sum[y0 * (w + 1) + x0]) / ((x1 - x0) * (y1 - y0)) as f64;
            lift[y * w + x] = (g[y * w + x] as f64 - mean).max(0.0) as f32;
            top = top.max(lift[y * w + x] as f64);
        }
    }
    let mut out = Img::new(w, h);
    for i in 0..w * h {
        let v = clamp_u8(255.0 - (lift[i] as f64 / top * 400.0).min(255.0));
        out.data[i * 4] = v;
        out.data[i * 4 + 1] = v;
        out.data[i * 4 + 2] = v;
        out.data[i * 4 + 3] = 255;
    }
    out
}

/// Lower-case letters and digits ("+30" counts: it tells cards apart).
fn alnum(t: &str) -> Vec<char> {
    t.to_lowercase().chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}

/// A character's weight: digits tell cards apart ("+30" against "+31"), so they count, and cost, three letters.
fn weight(c: char) -> f64 {
    if c.is_ascii_digit() {
        3.0
    } else {
        1.0
    }
}

/// How well a whole line read fits somewhere inside a card's text: its weight, less two per weighted mistake. The
/// line is all there is of it on screen (cards in hand overlap, so a line is its start), so all of it must fit.
fn line_fit(p: &[char], t: &[char]) -> f64 {
    let mut prev = vec![0.0; t.len() + 1];
    for &a in p {
        let mut row = vec![prev[0] + weight(a); t.len() + 1];
        for (j, &b) in t.iter().enumerate() {
            let sub = if a == b { 0.0 } else { weight(a).max(weight(b)) };
            row[j + 1] = (prev[j + 1] + weight(a)).min(row[j] + weight(b)).min(prev[j] + sub);
        }
        prev = row;
    }
    (p.iter().map(|&c| weight(c)).sum::<f64>() - 2.0 * prev.iter().cloned().fold(f64::INFINITY, f64::min)).max(0.0)
}

/// A card known by its text where its title can't be read (selected and glowing, a long name over two lines, a
/// red ULT card): each line read is fitted inside each card's text (`line_fit`). Lines many cards share score
/// alike; the ones that tell them apart decide. The ranking, when one card clearly leads.
fn by_text(data: &ScanData, phase: &str, text: &str) -> Option<Vec<(String, f64)>> {
    let texts = match phase {
        "potion" => &data.card_texts.potion,
        "instrument" => &data.card_texts.instrument,
        _ => return None,
    };
    let lines: Vec<Vec<char>> = text.lines().map(alnum).filter(|l| l.len() >= 4).collect();
    if lines.is_empty() || texts.is_empty() {
        return None;
    }
    let mut r: Vec<(String, f64)> = texts
        .iter()
        .map(|(name, t)| {
            let t = alnum(t);
            (name.clone(), lines.iter().map(|l| line_fit(l, &t)).sum())
        })
        .collect();
    r.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    (r[0].1 >= TEXT_MIN && r[0].1 - r.get(1).map_or(0.0, |x| x.1) >= TEXT_GAP).then_some(r)
}

/// A card by the pieces of its title that were read (cards in hand overlap, art lies over names): each line read is
/// fitted inside each name (`line_fit`). The ranking, when one name clearly leads, by the same measures as a whole
/// title, so a word many names share ("Experiment") decides nothing, and the picture finds it `likely`.
fn pieces(names: &[String], likely: &[(String, f64)], text: &str) -> Option<Vec<(String, f64)>> {
    let lines: Vec<Vec<char>> = text.lines().map(alnum).filter(|l| l.len() >= 4).collect();
    let mut r: Vec<(String, f64)> = names.iter().map(|n| (n.clone(), lines.iter().map(|l| line_fit(l, &alnum(n))).sum())).collect();
    r.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    (settled(&r) && likely.iter().any(|x| x.0 == r[0].0)).then_some(r)
}

/// How much text must fit one card, and by how much more than the next, to name it by its text.
const TEXT_MIN: f64 = 10.0;
const TEXT_GAP: f64 = 6.0;

fn names_for<'a>(data: &'a ScanData, phase: &str) -> &'a [String] {
    match phase {
        "potion" => &data.names.potion,
        "instrument" => &data.names.instrument,
        _ => &data.names.protocol,
    }
}

fn ranked(data: &ScanData, phase: &str, text: &str) -> Vec<(String, f64)> {
    let mut r: Vec<(String, f64)> = names_for(data, phase).iter().map(|n| (n.clone(), name_fit(n, text))).collect();
    r.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    r
}

fn settled(r: &[(String, f64)]) -> bool {
    r[0].1 >= MIN_Q && r[0].1 - r.get(1).map_or(f64::NEG_INFINITY, |x| x.1) >= GAP
}

/// Some of a hand's cards matched by their pictures: per position, the best few cards, its field, and whether
/// no picture was close enough.
#[derive(Clone, Debug)]
pub struct PictureRead {
    pub ranks: Vec<(String, f64)>,
    pub field: Option<FieldRead>,
    pub unknown: bool,
}

/// The pictures of the given card positions, read as the reading's own would be.
/// `hand_dy`: the reading's hand_dy (0 where the layout puts the hand); `ui`: its interface scale.
pub fn pictures(img: &Img, data: &ScanData, phase: &str, size: usize, slots: &[usize], hand_dy: f64, ui: f64) -> HashMap<usize, PictureRead> {
    let l = layout_at(img.width, img.height, ui).shifted_hand(hand_dy);
    let r = read_at(img, &l, size, phase, data, Some(slots));
    slots
        .iter()
        .map(|&j| {
            let key = format!("hand{j}");
            let unknown = r.problems.iter().any(|p| matches!(p, Problem::UnknownArt { field, .. } if *field == key));
            (j, PictureRead { ranks: r.ranks[j].clone(), field: r.fields.get(&key).cloned(), unknown })
        })
        .collect()
}

const PHASES: [&str; 3] = ["potion", "instrument", "protocol"];

/// The reading with each card's printed name added. `read_text` reads a title crop (OCR); `pictures` matches
/// the cards whose names can't be settled, when the reading left them out.
pub fn read_titles(img: &Img, reading: Reading, data: &ScanData, read_text: &mut dyn FnMut(&Img) -> String, pictures_of: Option<&dyn Fn(&str, usize, &[usize]) -> HashMap<usize, PictureRead>>) -> Reading {
    read_cards(img, reading, data, read_text, pictures_of, false)
}

/// The reading with each card named with no text reader on this PC: the kind of pick and the cards by their icons.
pub fn read_icons(img: &Img, reading: Reading, data: &ScanData, pictures_of: Option<&dyn Fn(&str, usize, &[usize]) -> HashMap<usize, PictureRead>>) -> Reading {
    read_cards(img, reading, data, &mut |_| String::new(), pictures_of, true)
}

/// As `read_titles`, unless the text reader made out too few cards' names under any kind of pick: then as with no
/// reader. A reader for another alphabet reads English titles as nonsense, and on a client in another language one
/// word can still settle a card, and wrongly ("Xeno-Hormon" in the German for Targeted Xeno-Hormone), so one isn't
/// enough.
pub fn read_best(img: &Img, reading: Reading, data: &ScanData, read_text: &mut dyn FnMut(&Img) -> String, pictures_of: Option<&dyn Fn(&str, usize, &[usize]) -> HashMap<usize, PictureRead>>) -> Reading {
    let mut texts = Vec::new();
    let mut read = |c: &Img| {
        let t = read_text(c);
        texts.push(t.clone());
        t
    };
    let titled = read_titles(img, reading.clone(), data, &mut read, pictures_of);
    // no hand holds a card twice: one word of a client in another language can settle two ("Xeno-Hormon")
    let made_out = |least: usize| {
        PHASES.iter().any(|p| {
            let mut names: Vec<String> = texts.iter().map(|t| ranked(data, p, t)).filter(|r| settled(r)).map(|r| r[0].0.clone()).collect();
            names.sort();
            names.dedup();
            names.len() >= least
        })
    };
    if texts.is_empty() || made_out(TITLES_READ) {
        return titled;
    }
    let icons = read_icons(img, reading, data, pictures_of);
    // Surgical Protocols have no icons to go by, so any name made out is more than those can tell
    if icons.state.phase == vorax::advisor::ScreenPhase::Protocol && made_out(1) {
        return titled;
    }
    icons
}

/// How many of a hand's names the text reader must make out for its reading to stand.
const TITLES_READ: usize = 2;

/// Under this mean fit no card of a hand has an icon on file: Surgical Protocols (0.42-0.49 on 64 recorded boards,
/// where potions and instruments were at least 0.61 under their own kind).
const KIND_FIT: f64 = 0.55;

/// The kind of pick the cards at `pos` are, by how well the icons of each kind fit them. The two kinds' icons don't
/// look alike: on 578 recorded boards the kind that fit better was always the right one.
fn kind_by_icons(img: &Img, pos: &[crate::layout::CardPos], k: f64) -> &'static str {
    let fit = |phase: &str| pos.iter().map(|c| icons::read(img, c, k, phase).map_or(0.0, |i| i.ranks[0].1)).sum::<f64>() / pos.len().max(1) as f64;
    let (potion, instrument) = (fit("potion"), fit("instrument"));
    if potion.max(instrument) < KIND_FIT {
        "protocol"
    } else if potion >= instrument {
        "potion"
    } else {
        "instrument"
    }
}

fn read_cards(img: &Img, reading: Reading, data: &ScanData, read_text: &mut dyn FnMut(&Img) -> String, pictures_of: Option<&dyn Fn(&str, usize, &[usize]) -> HashMap<usize, PictureRead>>, no_reader: bool) -> Reading {
    let read = reading.hand_ranks.as_ref().map_or(0, |r| r.len());
    if (read == 0 && reading.hand_pending != Some(true)) || reading.has(|p| matches!(p, Problem::NotFound | Problem::Animating)) {
        return reading;
    }
    let l = layout_at(img.width, img.height, reading.ui()).shifted_hand(reading.hand_dy.unwrap_or(0.0));
    let header = match reading.state.phase {
        vorax::advisor::ScreenPhase::Potion => "potion",
        vorax::advisor::ScreenPhase::Instrument => "instrument",
        vorax::advisor::ScreenPhase::Protocol => "protocol",
    };
    let size = if read > 0 { read } else { reading.hand_size.unwrap_or(3) };
    let phases: Vec<&str> = if no_reader {
        vec![kind_by_icons(img, &l.hand_at(size), l.k)]
    } else if reading.fields.get("phase").is_some_and(|f| f.sure) {
        vec![header]
    } else {
        PHASES.to_vec()
    };
    let texts: Vec<String> = l.hand_at(size).iter().map(|c| read_text(&title_crop(img, c, l.k))).collect();
    let mut best: Option<(&str, Vec<Vec<(String, f64)>>, f64)> = None;
    for phase in phases {
        let slots: Vec<Vec<(String, f64)>> = texts.iter().map(|t| ranked(data, phase, t)).collect();
        let fit = slots.iter().fold(0.0, |s, r| s + r[0].1.max(0.0));
        if best.as_ref().is_none_or(|b| fit > b.2) {
            best = Some((phase, slots, fit));
        }
    }
    let (mut phase, mut slots, _) = best.unwrap();
    // a selected card over the header can leave it read for sure as the wrong kind of pick: no name settling under it,
    // while they do under another kind, is the names' say
    let count = |s: &[Vec<(String, f64)>]| s.iter().filter(|r| settled(r)).count();
    if count(&slots) == 0 {
        for other in PHASES.into_iter().filter(|p| *p != phase) {
            let under: Vec<Vec<(String, f64)>> = texts.iter().map(|t| ranked(data, other, t)).collect();
            if count(&under) >= 2 {
                (phase, slots) = (other, under);
                break;
            }
        }
    }
    let pos = l.hand_at(size);

    let need: Vec<usize> = slots.iter().enumerate().filter(|(_, r)| !settled(r)).map(|(j, _)| j).collect();
    let from_reading = read == size && phase == header;
    let pics: HashMap<usize, PictureRead> = if from_reading {
        need.iter()
            .map(|&j| {
                let key = format!("hand{j}");
                let unknown = reading.problems.iter().any(|p| matches!(p, Problem::UnknownArt { field, .. } if *field == key));
                (j, PictureRead { ranks: reading.hand_ranks.as_ref().unwrap()[j].clone(), field: reading.fields.get(&key).cloned(), unknown })
            })
            .collect()
    } else if !need.is_empty() {
        pictures_of.map(|f| f(phase, size, &need)).unwrap_or_default()
    } else {
        HashMap::new()
    };
    // the colour match not sure of a card: its icon's edges, where they know it
    let mut pics = pics;
    if phase != "protocol" {
        for &j in &need {
            // a slot with no text where a reader ran: the pictures alone, as they always read. With no reader the icons
            // always have their say, as the pictures' sureness counts the shape of an English card's text.
            if !no_reader && (texts[j].trim().is_empty() || pics.get(&j).and_then(|p| p.field.as_ref()).is_some_and(|f| f.sure)) {
                continue;
            }
            let icon = if no_reader { icons::read_no_text(img, &pos[j], l.k, phase, pos.get(j + 1)) } else { icons::read(img, &pos[j], l.k, phase) };
            let Some(icon) = icon.filter(|i| i.known) else { continue };
            let (top, next) = (&icon.ranks[0], icon.ranks.get(1));
            let field = FieldRead { sure: icon.sure, guess: Some(top.0.clone()), score: Some(top.1), second: next.map(|x| x.1) };
            let mut ranks: Vec<(String, f64)> = icon.ranks.iter().take(3).cloned().collect();
            for other in pics.remove(&j).map_or(vec![], |p| p.ranks) {
                if !ranks.iter().any(|r| r.0 == other.0) {
                    ranks.push(other);
                }
            }
            pics.insert(j, PictureRead { ranks, field: Some(field), unknown: false });
        }
    }
    // a title not made out: the card by the pieces of its title that were read, when its picture finds it likely too
    // (a statue over a name reads "plague / Lady e / Quarter"); else by the rest of its text
    let slots: Vec<Vec<(String, f64)>> = slots
        .into_iter()
        .enumerate()
        .map(|(j, r)| {
            if settled(&r) {
                return r;
            }
            let pic = pics.get(&j);
            let sure = pic.and_then(|p| p.field.as_ref()).filter(|f| f.sure);
            if phase == "protocol" || sure.is_some() {
                // nothing is advised on protocols; a sure picture stands, unless the text agrees
                return by_text(data, phase, &texts[j]).filter(|t| sure.is_some_and(|f| f.guess.as_deref() == Some(&t[0].0))).unwrap_or(r);
            }
            pieces(names_for(data, phase), pic.map_or(&[][..], |p| &p.ranks), &texts[j]).or_else(|| by_text(data, phase, &texts[j])).unwrap_or(r)
        })
        .collect();

    let mut fields: Fields = reading.fields.iter().filter(|(k, _)| !(k.len() == 5 && k.starts_with("hand") && k.as_bytes()[4].is_ascii_digit())).map(|(k, v)| (k.clone(), v.clone())).collect();
    let mut hand = Vec::new();
    let mut unknown = Vec::new();
    for (j, r) in slots.iter().enumerate() {
        let (top, second) = (&r[0], r.get(1));
        let key = format!("hand{j}");
        let pic = pics.get(&j);
        let mut name: Option<String> = None;
        if settled(r) {
            name = Some(top.0.clone());
            fields.insert(key, FieldRead { sure: true, guess: name.clone(), score: Some(top.1), second: second.map(|s| s.1) });
        } else if top.1 >= MIN_Q {
            let close: Vec<&String> = r.iter().filter(|(_, q)| *q >= top.1 - GAP).map(|(n, _)| n).collect();
            let n = pic.and_then(|p| p.ranks.iter().find(|(n, _)| close.contains(&n)).map(|x| x.0.clone())).unwrap_or_else(|| top.0.clone());
            let sure = pic.is_some_and(|p| p.ranks.first().is_some_and(|x| x.0 == n) && p.field.as_ref().is_some_and(|f| f.sure));
            fields.insert(key, FieldRead { sure, guess: Some(n.clone()), score: Some(top.1), second: second.map(|s| s.1) });
            name = Some(n);
        } else if let Some(p) = pic.filter(|p| !p.unknown && p.field.as_ref().is_some_and(|f| f.guess.is_some())) {
            name = p.field.as_ref().unwrap().guess.clone();
            fields.insert(key, p.field.clone().unwrap());
        } else {
            fields.insert(key, pic.and_then(|p| p.field.clone()).unwrap_or(FieldRead::sure(false)));
        }
        match name {
            Some(n) => hand.push(n),
            None => unknown.push(j),
        }
    }
    let mut problems: Vec<Problem> = reading.problems.iter().filter(|p| !matches!(p, Problem::UnknownArt { .. })).cloned().collect();
    for &j in &unknown {
        let text = texts[j].trim();
        problems.push(Problem::UnknownArt { field: format!("hand{j}"), crop: card_face(&pos[j], l.k), hand: (size != 3).then_some(size as u8), text: (!text.is_empty()).then(|| text.to_string()) });
    }
    if phase != header {
        fields.insert("phase".into(), FieldRead { sure: unknown.is_empty(), guess: Some(phase.into()), ..Default::default() });
    }
    let mut state = reading.state.clone();
    state.phase = match phase {
        "potion" => vorax::advisor::ScreenPhase::Potion,
        "instrument" => vorax::advisor::ScreenPhase::Instrument,
        _ => vorax::advisor::ScreenPhase::Protocol,
    };
    state.hand = hand;
    // a refresh count read under the header's kind of pick belongs to the one the names show
    if phase != header && phase != "protocol" {
        let left = if header == "potion" { reading.state.potion_refreshes } else { reading.state.instrument_refreshes };
        if phase == "potion" {
            state.potion_refreshes = left;
        } else {
            state.instrument_refreshes = left;
        }
    }
    Reading { state, fields, problems, hand_ranks: Some((0..pos.len()).map(|j| pics.get(&j).map(|p| p.ranks.clone()).unwrap_or_default()).collect()), hand_pending: None, ..reading }
}

#[cfg(test)]
mod tests {
    use super::{by_text, pieces};
    use crate::data::scan_data;

    fn named(text: &str) -> Option<String> {
        by_text(scan_data(), "potion", text).map(|r| r[0].0.clone())
    }

    #[test]
    fn a_card_without_its_title_is_known_by_its_text() {
        // as the text reader read them off real boards (Nov 1, 2026): a selected card's title lost in its glow
        assert_eq!(named("Solution\nSelect 1 group(s) o\nmonsters and +30\nSe\nmot").as_deref(), Some("Leptomeningeal Solution"));
        assert_eq!(named("d\nThe l'!ate\nof All FAgitoes awak\nm").as_deref(), Some("The Holiest Water"));
        // two cards whose visible lines are the same: no guess
        assert_eq!(named("tiot\nIS ofl\nSpinal Solution -A\nAdd 1 group(s) o"), None);
        assert_eq!(named(""), None);
    }

    #[test]
    fn the_cards_added_last_are_known_by_their_text_too() {
        // the lines the text reader read off their hovered pictures (Nov 3, 2026), the titles left out
        for (phase, name, text) in [
            ("potion", "Compound Revitalizing Pill", "All monsters mutate into\nrandom 5 Aemberons and\n+11 to their *Activity. +11\nadditional Activity to Magic\n5 Aemberons and +11\nadditional Q Quantity to Rare"),
            ("potion", "Insect Attractant", "Add 4 group(s) of Pests. +10\nActivity and +15\nQuantity to existing\n-O pests for every 1 group(s)\nover the limit"),
            ("potion", "Plague Quarter Peat Poultice", "When you have at least 1\ngroup(s) of B Bone Sentries,\nremove all monsters that are\nnot B Bone Sentries. +20\nActivity and +39\nQuantity to all Bone"),
            ("potion", "Slough Solution", "Select 1-2 groups of monsters\nand fuse them into 1 group(s)\nof Pests"),
            ("instrument", "Aberrant Stinger", "Every 3 round(s), all monsters\nmutate into random monsters"),
            ("instrument", "Beak of the Twice-Born", "At the end of the round, if\nthere are 2 group(s) of\nmonsters, add 1 group(s) of\nmonsters. If there are 6\ngroup(s) of monsters,\nmonsters with the highest\nTotal Activitv devour"),
            ("instrument", "Black Goat Gut Suture", "At the end of the round, for\nevery 3 group(s) of monsters\nof the same rarity you have,\nfuse them into 1 group(s) of\nmonsters of higher rarity"),
            ("instrument", "Egg-Burdened Butterfly", "Every 3 round(s), 2 random\ngroup(s) of Pests fuse into 1\ngroup(s) of random Pests"),
            ("instrument", "Eyelid Speculum", "When removing a monster,\n+20 Activity and +20\nQuantity to 1 group(s) of\nmonsters with the highest\n*Total Activity"),
            ("instrument", "Incubation Sac", "When you have at least 2\ngroup(s) of Pests, +45\nQuantity to all monsters\neach time you add a monster"),
            ("instrument", "Lady of the Plague Quarter", "Every 2 round(s), 1 random\ngroup(s) of monsters within\neach rarity awaken into\nmonsters that are 1 tier(s)\nhigher in rarity"),
            ("instrument", "Two-Inch Skull Nail", "When adding a monster, if the\nMax Incubation Tank Quantity\nis exceeded, +25 Activity\nand +25 Quantity to 1\ngroup(s) of monsters with the\nlowest *Total Activity"),
            ("instrument", "Vermicular Spinal Cord", "Wheriaddine a monster, it has\na 75% chance to mutate into\nan 5 Aemberon and +80 to its\nActivity"),
        ] {
            assert_eq!(by_text(scan_data(), phase, text).map(|r| r[0].0.clone()).as_deref(), Some(name), "{text}");
        }
    }

    #[test]
    fn a_card_is_known_by_pieces_of_its_title_its_picture_finds_likely() {
        let named = |phase: &str, likely: &[&str], text: &str| {
            let d = scan_data();
            let names = match phase {
                "potion" => &d.names.potion,
                "instrument" => &d.names.instrument,
                _ => &d.names.protocol,
            };
            let likely: Vec<(String, f64)> = likely.iter().map(|n| (n.to_string(), 0.9)).collect();
            pieces(names, &likely, text).map(|r| r[0].0.clone())
        };
        // as the text reader read them off real boards (Nov 2, 2026): a statue over the name, a neighbour over its end
        assert_eq!(named("instrument", &["Lady of the Plague Quarter", "Sinew Garrote"], "plague
Lady e
Quarter
Every 2 round(s), 1
random grou (s of").as_deref(), Some("Lady of the Plague Quarter"));
        let pill = "Jitaliz
Compou
Vi
All monsters mutat
into random Q p";
        assert_eq!(named("potion", &["Compound Revitalizing Pill", "Compound Leech Solution"], pill).as_deref(), Some("Compound Revitalizing Pill"));
        // not a card the picture finds likely
        assert_eq!(named("potion", &["Green Bile Solution"], pill), None);
        // a word many names share
        assert_eq!(named("protocol", &["Immunosuppressive Experiment"], "Experiment
+10% additional"), None);
    }
}
