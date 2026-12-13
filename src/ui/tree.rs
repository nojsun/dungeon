//! The illustrated family tree: couples joined by a heart, branches down to their children,
//! and a little pixel portrait for everyone. Full screen, dragged to pan, tap a card for details.

use super::*;
use crate::game::{TreeLink, TreeNode};
use crate::state::Fate;

#[derive(Default)]
pub struct TreeState {
    pub(super) pan: Vec2,
    pub(super) fresh: bool,
    open: bool,
    /// (row, item, spouse?)
    sel: Option<(usize, usize, bool)>,
}

const LEAF: Color = Color::new(0.36, 0.55, 0.22, 1.0);
const HEART: Color = Color::new(0.82, 0.20, 0.20, 1.0);
const BRANCH: Color = Color::new(0.42, 0.25, 0.14, 1.0);

const SKINS: [Color; 5] = [
    Color::new(0.96, 0.80, 0.66, 1.0),
    Color::new(0.91, 0.72, 0.56, 1.0),
    Color::new(0.82, 0.62, 0.45, 1.0),
    Color::new(0.68, 0.48, 0.33, 1.0),
    Color::new(0.98, 0.85, 0.74, 1.0),
];
const HAIRS: [Color; 6] = [
    Color::new(0.93, 0.80, 0.45, 1.0),
    Color::new(0.55, 0.35, 0.18, 1.0),
    Color::new(0.30, 0.18, 0.10, 1.0),
    Color::new(0.75, 0.33, 0.15, 1.0),
    Color::new(0.14, 0.10, 0.09, 1.0),
    Color::new(0.72, 0.55, 0.30, 1.0),
];
const SHIRTS: [Color; 7] = [
    Color::new(0.30, 0.45, 0.70, 1.0),
    Color::new(0.55, 0.30, 0.55, 1.0),
    Color::new(0.35, 0.58, 0.40, 1.0),
    Color::new(0.70, 0.35, 0.28, 1.0),
    Color::new(0.80, 0.62, 0.30, 1.0),
    Color::new(0.30, 0.55, 0.60, 1.0),
    Color::new(0.45, 0.40, 0.35, 1.0),
];
const RINGS: [Color; 7] = [
    Color::new(0.27, 0.45, 0.66, 1.0),
    Color::new(0.46, 0.66, 0.30, 1.0),
    Color::new(0.58, 0.36, 0.66, 1.0),
    Color::new(0.80, 0.42, 0.30, 1.0),
    Color::new(0.30, 0.62, 0.62, 1.0),
    Color::new(0.75, 0.62, 0.25, 1.0),
    Color::new(0.70, 0.35, 0.50, 1.0),
];

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, 1.0)
}

/// Draw a small bitmap glyph ('#' = filled) with cell size `k`.
fn glyph(rows: &[&str], x: f32, y: f32, k: f32, col: Color) {
    for (j, row) in rows.iter().enumerate() {
        for (i, ch) in row.bytes().enumerate() {
            if ch == b'#' {
                draw_rectangle(x + i as f32 * k, y + j as f32 * k, k, k, col);
            }
        }
    }
}

const HEART_G: [&str; 6] = [".##.##.", "#######", "#######", ".#####.", "..###..", "...#..."];
const LEAVES_G: [&str; 3] = ["##...##", ".##.##.", "...#..."];
const TOMB_G: [&str; 5] = [".###.", "#####", "##.##", "#####", "#####"];
const SKULL_G: [&str; 5] = [".###.", "#.#.#", "#####", ".###.", ".#.#."];

