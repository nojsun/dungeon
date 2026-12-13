//! Immediate-mode UI: HUD, the choice card, and list overlays (pack, market, estate, family).
//! Everything is a big tappable rectangle, so it works the same with touch, mouse or keys 1-5.

use crate::data::biome_of_depth;
use crate::data::BIOMES;
use crate::game::*;
use crate::state::{HUNGER_MAX, PACK_SIZE};
use crate::tr;
use macroquad::prelude::*;

mod map;
mod rename;
mod tree;

pub struct Layout {
    pub view: Rect,
    pub panel: Rect,
    /// Size of one art pixel in screen pixels (the pixel filter).
    pub px: f32,
    pub u: f32,
}

pub fn layout() -> Layout {
    let (w, h) = (screen_width(), screen_height());
    let landscape = w > h * 1.1;
    // phones in portrait get slightly larger text: the card has the room
    let u = (w.min(h) / if landscape { 360.0 } else { 320.0 }).max(1.0);
    let (view, panel) = if landscape {
        // max then min (not clamp): on short wide windows 300u can exceed 60% of the width
        let pw = (w * 0.42).max(300.0 * u).min(w * 0.6);
        (Rect::new(0.0, 0.0, w - pw, h), Rect::new(w - pw, 0.0, pw, h))
    } else {
        let vh = (h * 0.40).round();
        (Rect::new(0.0, 0.0, w, vh), Rect::new(0.0, vh, w, h - vh))
    };
    let m = (6.0 * u).round();
    let panel = Rect::new(panel.x + m, panel.y + m, panel.w - 2.0 * m, panel.h - 2.0 * m);
    let px = (view.h / 160.0).round().max(2.0);
    Layout { view, panel, px, u }
}

enum UiAction {
    Choose(usize),
    Row(RowAct),
    Overlay(Overlay),
    Leave,
    Text(String),
    RenameRandom,
    RenameSave,
}

pub struct Ui {
    font: Font,
    bold: Font,
    press: Option<Vec2>,
    dragged: bool,
    last_mouse: Vec2,
    scroll: f32,
    last_card: u64,
    card_time: f32,
    actions: Vec<UiAction>,
    tree: tree::TreeState,
    icons: Vec<Texture2D>,
    /// The map was just opened: centre it on the hero.
    map_fresh: bool,
}

/// Side of an inventory slot: the 16px icon at a whole-number scale plus a frame.
fn icon_slot(u: f32) -> f32 {
    16.0 * (1.5 * u).round().max(2.0) + px(u) * 2.0
}

fn intent_icon(k: crate::data::AtkKind) -> (&'static [&'static str; 7], Color) {
    use crate::data::AtkKind::*;
    const HEAVY: [&str; 7] = ["..###..", "..###..", "..###..", "#######", ".#####.", "..###..", "...#..."];
    const SWIFT: [&str; 7] = ["...###.", "..###..", ".###...", "#######", "...###.", "..###..", ".##...."];
    const FEINT: [&str; 7] = [".#####.", "#######", "##.#.##", "#######", "#######", ".##.##.", "..#.#.."];
    const GRAB: [&str; 7] = [".#.#.#.", ".#.#.#.", "##.#.#.", "#######", "#######", ".#####.", "..###.."];
    const HEX: [&str; 7] = [".......", "..###..", ".#...#.", "#..#..#", ".#...#.", "..###..", "......."];
    match k {
        Heavy => (&HEAVY, Color::new(0.95, 0.35, 0.25, 1.0)),
        Swift => (&SWIFT, Color::new(1.0, 0.85, 0.30, 1.0)),
        Feint => (&FEINT, Color::new(0.50, 0.75, 1.0, 1.0)),
        Grab => (&GRAB, Color::new(0.50, 0.88, 0.40, 1.0)),
        Hex => (&HEX, Color::new(0.78, 0.50, 1.0, 1.0)),
    }
}

// Medieval pixel-art palette: parchment pages, dark wooden frames, blue steel fittings.
pub const BACKDROP: Color = Color::new(0.24, 0.16, 0.30, 1.0);
const PARCH: Color = Color::new(0.84, 0.66, 0.45, 1.0);
const PARCH_DARK: Color = Color::new(0.74, 0.56, 0.37, 1.0);
const PARCH_EDGE: Color = Color::new(0.62, 0.45, 0.28, 1.0);
const WOOD: Color = Color::new(0.38, 0.21, 0.14, 1.0);
const WOOD_HI: Color = Color::new(0.52, 0.31, 0.20, 1.0);
const WOOD_LO: Color = Color::new(0.24, 0.12, 0.08, 1.0);
const OUTLINE: Color = Color::new(0.12, 0.06, 0.05, 1.0);
const STEEL: Color = Color::new(0.27, 0.45, 0.66, 1.0);
const STEEL_LO: Color = Color::new(0.14, 0.24, 0.40, 1.0);
const INK: Color = Color::new(0.25, 0.14, 0.09, 1.0);
const INK_DIM: Color = Color::new(0.45, 0.32, 0.22, 1.0);
const CREAM: Color = Color::new(0.98, 0.90, 0.74, 1.0);
const DISABLED: Color = Color::new(0.40, 0.33, 0.30, 1.0);
const GOLD: Color = Color::new(0.98, 0.78, 0.25, 1.0);

fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

fn px(u: f32) -> f32 {
    (2.0 * u).round().max(2.0)
}

