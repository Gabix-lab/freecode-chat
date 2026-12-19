//! Saját szövegmezők a JNI-s IME hídon: a láthatatlan Android EditText adja
//! a billentyűzetet és a szöveget, mi csak kirajzoljuk a mezőt és a kurzort.

use std::time::Duration;

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::platform;
use crate::theme;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum FieldId {
    Host,
    Code,
    Search,
    Composer,
    Folder,
    Rename,
    FormText { key: String, custom: bool },
}

pub struct ImeState {
    pub active: Option<FieldId>,
    pub text: String,
    pub sel_start: i32,
    pub sel_end: i32,
    rev: i32,
    pub clicked_this_frame: bool,
    /// Durva becslés: nyitva van-e épp a billentyűzet.
    pub kb_visible: bool,
    /// Hány frame-ig figyeljük még az IME magasságát (nyitás/zárás után).
    pub watch_frames: u32,
}

impl ImeState {
    pub fn new() -> Self {
        Self {
            active: None,
            text: String::new(),
            sel_start: 0,
            sel_end: 0,
            rev: 0,
            clicked_this_frame: false,
            kb_visible: false,
            watch_frames: 0,
        }
    }

    pub fn focus(&mut self, id: FieldId, value: &str, multiline: bool) {
        if self.active.as_ref() == Some(&id) {
            if !self.kb_visible {
                platform::ime_show();
                self.watch_frames = 40;
            }
            return;
        }
        self.active = Some(id);
        self.text = value.to_string();
        let n = value.encode_utf16().count() as i32;
        self.sel_start = n;
        self.sel_end = n;
        platform::ime_set_multiline(multiline);
        platform::ime_set_text(value);
        platform::ime_show();
        self.rev = platform::ime_rev();
        self.watch_frames = 40;
    }

    /// A billentyűzetről érkezett változás átvétele. Visszaadja, hogy változott-e.
    pub fn poll(&mut self) -> bool {
        if self.active.is_none() {
            return false;
        }
        let rev = platform::ime_rev();
        if rev != self.rev {
            self.rev = rev;
            if let Some(u) = platform::ime_read() {
                let changed = u.text != self.text;
                self.text = u.text;
                self.sel_start = u.sel_start;
                self.sel_end = u.sel_end;
                if changed {
                    self.watch_frames = self.watch_frames.max(4);
                }
                return changed;
            }
        }
        false
    }

    pub fn blur(&mut self) {
        let was = self.active.take().is_some();
        // Az utolsó pillanatnyi szöveget még átvesszük.
        if was {
            let rev = platform::ime_rev();
            if rev != self.rev {
                self.rev = rev;
                if let Some(u) = platform::ime_read() {
                    self.text = u.text;
                }
            }
            platform::ime_hide();
            self.watch_frames = 40;
        }
    }

    /// Ha épp ez a mező aktív, a mező tartalmát kívülről állítjuk be.
    pub fn set_active_text(&mut self, id: &FieldId, value: &str) {
        if self.active.as_ref() == Some(id) {
            self.text = value.to_string();
            let n = value.encode_utf16().count() as i32;
            self.sel_start = n;
            self.sel_end = n;
            platform::ime_set_text(value);
            self.rev = platform::ime_rev();
        }
    }

    /// A frame végén: ha máshova koppintottak, a mező elveszti a fókuszt.
    pub fn end_frame(&mut self, ctx: &egui::Context) {
        if self.clicked_this_frame {
            self.clicked_this_frame = false;
            return;
        }
        let clicked = ctx.input(|i| i.pointer.any_click() || i.pointer.any_pressed() && i.pointer.is_decidedly_dragging());
        if clicked && self.active.is_some() {
            self.blur();
        }
    }

    pub fn is_active(&self, id: &FieldId) -> bool {
        self.active.as_ref() == Some(id)
    }
}