/// A 16x16 pixel portrait inside a coloured ring, generated from the person's seed.
fn portrait(x: f32, y: f32, k: f32, n: &TreeNode, ring: Color) {
    let s = n.seed;
    let skin = SKINS[(s % 5) as usize];
    let skin_lo = mix(skin, Color::new(0.45, 0.25, 0.18, 1.0), 0.3);
    let base_hair = HAIRS[((s >> 8) % 6) as usize];
    let grey = Color::new(0.82, 0.80, 0.78, 1.0);
    let hair = if n.age >= 58 { grey } else if n.age >= 45 { mix(base_hair, grey, 0.5) } else { base_hair };
    let shirt = SHIRTS[((s >> 16) % 7) as usize];
    let style = (s >> 24) % 4;
    let long = if n.female { style != 3 } else { style == 3 && n.age < 40 };
    let bald = !n.female && n.age >= 50 && style == 0;
    let beard = !n.female && n.age >= 20 && (s >> 28) % 3 == 0;
    let bg = mix(ring, Color::new(0.98, 0.94, 0.84, 1.0), 0.78);
    for j in 0..16 {
        let mut run: Option<(usize, Color)> = None;
        for i in 0..=16 {
            let c = if i == 16 {
                None
            } else {
                let dx = i as f32 + 0.5 - 8.0;
                let dy = j as f32 + 0.5 - 8.0;
                let r = (dx * dx + dy * dy).sqrt();
                if r > 8.0 {
                    None
                } else if r > 6.9 {
                    Some(ring)
                } else {
                    let head = (dx / 3.3).powi(2) + ((dy + 1.6) / 3.9).powi(2) <= 1.0;
                    let crown = (dx / 3.9).powi(2) + ((dy + 1.9) / 4.3).powi(2) <= 1.0;
                    let mane = (dx / 4.5).powi(2) + ((dy + 0.3) / 5.4).powi(2) <= 1.0;
                    let mut c = bg;
                    if j >= 12 && dx.abs() < 3.6 + (j as f32 - 12.0) * 0.9 {
                        c = if j == 12 && dx.abs() < 1.0 { skin_lo } else { shirt };
                    }
                    if (10..12).contains(&j) && dx.abs() < 1.2 {
                        c = skin_lo;
                    }
                    if long && mane && !head && j <= 12 && (j <= 7 || dx.abs() > 2.2) {
                        c = hair;
                    }
                    if crown && !head && j <= 7 && !bald {
                        c = hair;
                    }
                    if head {
                        c = skin;
                        let top = if bald { j <= 2 } else { j <= 3 || (j == 4 && dx.abs() > 1.5) };
                        if top && !bald {
                            c = hair;
                        }
                        if bald && (j == 5 || j == 6) && dx.abs() > 2.4 {
                            c = hair;
                        }
                        if beard && j >= 9 {
                            c = hair;
                        }
                        if j == 6 && (i == 6 || i == 9) {
                            c = if n.dead { INK_DIM } else { OUTLINE };
                        }
                        if j == 9 && (7..=8).contains(&i) && !beard {
                            c = skin_lo;
                        }
                    }
                    Some(c)
                }
            };
            let c = c.map(|c| {
                if n.dead {
                    let l = c.r * 0.3 + c.g * 0.55 + c.b * 0.15;
                    mix(c, Color::new(l, l, l * 0.95, 1.0), 0.55)
                } else {
                    c
                }
            });
            // merge horizontal runs of one colour into one rectangle
            match (run, c) {
                (Some((st, rc)), Some(c)) if rc == c => {
                    let _ = st;
                }
                (prev, cur) => {
                    if let Some((st, rc)) = prev {
                        draw_rectangle(x + st as f32 * k, y + j as f32 * k, (i - st) as f32 * k, k, rc);
                    }
                    run = cur.map(|c| (i, c));
                }
            }
        }
    }
}

struct Placed {
    rect: Rect,
    row: usize,
    item: usize,
    spouse: bool,
}

struct Geo {
    cw: f32,
    ch: f32,
    k: f32,
    gap: f32,
    couple: f32,
    vgap: f32,
}

