//! The rename page: a parchment text field. Keys type straight in; a tap on the field opens
//! the browser's prompt, which brings up the keyboard on phones.

use super::*;
use crate::naming::NAME_MAX;

impl Ui {
    pub(super) fn rename_view(&mut self, g: &Game, l: &Layout) {
        let u = l.u;
        page(l.panel, u);
        let p = page_inner(l.panel, u);
        let pad = 8.0 * u;
        let (y, th) = self.overlay_tabs(g, p, u);
        let mut top = y + th + pad * 1.5;
        let (title, hint) = g.rename_prompt();
        let hs = Self::size(u, 14.0);
        let ns = Self::size(u, 10.0);
        for line in self.wrap(&title, hs, p.w - pad * 2.0, true) {
            top += hs as f32 * 1.2;
            self.text(&line, p.x + pad, top, hs, INK, true);
        }
        top += pad * 0.6;
        for line in self.wrap(&hint, ns, p.w - pad * 2.0, false) {
            top += ns as f32 * 1.25;
            self.text(&line, p.x + pad, top, ns, INK_DIM, false);
        }
        top += pad * 1.5;

        // the field
        let fs = Self::size(u, 16.0);
        let t = px(u);
        let field = Rect::new(p.x + pad, top, p.w - pad * 2.0, fs as f32 * 2.4);
        draw_rectangle(field.x, field.y, field.w, field.h, OUTLINE);
        draw_rectangle(field.x + t, field.y + t, field.w - t * 2.0, field.h - t * 2.0, Color::new(0.96, 0.88, 0.70, 1.0));
        draw_rectangle(field.x + t, field.y + t, field.w - t * 2.0, t, PARCH_EDGE);
        let txt = &g.rename_text;
        let baseline = field.y + field.h / 2.0 + fs as f32 * 0.35;
        if txt.is_empty() {
            let ph = tr!("tap to type", "toca para escribir");
            self.text(&ph, field.x + pad, baseline, fs, INK_DIM, false);
        } else {
            self.text(txt, field.x + pad, baseline, fs, INK, true);
        }
        if (get_time() * 2.0) as i64 % 2 == 0 {
            let cx = field.x + pad + if txt.is_empty() { 0.0 } else { self.width(txt, fs, true) + t };
            draw_rectangle(cx, field.y + field.h * 0.22, t, field.h * 0.56, INK);
        }
        let count = format!("{}/{}", txt.chars().count(), NAME_MAX);
        let cw = self.width(&count, ns, false);
        self.text(&count, field.x + field.w - cw, field.y + field.h + ns as f32 * 1.4, ns, INK_DIM, false);
        if self.clicked(field) {
            if let Some(s) = crate::storage::prompt(&title, txt) {
                self.actions.push(UiAction::Text(s));
            }
        }
        top = field.y + field.h + pad * 3.0;

        // keyboard entry
        let mut text = txt.clone();
        let mut changed = false;
        while let Some(c) = get_char_pressed() {
            if !c.is_control() && text.chars().count() < NAME_MAX {
                text.push(c);
                changed = true;
            }
        }
        if is_key_pressed(KeyCode::Backspace) {
            text.pop();
            changed = true;
        }
        if changed {
            self.actions.push(UiAction::Text(text));
        }

        // buttons
        let bs = Self::size(u, 12.0);
        let bh = bs as f32 * 2.6;
        let bw = (field.w - pad) / 2.0;
        if self.button(Rect::new(field.x, top, bw, bh), &tr!("Random", "Al azar"), bs, true, u) {
            self.actions.push(UiAction::RenameRandom);
        }
        if self.button(Rect::new(field.x + bw + pad, top, bw, bh), &tr!("Save", "Guardar"), bs, true, u) || is_key_pressed(KeyCode::Enter) {
            self.actions.push(UiAction::RenameSave);
        }
        if !g.notice.is_empty() {
            let mut y = top + bh + pad * 1.5;
            for line in self.wrap(&g.notice, ns, field.w, false) {
                y += ns as f32 * 1.25;
                self.text(&line, field.x, y, ns, Color::new(0.55, 0.15, 0.10, 1.0), true);
            }
        }
    }
}
