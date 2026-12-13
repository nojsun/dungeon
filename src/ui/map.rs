//! The family's dungeon map: a parchment strip of levels, banded by realm, with the landmarks
//! found on each. Inked marks are the family's; pencil marks are this dive's unsaved sketch.

use super::*;
use crate::data::{biome_of_depth, Item, ROOMS_PER_BIOME};
use crate::maps::mark_info;

const BANDS: [Color; 6] = [
    Color::new(0.45, 0.43, 0.52, 1.0),
    Color::new(0.30, 0.55, 0.50, 1.0),
    Color::new(0.22, 0.38, 0.55, 1.0),
    Color::new(0.50, 0.68, 0.85, 1.0),
    Color::new(0.75, 0.30, 0.15, 1.0),
    Color::new(0.35, 0.55, 0.28, 1.0),
];
const PENCIL: Color = Color::new(0.50, 0.42, 0.36, 1.0);
const PIN: Color = Color::new(0.80, 0.16, 0.14, 1.0);

enum Line {
    Realm(usize),
    Level(u32),
    Fog,
}

impl Ui {
    pub(super) fn map_view(&mut self, g: &Game, l: &Layout, m: Vec2) {
        let u = l.u;
        page(l.panel, u);
        let p = page_inner(l.panel, u);
        let pad = 7.0 * u;
        let (y, th) = self.overlay_tabs(g, p, u);
        let mut top = y + th + pad * 0.8;
        let w = &g.world;
        let hero = g.hero.as_ref();
        let sketch: &[crate::state::MapMark] = hero.map(|h| h.sketch.as_slice()).unwrap_or(&[]);
        let sketch_deep = hero.map(|h| h.sketch_deep).unwrap_or(0);
        let here = hero.filter(|h| h.in_dungeon).map(|h| h.depth);

        // caption
        let ns = Self::size(u, 10.0);
        let mut cap = if w.map_deep == 0 {
            tr!(
                "No family map yet. Landmarks you pass are sketched as you go; climb out alive to ink them in.",
                "Aún no hay mapa familiar. Los lugares que pasas se esbozan sobre la marcha; sal con vida para pasarlos a tinta."
            )
        } else {
            tr!("Inked by {} (generation {}), down to depth {}.", "Entintado por {} (generación {}), hasta la profundidad {}.", w.map_by, w.map_gen, w.map_deep)
        };
        if !sketch.is_empty() || sketch_deep > w.map_deep {
            cap = format!(
                "{cap} {}",
                tr!("Pencil marks are this dive's sketch: lost if you die down there.", "Las marcas a lápiz son el boceto de esta bajada: se pierden si mueres allí abajo.")
            );
        }
        for line in self.wrap(&cap, ns, p.w - pad * 2.0, false) {
            top += ns as f32 * 1.25;
            self.text(&line, p.x + pad, top, ns, INK_DIM, false);
        }
        top += pad;

        // what to draw: every level down to the deepest known, banded by realm
        let last = w.map_deep.max(sketch_deep).max(here.unwrap_or(0)).max(1);
        let mut lines = vec![];
        for d in 1..=last {
            if (d - 1) % ROOMS_PER_BIOME == 0 {
                lines.push(Line::Realm(biome_of_depth(d)));
            }
            lines.push(Line::Level(d));
        }
        lines.push(Line::Fog);

        let list = Rect::new(p.x + pad, top, p.w - pad * 2.0, p.y + p.h - pad - top);
        let k = (1.25 * u).round().max(2.0);
        let icon = 16.0 * k;
        let row_h = icon + pad * 1.2;
        let head_h = Self::size(u, 11.0) as f32 * 2.0;
        let h_of = |ln: &Line| match ln {
            Line::Realm(_) => head_h,
            _ => row_h,
        };
        let content: f32 = lines.iter().map(h_of).sum();
        if std::mem::take(&mut self.map_fresh) {
            // open centred on where the hero is (or the deepest mapped level in town)
            let target = here.unwrap_or(last);
            let mut off = 0.0;
            for ln in &lines {
                if matches!(ln, Line::Level(d) if *d == target) {
                    break;
                }
                off += h_of(ln);
            }
            self.scroll = off + row_h / 2.0 - list.h / 2.0;
        }
        if is_mouse_button_down(MouseButton::Left) && self.dragged && self.press.map(|p| list.contains(p)).unwrap_or(false) {
            self.scroll -= m.y - self.last_mouse.y;
        }
        self.scroll -= mouse_wheel().1 * 0.5 * u;
        self.scroll = self.scroll.clamp(0.0, (content - list.h).max(0.0));

        let t = px(u);
        let node_x = list.x + 34.0 * u;
        let ls = Self::size(u, 10.0);
        let hs = Self::size(u, 11.0);
        let mut ry = list.y - self.scroll;
        let mut realm = 0usize;
        for ln in &lines {
            let h = h_of(ln);
            let visible = ry >= list.y - 1.0 && ry + h <= list.y + list.h + 1.0;
            match ln {
                Line::Realm(b) => {
                    realm = *b;
                    if visible {
                        let col = BANDS[*b];
                        draw_rectangle(list.x, ry + t, list.w, h - t * 2.0, OUTLINE);
                        draw_rectangle(list.x + t * 0.5, ry + t * 1.5, list.w - t, h - t * 3.0, col);
                        let known = *b == 0 || w.realms.contains(&(*b as u32));
                        let name = if known { BIOMES[*b].name.t().to_string() } else { "? ? ?".to_string() };
                        let mut name = name.chars().next().map(|c| c.to_uppercase().collect::<String>() + &name[c.len_utf8()..]).unwrap_or_default();
                        if let Some(need) = crate::data::realm_need(*b).filter(|_| known) {
                            name = format!("{name}  ({})", crate::data::item(need).name.t());
                        }
                        self.text_sh(&name, list.x + pad, ry + h / 2.0 + hs as f32 * 0.35, hs, CREAM, true, u);
                    }
                }
                Line::Level(d) => {
                    if visible {
                        let cy = ry + h / 2.0;
                        let inked = *d <= w.map_deep;
                        let seen = inked || *d <= sketch_deep;
                        // realm colour strip down the left edge, then the path line
                        draw_rectangle(list.x, ry, t * 2.0, h, BANDS[realm]);
                        let path = if inked { INK } else { PENCIL };
                        let mut yy = ry;
                        while yy < ry + h {
                            if seen || ((yy - ry) / (4.0 * u)) as i32 % 2 == 0 {
                                draw_rectangle(node_x - t * 0.5, yy, t, (2.5 * u).min(ry + h - yy), path);
                            }
                            yy += 4.0 * u;
                        }
                        let r = 5.0 * u;
                        draw_rectangle(node_x - r, cy - r, r * 2.0, r * 2.0, if seen { path } else { PARCH_EDGE });
                        draw_rectangle(node_x - r + t, cy - r + t, r * 2.0 - t * 2.0, r * 2.0 - t * 2.0, if inked { PARCH_DARK } else { PARCH });
                        let num = format!("{d}");
                        let nw = self.width(&num, ls, true);
                        self.text(&num, node_x - r - pad * 0.6 - nw, cy + ls as f32 * 0.35, ls, if seen { INK } else { INK_DIM }, true);
                        // landmarks: family ink first, then pencil
                        let mut x = node_x + r + pad;
                        let mut marks: Vec<(u8, bool)> = w.map.iter().filter(|mm| mm.depth == *d).map(|mm| (mm.mark, true)).collect();
                        for mm in sketch.iter().filter(|mm| mm.depth == *d) {
                            if !marks.iter().any(|(mk, _)| *mk == mm.mark) {
                                marks.push((mm.mark, false));
                            }
                        }
                        let right = list.x + list.w - if here == Some(*d) { 40.0 * u } else { 0.0 };
                        let with_names = marks.len() <= 2;
                        for (mk, ink) in &marks {
                            let (name, id) = mark_info(*mk, realm);
                            let name = name.t();
                            let need = icon + if with_names { self.width(name, ls, false) + pad * 0.6 } else { 0.0 };
                            if x + need > right {
                                break;
                            }
                            let slot = Rect::new(x, cy - icon / 2.0 - t, icon + t * 2.0, icon + t * 2.0);
                            if *ink {
                                self.item_slot(slot, Item::new(id), u);
                            } else if let Some(tex) = self.icons.get(id as usize) {
                                draw_rectangle_lines(slot.x, slot.y, slot.w, slot.h, t, PENCIL);
                                draw_texture_ex(tex, slot.x + t, slot.y + t, Color::new(1.0, 1.0, 1.0, 0.55), DrawTextureParams { dest_size: Some(vec2(icon, icon)), ..Default::default() });
                            }
                            x += slot.w + pad * 0.4;
                            if with_names {
                                self.text(name, x, cy + ls as f32 * 0.35, ls, if *ink { INK } else { PENCIL }, false);
                                x += self.width(name, ls, false) + pad;
                            }
                        }
                        if marks.is_empty() && seen && *d > 0 {
                            let txt = if inked { tr!("passage", "pasaje") } else { tr!("sketched", "esbozado") };
                            self.text(&txt, x, cy + ls as f32 * 0.35, ls, INK_DIM, false);
                        }
                        if here == Some(*d) {
                            // a red pin: "you are here"
                            let px_ = list.x + list.w - 30.0 * u;
                            draw_circle(px_ + 6.0 * u, cy - 4.0 * u, 6.0 * u, OUTLINE);
                            draw_circle(px_ + 6.0 * u, cy - 4.0 * u, 4.5 * u, PIN);
                            draw_triangle(vec2(px_ + 1.0 * u, cy - 1.0 * u), vec2(px_ + 11.0 * u, cy - 1.0 * u), vec2(px_ + 6.0 * u, cy + 9.0 * u), PIN);
                            let you = tr!("you", "tú");
                            let yw = self.width(&you, ls, true);
                            self.text(&you, px_ + 6.0 * u - yw / 2.0, cy + 9.0 * u + ls as f32, ls, PIN, true);
                        }
                    }
                }
                Line::Fog => {
                    if visible {
                        let cy = ry + h / 2.0;
                        let q = "?".to_string();
                        self.text(&q, node_x - self.width(&q, hs, true) / 2.0, cy + hs as f32 * 0.35, hs, INK_DIM, true);
                        let txt = tr!("Unmapped. Go deeper and come back alive.", "Sin cartografiar. Baja más y vuelve con vida.");
                        self.text(&txt, node_x + pad * 2.0, cy + ls as f32 * 0.35, ls, INK_DIM, false);
                    }
                }
            }
            ry += h;
        }
    }
}