impl Ui {
    pub(super) fn tree_view(&mut self, g: &Game, l: &Layout, m: Vec2) {
        let u = l.u;
        let t = px(u);
        let (sw, sh) = (screen_width(), screen_height());
        let mg = (6.0 * u).round();
        let board = Rect::new(mg, mg, sw - mg * 2.0, sh - mg * 2.0);
        page(board, u);
        let p = page_inner(board, u);
        let pad = 7.0 * u;
        let rows = g.family_tree();

        // card geometry from the portrait's pixel size
        let k = (2.6 * u).round().max(2.0);
        let d = 16.0 * k;
        let geo = Geo { cw: (d + 14.0 * u).max(70.0 * u), ch: d + 44.0 * u, k, gap: 8.0 * u, couple: 18.0 * u, vgap: 46.0 * u };

        // lay rows out in tree space: each row centred under its parents' heart
        let mut placed: Vec<Placed> = vec![];
        let mut anchors: Vec<(f32, f32, bool)> = vec![]; // heart x, card y, couple?
        let mut drops: Vec<Vec<f32>> = vec![];
        let mut cx = 0.0;
        for (ri, row) in rows.iter().enumerate() {
            let y = ri as f32 * (geo.ch + geo.vgap);
            let widths: Vec<f32> = row.people.iter().map(|(_, sp)| if sp.is_some() { geo.cw * 2.0 + geo.couple } else { geo.cw }).collect();
            let total: f32 = widths.iter().sum::<f32>() + geo.gap * (widths.len().saturating_sub(1)) as f32;
            let mut x = cx - total / 2.0;
            let mut row_drops = vec![];
            let mut anchor = (cx, y, false);
            for (ii, (_, sp)) in row.people.iter().enumerate() {
                placed.push(Placed { rect: Rect::new(x, y, geo.cw, geo.ch), row: ri, item: ii, spouse: false });
                row_drops.push(x + geo.cw / 2.0);
                if sp.is_some() {
                    placed.push(Placed { rect: Rect::new(x + geo.cw + geo.couple, y, geo.cw, geo.ch), row: ri, item: ii, spouse: true });
                }
                if row.head == Some(ii) {
                    anchor = if sp.is_some() { (x + geo.cw + geo.couple / 2.0, y, true) } else { (x + geo.cw / 2.0, y, false) };
                }
                x += widths[ii] + geo.gap;
            }
            cx = anchor.0;
            anchors.push(anchor);
            drops.push(row_drops);
        }
        let (mut minx, mut maxx) = (f32::MAX, f32::MIN);
        for pl in &placed {
            minx = minx.min(pl.rect.x);
            maxx = maxx.max(pl.rect.x + pl.rect.w);
        }
        let height = rows.len() as f32 * (geo.ch + geo.vgap) - geo.vgap;

        // header: tabs, then the family's name
        let (ty, th) = self.overlay_tabs(g, p, u);
        let hs = Self::size(u, 12.0);
        let title = tr!("The {} family, generation {}", "La familia {}, generación {}", g.world.family, g.world.generation);
        let head_bottom = ty + th + pad * 0.6 + hs as f32 * 1.3;
        let area = Rect::new(p.x, head_bottom, p.w, p.y + p.h - head_bottom);

        // pan: start on the living generation, then follow drags and the wheel
        if !self.tree.open || self.tree.fresh {
            self.tree.open = true;
            self.tree.fresh = false;
            self.tree.sel = None;
            let focus = rows.iter().rposition(|r| r.people.iter().any(|(n, _)| n.you)).unwrap_or(rows.len().saturating_sub(1));
            let fx = anchors.get(focus).map(|a| a.0).unwrap_or(0.0);
            let fy = focus as f32 * (geo.ch + geo.vgap) + geo.ch / 2.0;
            self.tree.pan = vec2(area.w / 2.0 - fx, area.h * 0.45 - fy);
        }
        if is_mouse_button_down(MouseButton::Left) && self.dragged && self.press.map(|q| area.contains(q)).unwrap_or(false) {
            self.tree.pan += m - self.last_mouse;
        }
        self.tree.pan.y += mouse_wheel().1 * 0.5 * u;
        let margin = 16.0 * u;
        let clamp = |pan: f32, lo: f32, hi: f32, size: f32| {
            if hi - lo + margin * 2.0 <= size {
                size / 2.0 - (lo + hi) / 2.0
            } else {
                pan.clamp(size - hi - margin, -lo + margin)
            }
        };
        self.tree.pan.x = clamp(self.tree.pan.x, minx, maxx, area.w);
        self.tree.pan.y = clamp(self.tree.pan.y, 0.0, height, area.h);
        let o = vec2(area.x, area.y) + self.tree.pan;

        // branches
        for (ri, row) in rows.iter().enumerate() {
            if ri == 0 {
                continue;
            }
            let (ax, py, couple) = anchors[ri - 1];
            let y0 = o.y + py + if couple { geo.ch * 0.42 } else { geo.ch };
            let y1 = o.y + ri as f32 * (geo.ch + geo.vgap);
            let bar = y1 - geo.vgap * 0.45;
            let ax = o.x + ax;
            match &row.link {
                TreeLink::Relative(label) => {
                    // dashed: a relative stepped in
                    let to = o.x + drops[ri][row.head.unwrap_or(0)];
                    let mut yy = y0;
                    while yy < bar {
                        draw_rectangle(ax - t / 2.0, yy, t, (t * 2.0).min(bar - yy), BRANCH);
                        yy += t * 4.0;
                    }
                    let (a, b) = (ax.min(to), ax.max(to));
                    let mut xx = a;
                    while xx < b {
                        draw_rectangle(xx, bar - t / 2.0, (t * 2.0).min(b - xx), t, BRANCH);
                        xx += t * 4.0;
                    }
                    let mut yy = bar;
                    while yy < y1 {
                        draw_rectangle(to - t / 2.0, yy, t, (t * 2.0).min(y1 - yy), BRANCH);
                        yy += t * 4.0;
                    }
                    let ls = Self::size(u, 9.0);
                    let lw = self.width(label, ls, true) + pad;
                    let lr = Rect::new(ax - lw / 2.0, bar - ls as f32 * 1.6, lw, ls as f32 * 1.3);
                    draw_rectangle(lr.x - t / 2.0, lr.y - t / 2.0, lr.w + t, lr.h + t, BRANCH);
                    draw_rectangle(lr.x, lr.y, lr.w, lr.h, CREAM);
                    self.text(label, lr.x + pad / 2.0, lr.y + lr.h * 0.8, ls, INK, true);
                }
                _ => {
                    draw_rectangle(ax - t / 2.0, y0, t, bar - y0, BRANCH);
                    let xs = &drops[ri];
                    let a = xs.iter().fold(ax, |m, x| m.min(o.x + x));
                    let b = xs.iter().fold(ax, |m, x| m.max(o.x + x));
                    draw_rectangle(a - t / 2.0, bar - t / 2.0, b - a + t, t, BRANCH);
                    for x in xs {
                        draw_rectangle(o.x + x - t / 2.0, bar, t, y1 - bar, BRANCH);
                    }
                    let lk = (t * 0.75).round().max(1.0);
                    glyph(&LEAVES_G, ax - lk * 3.5, bar - lk * 3.0, lk, LEAF);
                }
            }
        }

        // couples: a line and a heart between the cards
        for (ri, row) in rows.iter().enumerate() {
            for (ii, (n, sp)) in row.people.iter().enumerate() {
                if sp.is_none() {
                    continue;
                }
                let x = o.x + drops[ri][ii] + geo.cw / 2.0;
                let y = o.y + ri as f32 * (geo.ch + geo.vgap) + geo.ch * 0.42;
                draw_rectangle(x, y - t / 2.0, geo.couple, t, BRANCH);
                let hk = (t * 0.75).round().max(1.0);
                let col = if n.dead { mix(HEART, PARCH, 0.4) } else { HEART };
                glyph(&HEART_G, x + geo.couple / 2.0 - hk * 3.5, y - hk * 3.0, hk, col);
            }
        }

        // cards
        let mut tapped_card = false;
        for pl in &placed {
            let r = Rect::new(o.x + pl.rect.x, o.y + pl.rect.y, pl.rect.w, pl.rect.h);
            if r.x > sw || r.x + r.w < 0.0 || r.y > sh || r.y + r.h < 0.0 {
                continue;
            }
            let (n, sp) = &rows[pl.row].people[pl.item];
            let node = if pl.spouse { sp.as_ref().unwrap() } else { n };
            let selected = self.tree.sel == Some((pl.row, pl.item, pl.spouse));
            self.tree_card(r, node, &geo, u, selected);
            if area.contains(m) && self.clicked(r) {
                self.tree.sel = if selected { None } else { Some((pl.row, pl.item, pl.spouse)) };
                tapped_card = true;
            }
        }
        if !tapped_card && self.clicked(area) {
            self.tree.sel = None;
        }

        // cover what scrolled under the header and frame
        draw_rectangle(p.x, p.y, p.w, area.y - p.y, PARCH);
        draw_rectangle(p.x, area.y - t, p.w, t * 0.5, PARCH_EDGE);
        frame(board, u);
        self.overlay_tabs(g, p, u);
        self.text(&title, p.x + pad, ty + th + pad * 0.6 + hs as f32, hs, INK, true);

        // details of the tapped person
        if let Some((ri, ii, spouse)) = self.tree.sel {
            if let Some((n, sp)) = rows.get(ri).and_then(|r| r.people.get(ii)) {
                let node = if spouse { sp.as_ref().unwrap_or(n) } else { n };
                let ns = Self::size(u, 11.0);
                let lines = self.wrap(&node.detail, ns, area.w - pad * 3.0, false);
                let bh = lines.len() as f32 * ns as f32 * 1.25 + pad * 1.6;
                let br = Rect::new(area.x + pad * 0.5, area.y + area.h - bh - pad * 0.5, area.w - pad, bh);
                draw_rectangle(br.x - t, br.y - t, br.w + t * 2.0, br.h + t * 2.0, OUTLINE);
                draw_rectangle(br.x, br.y, br.w, br.h, CREAM);
                draw_rectangle(br.x, br.y, t, br.h, STEEL);
                let mut yy = br.y + pad * 0.6 + ns as f32;
                for line in lines {
                    self.text(&line, br.x + pad, yy, ns, INK, false);
                    yy += ns as f32 * 1.25;
                }
            }
        }
    }