/// A wooden frame around a parchment page, with steel corner fittings.
fn page(r: Rect, u: f32) {
    let t = px(u);
    let border = t * 3.0;
    draw_rectangle(r.x - t, r.y - t, r.w + 2.0 * t, r.h + 2.0 * t, OUTLINE);
    draw_rectangle(r.x, r.y, r.w, r.h, WOOD);
    // plank seams on the frame
    let mut x = r.x + border * 3.0;
    while x < r.x + r.w - border {
        draw_rectangle(x, r.y, t * 0.5, border, WOOD_LO);
        draw_rectangle(x, r.y + r.h - border, t * 0.5, border, WOOD_LO);
        x += border * 5.0;
    }
    draw_rectangle(r.x, r.y, r.w, t * 0.5, WOOD_HI);
    let inner = Rect::new(r.x + border, r.y + border, r.w - border * 2.0, r.h - border * 2.0);
    draw_rectangle(inner.x - t * 0.5, inner.y - t * 0.5, inner.w + t, inner.h + t, OUTLINE);
    draw_rectangle(inner.x, inner.y, inner.w, inner.h, PARCH);
    draw_rectangle(inner.x, inner.y + inner.h - t, inner.w, t, PARCH_EDGE);
    draw_rectangle(inner.x + inner.w - t, inner.y, t, inner.h, PARCH_EDGE);
    draw_rectangle(inner.x, inner.y, inner.w, t * 0.5, PARCH_DARK);
    // steel corner brackets
    let c = border * 1.6;
    for (cx, cy) in [(r.x - t, r.y - t), (r.x + r.w + t - c, r.y - t), (r.x - t, r.y + r.h + t - c), (r.x + r.w + t - c, r.y + r.h + t - c)] {
        draw_rectangle(cx, cy, c, c, STEEL_LO);
        draw_rectangle(cx + t * 0.5, cy + t * 0.5, c - t, c - t, STEEL);
        draw_rectangle(cx + c * 0.5 - t * 0.5, cy + c * 0.5 - t * 0.5, t, t, STEEL_LO);
    }
}

fn page_inner(r: Rect, u: f32) -> Rect {
    let b = px(u) * 3.0;
    Rect::new(r.x + b, r.y + b, r.w - 2.0 * b, r.h - 2.0 * b)
}

/// A wooden plank button with steel end caps.
fn plank(r: Rect, u: f32, state: u8) {
    // state: 0 normal, 1 hover, 2 disabled, 3 active tab
    let t = px(u);
    let (fill, hi, lo) = match state {
        1 => (WOOD_HI, Color::new(0.64, 0.40, 0.26, 1.0), WOOD),
        2 => (Color::new(0.30, 0.24, 0.22, 1.0), Color::new(0.36, 0.30, 0.27, 1.0), Color::new(0.22, 0.18, 0.17, 1.0)),
        3 => (PARCH_DARK, PARCH, PARCH_EDGE),
        _ => (WOOD, WOOD_HI, WOOD_LO),
    };
    draw_rectangle(r.x - t * 0.5, r.y - t * 0.5, r.w + t, r.h + t, OUTLINE);
    draw_rectangle(r.x, r.y, r.w, r.h, fill);
    draw_rectangle(r.x, r.y, r.w, t, hi);
    draw_rectangle(r.x, r.y + r.h - t, r.w, t, lo);
    let cap = (t * 2.5).min(r.w * 0.1);
    for x in [r.x, r.x + r.w - cap] {
        draw_rectangle(x, r.y, cap, r.h, if state == 2 { DISABLED } else { STEEL_LO });
        draw_rectangle(x + t * 0.5, r.y + t * 0.5, cap - t, r.h - t, if state == 2 { DISABLED } else { STEEL });
        draw_rectangle(x + cap * 0.5 - t * 0.5, r.y + r.h * 0.5 - t * 0.5, t, t, STEEL_LO);
    }
}

impl Ui {
    pub fn new() -> Self {
        let mut font = load_ttf_font_from_bytes(include_bytes!("../assets/fonts/PixelifySans-400.ttf")).expect("font");
        let mut bold = load_ttf_font_from_bytes(include_bytes!("../assets/fonts/PixelifySans-700.ttf")).expect("font");
        font.set_filter(FilterMode::Nearest);
        bold.set_filter(FilterMode::Nearest);
        Ui { font, bold, press: None, dragged: false, last_mouse: Vec2::ZERO, scroll: 0.0, last_card: u64::MAX, card_time: 0.0, actions: vec![], tree: Default::default(), icons: crate::icons::textures(), map_fresh: false }
    }

    fn size(u: f32, base: f32) -> u16 {
        ((base * u / 2.0).round() * 2.0).max(10.0) as u16
    }

    fn text(&self, s: &str, x: f32, y: f32, size: u16, col: Color, bold: bool) {
        let f = if bold { &self.bold } else { &self.font };
        draw_text_ex(s, x.round(), y.round(), TextParams { font: Some(f), font_size: size, color: col, ..Default::default() });
    }

    fn width(&self, s: &str, size: u16, bold: bool) -> f32 {
        let f = if bold { &self.bold } else { &self.font };
        measure_text(s, Some(f), size, 1.0).width
    }

    fn wrap(&self, text: &str, size: u16, max_w: f32, bold: bool) -> Vec<String> {
        let mut out = vec![];
        for para in text.split('\n') {
            if para.is_empty() {
                out.push(String::new());
                continue;
            }
            let mut line = String::new();
            for word in para.split(' ') {
                let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if self.width(&trial, size, bold) > max_w && !line.is_empty() {
                    out.push(std::mem::take(&mut line));
                    line = word.to_string();
                } else {
                    line = trial;
                }
            }
            out.push(line);
        }
        out
    }