pub struct FieldOpts<'a> {
    pub hint: &'a str,
    pub font_size: f32,
    pub fill: Color32,
    pub stroke: Color32,
    pub radius: u8,
    pub pad: Vec2,
    pub min_height: f32,
    /// Többsoros mezőnél a szövegmező maximális látható magassága.
    pub max_text_height: f32,
    pub multiline: bool,
    /// Ha igaz, a mező a teljes elérhető szélességet kitölti.
    pub full_width: bool,
    pub width: f32,
    pub text_color: Color32,
    pub hint_color: Color32,
}

impl<'a> FieldOpts<'a> {
    pub fn single(hint: &'a str) -> Self {
        Self {
            hint,
            font_size: theme::FONT_BODY,
            fill: Color32::from_rgb(0x11, 0x14, 0x19),
            stroke: theme::STROKE,
            radius: 14,
            pad: Vec2::new(13.0, 11.0),
            min_height: 46.0,
            max_text_height: 400.0,
            multiline: false,
            full_width: true,
            width: 0.0,
            text_color: theme::TEXT_PRIMARY,
            hint_color: theme::TEXT_MUTED,
        }
    }

    pub fn small(hint: &'a str) -> Self {
        Self {
            font_size: 13.5,
            radius: 10,
            pad: Vec2::new(12.0, 9.0),
            min_height: 42.0,
            ..Self::single(hint)
        }
    }

    pub fn size(mut self, s: f32) -> Self {
        self.font_size = s;
        self
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self.full_width = false;
        self
    }

    #[allow(dead_code)]
    pub fn no_full(mut self) -> Self {
        self.full_width = false;
        self
    }

    pub fn multiline(mut self) -> Self {
        self.multiline = true;
        self
    }
}

fn utf16_to_char_index(s: &str, utf16: i32) -> usize {
    if utf16 <= 0 {
        return 0;
    }
    let mut n = 0usize;
    let mut acc: i32 = 0;
    for ch in s.chars() {
        if acc >= utf16 {
            break;
        }
        acc += ch.len_utf16() as i32;
        n += 1;
    }
    n
}