    fn tree_card(&self, r: Rect, n: &TreeNode, geo: &Geo, u: f32, selected: bool) {
        let t = px(u);
        let ring = if n.you { GOLD } else { RINGS[((n.seed >> 33) % 7) as usize] };
        let fill = if n.you {
            Color::new(1.0, 0.95, 0.80, 1.0)
        } else if n.dead {
            Color::new(0.86, 0.80, 0.70, 1.0)
        } else {
            Color::new(0.98, 0.93, 0.82, 1.0)
        };
        draw_rectangle(r.x + t, r.y + t, r.w, r.h, Color::new(0.30, 0.18, 0.10, 0.35));
        let edge = if selected { STEEL } else if n.you { Color::new(0.75, 0.52, 0.12, 1.0) } else { PARCH_EDGE };
        draw_rectangle(r.x - t / 2.0, r.y - t / 2.0, r.w + t, r.h + t, edge);
        if n.you || selected {
            draw_rectangle(r.x, r.y, r.w, r.h, edge);
            draw_rectangle(r.x + t / 2.0, r.y + t / 2.0, r.w - t, r.h - t, fill);
        } else {
            draw_rectangle(r.x, r.y, r.w, r.h, fill);
        }
        // nicked corners
        for (cx, cy) in [(r.x - t / 2.0, r.y - t / 2.0), (r.x + r.w - t / 2.0, r.y - t / 2.0), (r.x - t / 2.0, r.y + r.h - t / 2.0), (r.x + r.w - t / 2.0, r.y + r.h - t / 2.0)] {
            draw_rectangle(cx, cy, t, t, PARCH);
        }
        let d = 16.0 * geo.k;
        let px0 = (r.x + (r.w - d) / 2.0).round();
        let py0 = (r.y + 5.0 * u).round();
        portrait(px0, py0, geo.k, n, ring);
        let ns = Self::size(u, 10.0);
        let ss = Self::size(u, 8.0);
        let mut name = n.name.clone();
        while self.width(&name, ns, true) > r.w - 4.0 * u && name.len() > 3 {
            name.pop();
        }
        let ny = py0 + d + 4.0 * u + ns as f32 * 0.9;
        let w = self.width(&name, ns, true);
        self.text(&name, r.x + (r.w - w) / 2.0, ny, ns, INK, true);
        let role = &n.role;
        let w = self.width(role, ss, false);
        self.text(role, r.x + (r.w - w) / 2.0, ny + ss as f32 * 1.25, ss, if n.you { Color::new(0.6, 0.35, 0.05, 1.0) } else { INK_DIM }, n.you);
        if !n.note.is_empty() {
            let w = self.width(&n.note, ss, false);
            let col = if n.dead { Color::new(0.50, 0.20, 0.15, 1.0) } else { INK_DIM };
            self.text(&n.note, r.x + (r.w - w) / 2.0, ny + ss as f32 * 2.45, ss, col, false);
        }
        // fate badge for the dead
        if let Some(f) = n.fate {
            let bk = (u * 1.2).round().max(1.0);
            let (g, col) = match f {
                Fate::Departed | Fate::Buried | Fate::Freed => (&TOMB_G, Color::new(0.50, 0.50, 0.52, 1.0)),
                Fate::Resting | Fate::Looted => (&SKULL_G, Color::new(0.80, 0.76, 0.66, 1.0)),
                Fate::Sporebound => (&SKULL_G, Color::new(0.40, 0.70, 0.35, 1.0)),
                Fate::Hollowed => (&SKULL_G, Color::new(0.55, 0.35, 0.70, 1.0)),
            };
            let bx = r.x + 3.0 * u;
            let by = r.y + r.h - bk * 5.0 - 3.0 * u;
            draw_rectangle(bx - bk, by - bk, bk * 7.0, bk * 7.0, OUTLINE);
            glyph(g, bx, by, bk, col);
        }
    }
}