    /// Light text with a dark drop shadow, for wood and the 3D view.
    fn text_sh(&self, s: &str, x: f32, y: f32, size: u16, col: Color, bold: bool, u: f32) {
        let o = (u).round().max(1.0);
        self.text(s, x + o, y + o, size, with_alpha(OUTLINE, col.a), bold);
        self.text(s, x, y, size, col, bold);
    }

    /// True when a tap/click both started and ended inside `r`.
    fn clicked(&self, r: Rect) -> bool {
        is_mouse_button_released(MouseButton::Left) && !self.dragged && r.contains(mouse_position().into()) && self.press.map(|p| r.contains(p)).unwrap_or(false)
    }

    fn hover(&self, r: Rect) -> bool {
        r.contains(mouse_position().into())
    }

    fn button(&mut self, r: Rect, label: &str, size: u16, enabled: bool, u: f32) -> bool {
        let state = if !enabled { 2 } else if self.hover(r) { 1 } else { 0 };
        plank(r, u, state);
        let w = self.width(label, size, true);
        self.text_sh(label, r.x + (r.w - w) / 2.0, r.y + r.h / 2.0 + size as f32 * 0.35, size, if enabled { CREAM } else { Color::new(0.65, 0.6, 0.55, 1.0) }, true, u);
        enabled && self.clicked(r)
    }

    pub fn update(&mut self, g: &mut Game, l: &Layout, dt: f32) {
        // pointer bookkeeping (touch is delivered as mouse)
        let m: Vec2 = mouse_position().into();
        if is_mouse_button_pressed(MouseButton::Left) {
            self.press = Some(m);
            self.dragged = false;
        }
        if is_mouse_button_down(MouseButton::Left) {
            if let Some(p) = self.press {
                if p.distance(m) > 10.0 * l.u {
                    self.dragged = true;
                }
            }
        }
        if g.card_id != self.last_card {
            self.last_card = g.card_id;
            self.card_time = 0.0;
        }
        self.card_time += dt;

        self.hud(g, l);
        if g.overlay == Overlay::None {
            self.intent_badge(g, l);
        }
        if g.overlay == Overlay::None {
            self.card(g, l);
        } else {
            // lists get the whole screen under the HUD in portrait, so more options show at once
            let landscape = screen_width() > screen_height() * 1.1;
            if !landscape && !matches!(g.overlay, Overlay::Look | Overlay::Tree) {
                let bar = Self::size(l.u, 12.0) as f32 * 2.4 + 6.0 * l.u * 2.5;
                let mg = (6.0 * l.u).round();
                let full = Layout { view: l.view, panel: Rect::new(mg, bar + mg, screen_width() - 2.0 * mg, screen_height() - bar - 2.0 * mg), px: l.px, u: l.u };
                self.overlay(g, &full, m);
            } else {
                self.overlay(g, l, m);
            }
        }
        let full_page = g.overlay != Overlay::None && !matches!(g.overlay, Overlay::Look) && screen_width() <= screen_height() * 1.1;
        if g.overlay != Overlay::Tree && !full_page {
            self.sound_button(l);
        }
        self.last_mouse = m;
        if is_mouse_button_released(MouseButton::Left) {
            self.press = None;
        }
        let typing = g.overlay == Overlay::Rename;
        if !typing {
            // macroquad keeps typed characters queued until read: drop them outside the name page
            while get_char_pressed().is_some() {}
        }
        if is_key_pressed(KeyCode::M) && !typing {
            crate::audio::cycle_mode();
        }

        // keyboard
        if g.overlay == Overlay::None {
            for (i, k) in [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5].iter().enumerate() {
                if is_key_pressed(*k) {
                    self.actions.push(UiAction::Choose(i));
                }
            }
        } else if is_key_pressed(KeyCode::Escape) {
            self.actions.push(UiAction::Overlay(Overlay::None));
        }
        if is_key_pressed(KeyCode::N) && !typing && g.hero.is_some() && g.combat.is_none() {
            self.actions.push(UiAction::Overlay(if g.overlay == Overlay::Map { Overlay::None } else { Overlay::Map }));
        }
        if is_key_pressed(KeyCode::P) && !typing && g.hero.is_some() && g.combat.is_none() {
            self.actions.push(UiAction::Overlay(if g.overlay == Overlay::Party { Overlay::None } else { Overlay::Party }));
        }
        if is_key_pressed(KeyCode::I) && !typing && g.hero.is_some() && g.combat.is_none() {
            self.actions.push(UiAction::Overlay(if g.overlay == Overlay::Pack { Overlay::None } else { Overlay::Pack }));
        }

        for a in std::mem::take(&mut self.actions) {
            match a {
                UiAction::Choose(i) => g.choose(i),
                UiAction::Row(r) => {
                    crate::audio::play(crate::audio::Sfx::Tap);
                    g.row_act(r)
                }
                UiAction::Overlay(Overlay::None) if g.overlay == Overlay::Rename => {
                    // closing the name page goes back to where it was opened from
                    crate::audio::play(crate::audio::Sfx::Tap);
                    g.rename_cancel();
                    g.notice.clear();
                }
                UiAction::Overlay(o) => {
                    crate::audio::play(crate::audio::Sfx::Tap);
                    if o == Overlay::Tree {
                        self.tree.fresh = true;
                    }
                    if o == Overlay::Map {
                        self.map_fresh = true;
                    }
                    if o == Overlay::Party {
                        g.refresh_kin();
                    }
                    if o == Overlay::Look {
                        g.open_creator();
                    } else if g.card.scene.kind == SceneKind::Home && g.card.scene.count == 1 {
                        // leaving the mirror: back to the whole room
                        g.card.scene = g.home_scene();
                    }
                    g.overlay = o;
                    g.notice.clear();
                    self.scroll = 0.0;
                }
                UiAction::Leave => g.leave_prompt(),
                UiAction::Text(t) => {
                    g.rename_text = t.chars().take(crate::naming::NAME_MAX).collect();
                    g.notice.clear();
                }
                UiAction::RenameRandom => {
                    crate::audio::play(crate::audio::Sfx::Tap);
                    g.rename_random();
                }
                UiAction::RenameSave => {
                    crate::audio::play(crate::audio::Sfx::Tap);
                    g.rename_commit();
                }
            }
        }
    }