/// A szövegmező kirajzolása és az IME fókusz kezelése.
pub fn ime_field(ui: &mut Ui, ime: &mut ImeState, id: &FieldId, value: &mut String, opts: &FieldOpts) -> Response {
    let active = ime.active.as_ref() == Some(id);
    if active && *value != ime.text {
        *value = ime.text.clone();
    }
    let width = if opts.full_width { ui.available_width().max(60.0) } else { opts.width };
    let font = FontId::proportional(opts.font_size);
    let text_color = opts.text_color;
    let wrap_w = (width - opts.pad.x * 2.0).max(16.0);

    let galley = if active {
        ui.painter().layout(ime.text.clone(), font.clone(), text_color, if opts.multiline { wrap_w } else { f32::INFINITY })
    } else {
        ui.painter().layout(value.clone(), font.clone(), text_color, if opts.multiline { wrap_w } else { f32::INFINITY })
    };
    let galley_w = galley.size().x;
    let galley_h = galley.size().y;
    let visible_text_h = galley_h.min(opts.max_text_height);
    let height = (visible_text_h + opts.pad.y * 2.0).max(opts.min_height);

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    if resp.clicked() {
        ime.clicked_this_frame = true;
        let prev = if active { ime.text.clone() } else { value.clone() };
        ime.focus(id.clone(), &prev, opts.multiline);
        ui.ctx().request_repaint();
    }
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let p = ui.painter().clone();
    let border = if active { theme::ACCENT } else { opts.stroke };
    p.rect_filled(rect, theme::cr(opts.radius), opts.fill);
    p.rect_stroke(rect, theme::cr(opts.radius), Stroke::new(1.0, border), StrokeKind::Inside);

    let inner = rect.shrink2(opts.pad);
    let clip = rect.shrink(1.5).intersect(p.clip_rect());
    let cp = p.with_clip_rect(clip);
    let text = if active { ime.text.as_str() } else { value.as_str() };

    if text.is_empty() {
        if !opts.hint.is_empty() {
            let hg = cp.layout_no_wrap(opts.hint.to_owned(), font.clone(), opts.hint_color);
            let hy = if opts.multiline { inner.top() } else { inner.center().y - hg.size().y / 2.0 };
            cp.galley(Pos2::new(inner.left(), hy), hg, opts.hint_color);
        }
    }
    let overflow_y = (galley_h - visible_text_h).max(0.0);
    let single_overflow = !opts.multiline && active && galley_w > wrap_w;
    let gx = if single_overflow { inner.right() - galley_w } else { inner.left() };
    let gy = inner.top() - overflow_y;
    let gpos = Pos2::new(gx, gy);

    // Kijelölés (ha van) a szöveg alá.
    if active && ime.sel_start != ime.sel_end && !text.is_empty() {
        let a_idx = utf16_to_char_index(text, ime.sel_start.min(ime.sel_end));
        let b_idx = utf16_to_char_index(text, ime.sel_start.max(ime.sel_end));
        let ra = galley.pos_from_cursor(egui::text::CCursor::new(a_idx));
        let rb = galley.pos_from_cursor(egui::text::CCursor::new(b_idx));
        if (ra.top() - rb.top()).abs() < 2.0 {
            let sel = Rect::from_min_max(
                Pos2::new(gpos.x + ra.left(), gpos.y + ra.top()),
                Pos2::new(gpos.x + rb.left(), gpos.y + ra.bottom()),
            );
            cp.rect_filled(sel, theme::cr(1), theme::a(theme::ACCENT, 0.35));
        }
    }

    if !text.is_empty() {
        cp.galley(gpos, galley.clone(), text_color);
    }

    // Kurzor villogtatása.
    if active {
        let idx = utf16_to_char_index(text, ime.sel_end);
        let cr = galley.pos_from_cursor(egui::text::CCursor::new(idx));
        let blink_on = (ui.input(|i| i.time) * 1.7).fract() < 0.62;
        if blink_on {
            let x = gpos.x + cr.left();
            let y0 = (gpos.y + cr.top()).max(inner.top() - 1.0);
            let y1 = (gpos.y + cr.bottom()).min(inner.bottom() + 1.0);
            let top = if y1 > y0 { y0 } else { inner.top() };
            let bottom = if y1 > y0 { y1 } else { inner.bottom() };
            cp.line_segment([Pos2::new(x, top), Pos2::new(x, bottom)], Stroke::new(2.0, theme::ACCENT));
        }
        ui.ctx().request_repaint_after(Duration::from_millis(90));
    }
    resp
}

/// Egyszerű (nem IME-s) olvasható szövegdoboz, pl. az engedélyforrásokhoz.
pub fn code_box(ui: &mut Ui, text: &str, max_lines: usize) {
    let font = FontId::monospace(11.5);
    let lines: Vec<&str> = text.lines().collect();
    let shown: String = lines.iter().take(max_lines).cloned().collect::<Vec<_>>().join("\n");
    let pad = Vec2::new(10.0, 10.0);
    let width = ui.available_width();
    let galley = ui.painter().layout(shown, font, theme::TEXT_SECONDARY, (width - pad.x * 2.0).max(20.0));
    let h = galley.size().y + pad.y * 2.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, theme::cr(10), theme::CODE_BG);
    p.galley(Pos2::new(rect.left() + pad.x, rect.top() + pad.y), galley, theme::TEXT_SECONDARY);
}

/// Jobbra igazított szöveg szélessége (a buborékokhoz).
#[allow(dead_code)]
pub fn centered_hint(ui: &mut Ui, text: &str, color: Color32) {
    ui.vertical_centered(|ui| {
        ui.add(egui::Label::new(theme::body(text, theme::FONT_SMALL, color)).wrap());
    });
}

#[allow(dead_code)]
pub fn text_at(p: &egui::Painter, pos: Pos2, text: &str, size: f32, color: Color32) {
    p.text(pos, Align2::LEFT_TOP, text, FontId::proportional(size), color);
}