/// The wooden frame of `page` without the parchment, drawn over content that scrolled under it.
fn frame(r: Rect, u: f32) {
    let t = px(u);
    let b = t * 3.0;
    let (sw, sh) = (screen_width(), screen_height());
    // outside the board
    draw_rectangle(0.0, 0.0, sw, r.y - t, BACKDROP);
    draw_rectangle(0.0, r.y + r.h + t, sw, sh, BACKDROP);
    draw_rectangle(0.0, 0.0, r.x - t, sh, BACKDROP);
    draw_rectangle(r.x + r.w + t, 0.0, sw, sh, BACKDROP);
    // outline and wood
    for (x, y, w, h) in [(r.x - t, r.y - t, r.w + 2.0 * t, t + b), (r.x - t, r.y + r.h - b, r.w + 2.0 * t, b + t), (r.x - t, r.y - t, t + b, r.h + 2.0 * t), (r.x + r.w - b, r.y - t, b + t, r.h + 2.0 * t)] {
        draw_rectangle(x, y, w, h, OUTLINE);
    }
    draw_rectangle(r.x, r.y, r.w, b, WOOD);
    draw_rectangle(r.x, r.y + r.h - b, r.w, b, WOOD);
    draw_rectangle(r.x, r.y, b, r.h, WOOD);
    draw_rectangle(r.x + r.w - b, r.y, b, r.h, WOOD);
    draw_rectangle(r.x, r.y, r.w, t * 0.5, WOOD_HI);
    let mut x = r.x + b * 3.0;
    while x < r.x + r.w - b {
        draw_rectangle(x, r.y, t * 0.5, b, WOOD_LO);
        draw_rectangle(x, r.y + r.h - b, t * 0.5, b, WOOD_LO);
        x += b * 5.0;
    }
    let inner = Rect::new(r.x + b, r.y + b, r.w - b * 2.0, r.h - b * 2.0);
    draw_rectangle(inner.x - t * 0.5, inner.y - t * 0.5, inner.w + t, t * 0.5, OUTLINE);
    draw_rectangle(inner.x - t * 0.5, inner.y + inner.h, inner.w + t, t * 0.5, OUTLINE);
    draw_rectangle(inner.x - t * 0.5, inner.y - t * 0.5, t * 0.5, inner.h + t, OUTLINE);
    draw_rectangle(inner.x + inner.w, inner.y - t * 0.5, t * 0.5, inner.h + t, OUTLINE);
    let c = b * 1.6;
    for (cx, cy) in [(r.x - t, r.y - t), (r.x + r.w + t - c, r.y - t), (r.x - t, r.y + r.h + t - c), (r.x + r.w + t - c, r.y + r.h + t - c)] {
        draw_rectangle(cx, cy, c, c, STEEL_LO);
        draw_rectangle(cx + t * 0.5, cy + t * 0.5, c - t, c - t, STEEL);
        draw_rectangle(cx + c * 0.5 - t * 0.5, cy + c * 0.5 - t * 0.5, t, t, STEEL_LO);
    }
}