    /// What the foe is about to do, as an icon and a name under it in the view.
    fn intent_badge(&self, g: &Game, l: &Layout) {
        let Some(c) = &g.combat else { return };
        if c.shown.is_empty() {
            return;
        }
        let u = l.u;
        let t = px(u);
        let size = Self::size(u, 12.0);
        let label = if c.shown.len() == 1 {
            c.shown[0].short().to_uppercase()
        } else {
            format!("{} / {}?", c.shown[0].short(), c.shown[1].short())
        };
        let k = (u * 2.0).round().max(2.0);
        let icon_w = 7.0 * k * c.shown.len() as f32 + k * 2.0 * (c.shown.len() - 1) as f32;
        let w = icon_w + self.width(&label, size, true) + 18.0 * u;
        let h = (size as f32 * 2.4).max(7.0 * k + 10.0 * u);
        let r = Rect::new((l.view.x + (l.view.w - w) / 2.0).round(), (l.view.y + l.view.h - h - 8.0 * u).round(), w.round(), h.round());
        draw_rectangle(r.x - t, r.y - t, r.w + t * 2.0, r.h + t * 2.0, OUTLINE);
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.10, 0.06, 0.08, 0.88));
        let mut x = r.x + 6.0 * u;
        for kind in &c.shown {
            let (g_, col) = intent_icon(*kind);
            draw_rectangle(r.x, r.y, t, r.h, col);
            for (j, row) in g_.iter().enumerate() {
                for (i, ch) in row.bytes().enumerate() {
                    if ch == b'#' {
                        draw_rectangle(x + i as f32 * k, r.y + (r.h - 7.0 * k) / 2.0 + j as f32 * k, k, k, col);
                    }
                }
            }
            x += 9.0 * k;
        }
        let col = if c.shown.len() == 1 { intent_icon(c.shown[0]).1 } else { CREAM };
        self.text_sh(&label, x - k + 4.0 * u, r.y + r.h / 2.0 + size as f32 * 0.35, size, col, true, u);
    }

    /// A framed inventory slot with the item's pixel icon (and its upgrade level).
    fn item_slot(&self, r: Rect, it: crate::data::Item, u: f32) {
        let t = px(u) * 0.5;
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.42, 0.38, 0.55, 1.0));
        draw_rectangle(r.x + t, r.y + t, r.w - t * 2.0, r.h - t * 2.0, Color::new(0.20, 0.15, 0.24, 1.0));
        draw_rectangle(r.x + t, r.y + r.h - t * 2.0, r.w - t * 2.0, t, Color::new(0.14, 0.10, 0.17, 1.0));
        let k = ((r.w - t * 4.0) / 16.0).floor().max(1.0);
        let s = 16.0 * k;
        if let Some(tex) = self.icons.get(it.id as usize) {
            draw_texture_ex(tex, (r.x + (r.w - s) / 2.0).round(), (r.y + (r.h - s) / 2.0).round(), WHITE, DrawTextureParams { dest_size: Some(vec2(s, s)), ..Default::default() });
        }
        if it.lvl > 0 {
            let ls = Self::size(u, 9.0);
            let lbl = format!("+{}", it.lvl);
            let w = self.width(&lbl, ls, true);
            self.text_sh(&lbl, r.x + r.w - w - t * 2.0, r.y + r.h - t * 2.0, ls, GOLD, true, u);
        }
    }

    /// Speaker toggle in the corner of the view: music and effects, effects only, muted.
    fn sound_button(&mut self, l: &Layout) {
        let u = l.u;
        let t = px(u);
        let s = (22.0 * u).round();
        let r = Rect::new(l.view.x + 5.0 * u, l.view.y + l.view.h - s - 5.0 * u, s * 1.7, s);
        let state = if self.hover(r) { 1 } else { 0 };
        plank(r, u, state);
        let mode = crate::audio::mode();
        let k = (r.h / 11.0).round().max(1.0);
        let cx = (r.x + r.w * 0.5 - k * 2.5).round();
        let cy = (r.y + r.h * 0.5).round();
        // speaker: box and cone
        draw_rectangle(cx - k * 2.0, cy - k, k * 2.0, k * 2.0, CREAM);
        for i in 0..3 {
            let fi = i as f32;
            draw_rectangle(cx + fi * k, cy - k * (1.0 + fi), k, k * (2.0 + fi * 2.0), CREAM);
        }
        let wx = cx + k * 4.0;
        if mode == 2 {
            for i in 0..4 {
                let fi = i as f32;
                draw_rectangle(wx + fi * k, cy - k * 2.0 + fi * k, k, k, Color::new(0.85, 0.25, 0.2, 1.0));
                draw_rectangle(wx + fi * k, cy + k * 1.0 - fi * k, k, k, Color::new(0.85, 0.25, 0.2, 1.0));
            }
        } else {
            let waves = if mode == 0 { 2 } else { 1 };
            for w in 0..waves {
                let x = wx + w as f32 * k * 2.0;
                let hgt = k * (2.0 + w as f32 * 2.0);
                draw_rectangle(x, cy - hgt * 0.5, k, hgt, CREAM);
            }
        }
        let _ = t;
        if self.clicked(r) {
            crate::audio::cycle_mode();
            crate::audio::play(crate::audio::Sfx::Tap);
        }
    }

    fn hud(&mut self, g: &Game, l: &Layout) {
        let Some(h) = &g.hero else { return };
        if g.card.title.is_empty() {
            return;
        }
        let u = l.u;
        let t = px(u);
        let size = Self::size(u, 12.0);
        let small = Self::size(u, 9.0);
        let pad = 6.0 * u;
        let bar_h = size as f32 * 2.4 + pad * 2.5;
        // wooden strip across the top of the view
        let r = Rect::new(l.view.x, l.view.y, l.view.w, bar_h);
        draw_rectangle(r.x, r.y, r.w, r.h, WOOD);
        draw_rectangle(r.x, r.y + r.h - t, r.w, t, OUTLINE);
        draw_rectangle(r.x, r.y + r.h - t * 2.0, r.w, t, WOOD_LO);
        draw_rectangle(r.x, r.y, r.w, t * 0.5, WOOD_HI);
        let mut x = r.x + pad * 6.0;
        while x < r.x + r.w {
            draw_rectangle(x, r.y, t * 0.5, r.h - t * 2.0, WOOD_LO);
            x += pad * 14.0;
        }

        let mut y = r.y + pad + size as f32 * 0.9;
        self.text_sh(&format!("{}, {}", h.name, h.age), r.x + pad, y, size, CREAM, true, u);
        let gold = format!("{}", h.gold);
        let gw = self.width(&gold, size, true);
        let gx = r.x + r.w - pad - gw;
        // coin
        let cs = size as f32 * 0.7;
        draw_rectangle(gx - cs - pad * 0.5 - t * 0.5, y - cs - t * 0.5, cs + t, cs + t, OUTLINE);
        draw_rectangle(gx - cs - pad * 0.5, y - cs, cs, cs, GOLD);
        draw_rectangle(gx - cs - pad * 0.5 + t * 0.5, y - cs + t * 0.5, cs * 0.4, t, CREAM);
        self.text_sh(&gold, gx, y, size, GOLD, true, u);
        y += size as f32 * 1.35;

        // health and food in pill-shaped bars
        let bw = (r.w - pad * 4.0) * 0.27;
        let bh = size as f32 * 0.9;
        let mut x = r.x + pad;
        for (frac, col, label) in [
            (h.hp.max(0) as f32 / h.max_hp as f32, Color::new(0.82, 0.18, 0.16, 1.0), format!("{}/{}", h.hp.max(0), h.max_hp)),
            (h.hunger as f32 / HUNGER_MAX as f32, Color::new(0.90, 0.62, 0.18, 1.0), tr!("food {}", "comida {}", h.hunger)),
        ] {
            let br = Rect::new(x, y - bh, bw, bh);
            draw_rectangle(br.x - t * 0.5, br.y - t * 0.5, br.w + t, br.h + t, OUTLINE);
            draw_rectangle(br.x, br.y, br.w, br.h, Color::new(0.18, 0.10, 0.08, 1.0));
            let fw = br.w * frac.clamp(0.0, 1.0);
            draw_rectangle(br.x, br.y, fw, br.h, col);
            draw_rectangle(br.x, br.y, fw, t * 0.5, Color::new(1.0, 1.0, 1.0, 0.35));
            self.text_sh(&label, br.x + 3.0 * u, br.y + br.h * 0.82, small, CREAM, false, u);
            x += bw + pad;
        }
        let mut extra = if h.in_dungeon {
            tr!("Depth {}, {}", "Prof. {}, {}", h.depth, BIOMES[biome_of_depth(h.depth)].name.t())
        } else {
            crate::data::VILLAGE.to_string()
        };
        if !h.party.is_empty() {
            extra.push_str(&format!("  +{}", h.party.len()));
        }
        if h.infection > 0 {
            extra.push_str(&tr!("  rot {}/3", "  podred. {}/3", h.infection));
        }
        self.text_sh(&extra, x, y - bh * 0.1, small, Color::new(0.9, 0.8, 0.6, 1.0), false, u);

        // buttons under the strip
        let bs = Self::size(u, 11.0);
        let bh2 = bs as f32 * 2.2;
        let mut bx = r.x + r.w - pad;
        let by = r.y + r.h + pad * 0.6;
        if g.overlay == Overlay::None && g.combat.is_none() {
            let pack = tr!("Pack {}/{}", "Mochila {}/{}", h.pack.len(), PACK_SIZE);
            let w = self.width(&pack, bs, true) + pad * 4.0;
            bx -= w;
            if self.button(Rect::new(bx, by, w, bh2), &pack, bs, true, u) {
                self.actions.push(UiAction::Overlay(Overlay::Pack));
            }
            let map = tr!("Map", "Mapa");
            let w = self.width(&map, bs, true) + pad * 4.0;
            bx -= w + pad;
            if self.button(Rect::new(bx, by, w, bh2), &map, bs, true, u) {
                self.actions.push(UiAction::Overlay(Overlay::Map));
            }
            let party = tr!("Party {}/{}", "Grupo {}/{}", h.party.len(), crate::party::MAX_PARTY);
            let w = self.width(&party, bs, true) + pad * 4.0;
            bx -= w + pad;
            if self.button(Rect::new(bx, by, w, bh2), &party, bs, true, u) {
                self.actions.push(UiAction::Overlay(Overlay::Party));
            }
            if h.in_dungeon && g.card.tick {
                let up = tr!("Surface", "Salir");
                let w = self.width(&up, bs, true) + pad * 4.0;
                bx -= w + pad;
                if self.button(Rect::new(bx, by, w, bh2), &up, bs, true, u) {
                    self.actions.push(UiAction::Leave);
                }
            }
        }
    }

    fn card(&mut self, g: &Game, l: &Layout) {
        let u = l.u;
        page(l.panel, u);
        let p = page_inner(l.panel, u);
        let pad = 8.0 * u;
        let inner_w = p.w - pad * 2.0;
        let alpha = (self.card_time / 0.25).min(1.0);
        let tone = match g.card.tone {
            Tone::Calm => Color::new(0.40, 0.18, 0.10, 1.0),
            Tone::Danger => Color::new(0.62, 0.10, 0.06, 1.0),
            Tone::Good => Color::new(0.20, 0.38, 0.10, 1.0),
            Tone::Grim => Color::new(0.30, 0.18, 0.40, 1.0),
        };

        // plank choices, bottom-anchored
        let cs = Self::size(u, 13.0);
        let hs = Self::size(u, 10.0);
        let cap = px(u) * 2.5;
        let text_w = inner_w - cap * 2.0 - pad * 2.0;
        let mut blocks = vec![];
        let mut total = 0.0;
        for (i, c) in g.card.choices.iter().enumerate() {
            let label = format!("{}. {}", i + 1, c.label);
            let lines = self.wrap(&label, cs, text_w, true);
            let hint = if c.hint.is_empty() { vec![] } else { self.wrap(&c.hint, hs, text_w, false) };
            let h = lines.len() as f32 * cs as f32 * 1.2 + hint.len() as f32 * hs as f32 * 1.2 + pad * 1.3;
            total += h + pad * 0.7;
            blocks.push((lines, hint, h));
        }
        let mut y = p.y + p.h - pad - total + pad * 0.7;
        let choices_top = y - pad * 0.5;
        for (i, (lines, hint, h)) in blocks.into_iter().enumerate() {
            let enabled = g.card.choices[i].enabled;
            let r = Rect::new(p.x + pad, y, inner_w, h);
            plank(r, u, if !enabled { 2 } else if self.hover(r) { 1 } else { 0 });
            let mut ty = y + pad * 0.65 + cs as f32 * 0.9;
            for line in &lines {
                self.text_sh(line, r.x + cap + pad, ty, cs, with_alpha(if enabled { CREAM } else { Color::new(0.68, 0.62, 0.56, 1.0) }, alpha), true, u);
                ty += cs as f32 * 1.2;
            }
            let good = hint.first().map(|l| l.starts_with('»')).unwrap_or(false);
            for line in &hint {
                let col = if !enabled {
                    Color::new(0.6, 0.55, 0.5, 1.0)
                } else if good {
                    Color::new(0.62, 0.95, 0.50, 1.0)
                } else {
                    Color::new(0.95, 0.75, 0.45, 1.0)
                };
                self.text_sh(line, r.x + cap + pad, ty - cs as f32 * 0.15, hs, with_alpha(col, alpha), good, u);
                ty += hs as f32 * 1.2;
            }
            if enabled && self.clicked(r) {
                self.actions.push(UiAction::Choose(i));
            }
            y += h + pad * 0.7;
        }

        // title, a divider, then the body shrinking to fit
        let ts = Self::size(u, 17.0);
        let title_lines = self.wrap(&g.card.title, ts, inner_w, true);
        let mut ty = p.y + pad + ts as f32 * 0.95;
        for line in &title_lines {
            self.text(line, p.x + pad, ty, ts, with_alpha(tone, alpha), true);
            ty += ts as f32 * 1.2;
        }
        let t = px(u);
        let mut dx = p.x + pad;
        while dx < p.x + p.w - pad {
            draw_rectangle(dx, ty - ts as f32 * 0.55, t * 2.0, t, PARCH_EDGE);
            dx += t * 3.0;
        }
        ty += pad * 0.2;
        if g.card.tone == Tone::Grim {
            // wax seal
            let c = vec2(p.x + p.w - pad * 3.0, p.y + pad * 3.0);
            draw_circle(c.x, c.y, pad * 2.0 + t, OUTLINE);
            draw_circle(c.x, c.y, pad * 2.0, Color::new(0.55, 0.10, 0.12, 1.0));
            draw_circle(c.x, c.y, pad * 1.2, Color::new(0.45, 0.07, 0.09, 1.0));
        }
        let avail = choices_top - ty;
        let mut bs = Self::size(u, 13.0);
        let mut lines = self.wrap(&g.card.body, bs, inner_w, false);
        while lines.len() as f32 * bs as f32 * 1.3 > avail && bs > 10 {
            bs -= 1;
            lines = self.wrap(&g.card.body, bs, inner_w, false);
        }
        let mut by = ty + bs as f32 * 0.6;
        for line in &lines {
            if by > choices_top {
                break;
            }
            self.text(line, p.x + pad, by, bs, with_alpha(INK, alpha), false);
            by += bs as f32 * 1.3;
        }
    }

    /// Tab planks and the close button along the top of an overlay page; returns (y, height).
    fn overlay_tabs(&mut self, g: &Game, p: Rect, u: f32) -> (f32, f32) {
        let pad = 7.0 * u;
        let in_town = g.hero.as_ref().map(|h| !h.in_dungeon).unwrap_or(false);
        let tabs: Vec<(Overlay, String)> = match g.overlay {
            Overlay::Buy | Overlay::Sell | Overlay::Smith | Overlay::Pack if in_town => vec![
                (Overlay::Buy, tr!("Buy", "Comprar")),
                (Overlay::Sell, tr!("Sell", "Vender")),
                (Overlay::Smith, tr!("Smith", "Herrero")),
                (Overlay::Pack, tr!("Pack", "Mochila")),
            ],
            Overlay::Pack | Overlay::Buy | Overlay::Sell | Overlay::Smith => vec![(Overlay::Pack, tr!("Pack", "Mochila")), (Overlay::Party, tr!("Party", "Grupo"))],
            Overlay::Chronicle | Overlay::Tree => vec![(Overlay::Chronicle, tr!("Chronicle", "Crónica")), (Overlay::Tree, tr!("Family", "Familia"))],
            Overlay::Party if !in_town => vec![(Overlay::Pack, tr!("Pack", "Mochila")), (Overlay::Party, tr!("Party", "Grupo"))],
            Overlay::Estate | Overlay::Look | Overlay::Shops | Overlay::Party => vec![
                (Overlay::Estate, tr!("Property", "Propiedades")),
                (Overlay::Shops, tr!("Business", "Negocios")),
                (Overlay::Party, tr!("Party", "Grupo")),
                (Overlay::Look, tr!("Looks", "Aspecto")),
            ],
            Overlay::Map => vec![(Overlay::Map, tr!("Family map", "Mapa familiar"))],
            Overlay::Rename => vec![(Overlay::Rename, tr!("Name", "Nombre"))],
            Overlay::None => vec![],
        };
        let ts = Self::size(u, 11.0);
        let th = ts as f32 * 2.3;
        let close = "X".to_string();
        let cw = th;
        let tab_w = ((p.w - pad * 3.0 - cw) / tabs.len().max(1) as f32).min(150.0 * u);
        let mut x = p.x + pad;
        let y = p.y + pad;
        for (o, label) in &tabs {
            let r = Rect::new(x, y, tab_w - pad * 0.6, th);
            let active = *o == g.overlay;
            plank(r, u, if active { 3 } else if self.hover(r) { 1 } else { 0 });
            let w = self.width(label, ts, true);
            if active {
                self.text(label, r.x + (r.w - w) / 2.0, r.y + th / 2.0 + ts as f32 * 0.35, ts, INK, true);
            } else {
                self.text_sh(label, r.x + (r.w - w) / 2.0, r.y + th / 2.0 + ts as f32 * 0.35, ts, CREAM, true, u);
            }
            if !active && self.clicked(r) {
                self.actions.push(UiAction::Overlay(*o));
            }
            x += tab_w;
        }
        if self.button(Rect::new(p.x + p.w - pad - cw, y, cw, th), &close, ts, true, u) {
            self.actions.push(UiAction::Overlay(Overlay::None));
        }
        (y, th)
    }

    fn overlay(&mut self, g: &Game, l: &Layout, m: Vec2) {
        let u = l.u;
        if g.overlay == Overlay::Tree {
            self.tree_view(g, l, m);
            return;
        }
        if g.overlay == Overlay::Map {
            self.map_view(g, l, m);
            return;
        }
        if g.overlay == Overlay::Rename {
            self.rename_view(g, l);
            return;
        }
        page(l.panel, u);
        let p = page_inner(l.panel, u);
        let pad = 7.0 * u;
        let (y, th) = self.overlay_tabs(g, p, u);
        let mut top = y + th + pad * 0.8;
        if let Some(h) = &g.hero {
            let ns = Self::size(u, 11.0);
            let mut status = tr!("Gold: {}   Pack: {}/{}", "Oro: {}   Mochila: {}/{}", h.gold, h.pack.len(), PACK_SIZE);
            if !g.notice.is_empty() {
                status = format!("{status}\n{}", g.notice);
            }
            for line in self.wrap(&status, ns, p.w - pad * 2.0, false) {
                top += ns as f32 * 1.2;
                self.text(&line, p.x + pad, top, ns, Color::new(0.45, 0.20, 0.08, 1.0), true);
            }
            top += pad * 0.8;
        }

        // scrolling list of slots, clipped to the page
        let list = Rect::new(p.x + pad, top, p.w - pad * 2.0, p.y + p.h - pad - top);
        let rows = g.rows();
        let ls = Self::size(u, 12.0);
        let ss = Self::size(u, 10.0);
        let bs = Self::size(u, 11.0);
        let t = px(u);
        let mut heights = vec![];
        let mut content = 0.0;
        let mut prepared = vec![];
        let hs = Self::size(u, 11.0);
        for row in &rows {
            if row.head {
                let h = hs as f32 * 2.0;
                content += h + pad * 0.5;
                heights.push(h);
                prepared.push((vec![], vec![]));
                continue;
            }
            let bw: f32 = row.buttons.iter().map(|b| self.width(&b.0, bs, true) + pad * 3.0 + pad * 0.5).sum();
            let slot = if row.icon.is_some() { icon_slot(u) + pad * 0.6 } else { 0.0 };
            let tw = list.w - bw - pad * 1.5 - slot;
            let label = self.wrap(&row.label, ls, tw, true);
            let sub = if row.sub.is_empty() { vec![] } else { self.wrap(&row.sub, ss, tw, false) };
            let h = (label.len() as f32 * ls as f32 * 1.25 + sub.len() as f32 * ss as f32 * 1.25 + pad).max(bs as f32 * 2.6).max(slot + pad * 0.4);
            content += h + pad * 0.5;
            heights.push(h);
            prepared.push((label, sub));
        }
        if is_mouse_button_down(MouseButton::Left) && self.dragged && self.press.map(|p| list.contains(p)).unwrap_or(false) {
            self.scroll -= m.y - self.last_mouse.y;
        }
        self.scroll -= mouse_wheel().1 * 0.5 * u;
        self.scroll = self.scroll.clamp(0.0, (content - list.h).max(0.0));

        let mut ry = list.y - self.scroll;
        // rows that are only partly in view are clipped, so nothing is ever hidden in a gap
        unsafe {
            get_internal_gl().quad_gl.scissor(Some((list.x as i32, list.y as i32, list.w.ceil() as i32 + 1, list.h.ceil() as i32)));
        }
        for (i, row) in rows.iter().enumerate() {
            let h = heights[i];
            if row.head && ry + h > list.y && ry < list.y + list.h {
                draw_rectangle(list.x, ry + t, list.w, h - t * 2.0, OUTLINE);
                draw_rectangle(list.x + t * 0.5, ry + t * 1.5, list.w - t, h - t * 3.0, WOOD);
                self.text_sh(&row.label, list.x + pad, ry + h / 2.0 + hs as f32 * 0.35, hs, CREAM, true, u);
            } else if ry + h > list.y && ry < list.y + list.h {
                let r = Rect::new(list.x, ry, list.w, h);
                draw_rectangle(r.x, r.y, r.w, r.h, PARCH_EDGE);
                draw_rectangle(r.x + t * 0.5, r.y + t * 0.5, r.w - t, r.h - t, PARCH_DARK);
                draw_rectangle(r.x + t * 0.5, r.y + t * 0.5, r.w - t, t * 0.5, Color::new(0.55, 0.39, 0.24, 1.0));
                let (label, sub) = &prepared[i];
                let mut ty = ry + pad * 0.5 + ls as f32 * 0.95;
                let mut tx = r.x + pad * 0.8;
                if let Some(it) = row.icon {
                    let sz = icon_slot(u);
                    let sr = Rect::new(r.x + pad * 0.5, ry + (h - sz) / 2.0, sz, sz);
                    self.item_slot(sr, it, u);
                    tx += sz + pad * 0.6;
                }
                for line in label {
                    self.text(line, tx, ty, ls, INK, true);
                    ty += ls as f32 * 1.25;
                }
                for line in sub {
                    self.text(line, tx, ty - ls as f32 * 0.2, ss, INK_DIM, false);
                    ty += ss as f32 * 1.25;
                }
                let mut bx = r.x + r.w - pad * 0.6;
                for (label, enabled, act) in row.buttons.iter().rev() {
                    let w = self.width(label, bs, true) + pad * 3.0;
                    bx -= w;
                    let br = Rect::new(bx, ry + (h - bs as f32 * 2.3) / 2.0, w, bs as f32 * 2.3);
                    // a half-hidden button only answers where it can be seen
                    let seen = br.y >= list.y - 1.0 && br.y + br.h <= list.y + list.h + 1.0;
                    if self.button(br, label, bs, *enabled && seen, u) && seen {
                        self.actions.push(UiAction::Row(*act));
                    }
                    bx -= pad * 0.5;
                }
            }
            ry += h + pad * 0.5;
        }
        unsafe {
            get_internal_gl().quad_gl.scissor(None);
        }
        if content > list.h {
            // a clear cue that there is more below (or above)
            let more = self.scroll < content - list.h - 2.0;
            if more {
                let txt = tr!("more below", "más abajo");
                let fs = Self::size(u, 10.0);
                let w = self.width(&txt, fs, true) + pad * 3.0;
                let r = Rect::new(list.x + pad, list.y + list.h - fs as f32 * 1.3, w, fs as f32 * 1.9);
                draw_rectangle(r.x, r.y, r.w, r.h, OUTLINE);
                draw_rectangle(r.x + t * 0.5, r.y + t * 0.5, r.w - t, r.h - t, STEEL_LO);
                self.text(&txt, r.x + pad * 1.5, r.y + r.h / 2.0 + fs as f32 * 0.35, fs, CREAM, true);
                let ax = r.x + pad * 0.6;
                let ay = r.y + r.h / 2.0;
                draw_triangle(vec2(ax - 3.0 * u, ay - 2.0 * u), vec2(ax + 3.0 * u, ay - 2.0 * u), vec2(ax, ay + 3.0 * u), CREAM);
            }
            let sh = list.h * list.h / content;
            let sy = list.y + (list.h - sh) * (self.scroll / (content - list.h));
            draw_rectangle(p.x + p.w - 4.0 * u, sy, 3.0 * u, sh, STEEL);
        }
    }
}
