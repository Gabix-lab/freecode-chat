//! Színek, ikonok és közös egui-elemek.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::f32::consts::PI;

pub const BG: Color32 = Color32::from_rgb(0x0E, 0x10, 0x13);
pub const SURFACE: Color32 = Color32::from_rgb(0x17, 0x1A, 0x20);
pub const SURFACE_HIGH: Color32 = Color32::from_rgb(0x22, 0x26, 0x2E);
pub const STROKE: Color32 = Color32::from_rgb(0x2C, 0x31, 0x3B);
pub const ACCENT: Color32 = Color32::from_rgb(0x9B, 0x86, 0xFF);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x3B, 0x33, 0x63);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xEC, 0xED, 0xF1);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x9A, 0xA1, 0xAF);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x6B, 0x72, 0x80);
pub const OK: Color32 = Color32::from_rgb(0x4A, 0xDE, 0x80);
pub const ERROR: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);
pub const USER_BUBBLE: Color32 = Color32::from_rgb(0x2B, 0x2A, 0x45);
pub const CODE_BG: Color32 = Color32::from_rgb(0x10, 0x13, 0x19);

pub const FONT_BODY: f32 = 15.0;
pub const FONT_SMALL: f32 = 13.0;
pub const FONT_TINY: f32 = 11.5;

pub fn a(color: Color32, alpha: f32) -> Color32 {
    color.gamma_multiply(alpha.clamp(0.0, 1.0))
}

pub fn cr(n: u8) -> CornerRadius {
    CornerRadius::same(n)
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.selection.bg_fill = ACCENT_DIM;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, STROKE);
    visuals.widgets.inactive.bg_fill = SURFACE_HIGH;
    visuals.widgets.hovered.bg_fill = SURFACE_HIGH;
    visuals.widgets.active.bg_fill = ACCENT_DIM;
    ctx.set_visuals_of(egui::Theme::Dark, visuals);

    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 8.0);
        style.spacing.scroll.bar_width = 3.0;
        style.spacing.scroll.floating = true;
        style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(FONT_BODY));
        style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(FONT_BODY));
        style.text_styles.insert(egui::TextStyle::Small, FontId::proportional(FONT_TINY));
        style.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(22.0));
        style.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(12.5));
    });
}

pub fn body(text: impl Into<String>, size: f32, color: Color32) -> egui::RichText {
    egui::RichText::new(text).size(size).color(color)
}

pub fn bold(text: impl Into<String>, size: f32, color: Color32) -> egui::RichText {
    egui::RichText::new(text).size(size).color(color).strong()
}

pub fn label(ui: &mut Ui, text: impl Into<String>, size: f32, color: Color32) -> Response {
    ui.add(egui::Label::new(body(text, size, color)).wrap().selectable(false))
}

pub fn label_center(ui: &mut Ui, text: impl Into<String>, size: f32, color: Color32) {
    ui.vertical_centered(|ui| {
        ui.add(egui::Label::new(body(text, size, color)).wrap().selectable(false));
    });
}

/// Gomb saját festéssel (a téma színeivel).
pub struct Btn {
    pub fill: Color32,
    pub stroke: Option<Color32>,
    pub text_color: Color32,
    pub radius: u8,
    pub height: f32,
    pub width: Option<f32>,
    pub font_size: f32,
    pub bold: bool,
    pub enabled: bool,
}

impl Btn {
    pub fn accent(label_height: f32) -> Self {
        Self {
            fill: ACCENT,
            stroke: None,
            text_color: BG,
            radius: 14,
            height: label_height,
            width: None,
            font_size: 15.0,
            bold: true,
            enabled: true,
        }
    }

    pub fn pill(fill: Color32, text_color: Color32) -> Self {
        Self {
            fill,
            stroke: None,
            text_color,
            radius: 19,
            height: 38.0,
            width: None,
            font_size: FONT_SMALL,
            bold: false,
            enabled: true,
        }
    }

    pub fn outline(height: f32) -> Self {
        Self {
            fill: SURFACE,
            stroke: Some(STROKE),
            text_color: TEXT_PRIMARY,
            radius: 14,
            height,
            width: None,
            font_size: 15.0,
            bold: false,
            enabled: true,
        }
    }

    pub fn full(mut self) -> Self {
        self.width = Some(f32::INFINITY);
        self
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }

    pub fn font(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }
}

pub fn btn(ui: &mut Ui, text: &str, opts: Btn) -> Response {
    let w = match opts.width {
        Some(x) if x.is_finite() => x,
        Some(_) => ui.available_width(),
        None => {
            let galley = ui.painter().layout_no_wrap(
                text.to_owned(),
                FontId::proportional(opts.font_size),
                opts.text_color,
            );
            (galley.size().x + 32.0).max(60.0)
        }
    };
    let sense = if opts.enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, opts.height), sense);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if opts.enabled { opts.fill } else { a(opts.fill, 0.45) };
        let fill = if opts.enabled && resp.is_pointer_button_down_on() {
            Color32::from_rgba_unmultiplied(
                (fill.r() as u16 + 18).min(255) as u8,
                (fill.g() as u16 + 18).min(255) as u8,
                (fill.b() as u16 + 18).min(255) as u8,
                fill.a(),
            )
        } else {
            fill
        };
        p.rect_filled(rect, cr(opts.radius), fill);
        if let Some(st) = opts.stroke {
            p.rect_stroke(rect, cr(opts.radius), Stroke::new(1.0, st), StrokeKind::Inside);
        }
        let tc = if opts.enabled { opts.text_color } else { a(opts.text_color, 0.5) };
        let mut font = FontId::proportional(opts.font_size);
        if opts.bold {
            font.size = opts.font_size;
        }
        let g = p.layout_no_wrap(text.to_owned(), font, tc);
        let pos = rect.center() - g.size() / 2.0;
        p.galley(pos, g, tc);
    }
    resp
}

pub fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) -> egui::InnerResponse<()> {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, STROKE))
        .corner_radius(cr(18))
        .inner_margin(egui::Margin::same(16))
        .show(ui, add)
}

#[allow(dead_code)]
pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, STROKE))
        .corner_radius(cr(18))
        .inner_margin(egui::Margin::same(16))
}

/// Kis kerek címke (pl. „Fut”).
pub fn pill_badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    let font = FontId::proportional(11.5);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), fg);
    let size = Vec2::new(galley.size().x + 16.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, cr(11), bg);
        let pos = rect.center() - galley.size() / 2.0;
        p.galley(pos, galley, fg);
    }
    resp
}

/// Kör alakú pont (állapotjelző).
pub fn dot(ui: &mut Ui, color: Color32, d: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(d, d), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().circle_filled(rect.center(), d / 2.0, color);
    }
    resp
}

/// Kapcsoló (be/ki).
pub fn toggle(ui: &mut Ui, on: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(46.0, 26.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let track = if on { ACCENT } else { STROKE };
        p.rect_filled(rect, cr(13), track);
        let knob_x = if on { rect.right() - 14.0 } else { rect.left() + 14.0 };
        p.circle_filled(Pos2::new(knob_x, rect.center().y), 10.0, if on { BG } else { TEXT_SECONDARY });
    }
    resp
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Icon {
    Back,
    ChevronDown,
    ChevronRight,
    Refresh,
    Plus,
    Close,
    Search,
    Rename,
    Delete,
    Copy,
    Send,
    Stop,
    Check,
    Warn,
    Folder,
    Menu,
    ArrowDown,
}

/// Ikon gomb (érinthető méretben).
pub fn icon_btn(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if resp.is_pointer_button_down_on() {
            p.circle_filled(rect.center(), size * 0.42, a(SURFACE_HIGH, 0.9));
        }
        paint_icon(p, rect.center(), size * 0.5, icon, color);
    }
    resp
}

pub fn paint_icon(p: &egui::Painter, c: Pos2, s: f32, icon: Icon, color: Color32) {
    let w = (s * 0.14).max(1.8);
    let st = Stroke::new(w, color);
    let h = s / 2.0;
    match icon {
        Icon::Back => {
            p.line_segment([c + Vec2::new(h * 0.55, -h * 0.75), c + Vec2::new(-h * 0.4, 0.0)], st);
            p.line_segment([c + Vec2::new(-h * 0.4, 0.0), c + Vec2::new(h * 0.55, h * 0.75)], st);
            p.line_segment([c + Vec2::new(h * 0.5, 0.0), c + Vec2::new(h * 0.95, 0.0)], st);
        }
        Icon::ChevronDown => {
            p.line_segment([c + Vec2::new(-h * 0.65, -h * 0.3), c + Vec2::new(0.0, h * 0.38)], st);
            p.line_segment([c + Vec2::new(0.0, h * 0.38), c + Vec2::new(h * 0.65, -h * 0.3)], st);
        }
        Icon::ChevronRight => {
            p.line_segment([c + Vec2::new(-h * 0.3, -h * 0.65), c + Vec2::new(h * 0.38, 0.0)], st);
            p.line_segment([c + Vec2::new(h * 0.38, 0.0), c + Vec2::new(-h * 0.3, h * 0.65)], st);
        }
        Icon::Refresh => {
            // Körív nyíllal.
            let r = h * 0.72;
            let mut pts = Vec::new();
            let start = -PI * 0.35;
            let sweep = PI * 1.55;
            let n = 18;
            for i in 0..=n {
                let ang = start + sweep * (i as f32 / n as f32);
                pts.push(c + Vec2::new(ang.cos() * r, ang.sin() * r));
            }
            p.add(egui::Shape::line(pts, st));
            let end = c + Vec2::new((start + sweep).cos() * r, (start + sweep).sin() * r);
            let dir = Vec2::new(-(start + sweep).sin(), (start + sweep).cos());
            let nrm = Vec2::new((start + sweep).cos(), (start + sweep).sin());
            p.line_segment([end, end - dir * h * 0.42 + nrm * h * 0.12], st);
            p.line_segment([end, end - dir * h * 0.42 - nrm * h * 0.42], st);
        }
        Icon::Plus => {
            p.line_segment([c + Vec2::new(-h * 0.7, 0.0), c + Vec2::new(h * 0.7, 0.0)], st);
            p.line_segment([c + Vec2::new(0.0, -h * 0.7), c + Vec2::new(0.0, h * 0.7)], st);
        }
        Icon::Close => {
            let d = h * 0.58;
            p.line_segment([c + Vec2::new(-d, -d), c + Vec2::new(d, d)], st);
            p.line_segment([c + Vec2::new(d, -d), c + Vec2::new(-d, d)], st);
        }
        Icon::Search => {
            let cc = c + Vec2::new(-h * 0.15, -h * 0.15);
            p.circle_stroke(cc, h * 0.52, st);
            p.line_segment([cc + Vec2::new(h * 0.38, h * 0.38), c + Vec2::new(h * 0.85, h * 0.85)], st);
        }
        Icon::Rename => {
            // Ceruza.
            let a1 = c + Vec2::new(-h * 0.72, h * 0.72);
            let b1 = c + Vec2::new(h * 0.42, -h * 0.62);
            p.line_segment([a1, b1], Stroke::new(w + 0.8, color));
            p.line_segment([c + Vec2::new(h * 0.2, -h * 0.78), c + Vec2::new(h * 0.68, -h * 0.34)], Stroke::new(w + 0.8, color));
            p.line_segment([c + Vec2::new(-h * 0.82, h * 0.82), c + Vec2::new(-h * 0.32, h * 0.72)], st);
        }
        Icon::Delete => {
            // Kuka.
            p.line_segment([c + Vec2::new(-h * 0.75, -h * 0.5), c + Vec2::new(h * 0.75, -h * 0.5)], st);
            p.line_segment([c + Vec2::new(-h * 0.28, -h * 0.5), c + Vec2::new(-h * 0.2, -h * 0.78)], st);
            p.line_segment([c + Vec2::new(-h * 0.2, -h * 0.78), c + Vec2::new(h * 0.2, -h * 0.78)], st);
            p.line_segment([c + Vec2::new(h * 0.2, -h * 0.78), c + Vec2::new(h * 0.28, -h * 0.5)], st);
            let body = Rect::from_min_max(c + Vec2::new(-h * 0.55, -h * 0.3), c + Vec2::new(h * 0.55, h * 0.8));
            p.rect_stroke(body, cr(2), st, StrokeKind::Inside);
            p.line_segment([c + Vec2::new(-h * 0.18, -h * 0.05), c + Vec2::new(-h * 0.18, h * 0.52)], st);
            p.line_segment([c + Vec2::new(h * 0.18, -h * 0.05), c + Vec2::new(h * 0.18, h * 0.52)], st);
        }
        Icon::Copy => {
            let r1 = Rect::from_min_max(c + Vec2::new(-h * 0.8, -h * 0.8), c + Vec2::new(h * 0.25, h * 0.25));
            let r2 = Rect::from_min_max(c + Vec2::new(-h * 0.25, -h * 0.25), c + Vec2::new(h * 0.8, h * 0.8));
            p.rect_stroke(r1, cr(2), st, StrokeKind::Inside);
            p.rect_stroke(r2, cr(2), st, StrokeKind::Inside);
        }
        Icon::Send => {
            let pts = vec![
                c + Vec2::new(0.0, -h * 0.72),
                c + Vec2::new(h * 0.68, h * 0.62),
                c + Vec2::new(0.0, h * 0.28),
                c + Vec2::new(-h * 0.68, h * 0.62),
            ];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Stop => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 0.62));
            p.rect_filled(r, cr(2), color);
        }
        Icon::Check => {
            p.line_segment([c + Vec2::new(-h * 0.65, 0.05 * h), c + Vec2::new(-h * 0.15, h * 0.52)], st);
            p.line_segment([c + Vec2::new(-h * 0.15, h * 0.52), c + Vec2::new(h * 0.7, -h * 0.5)], st);
        }
        Icon::Warn => {
            let pts = vec![
                c + Vec2::new(0.0, -h * 0.72),
                c + Vec2::new(h * 0.78, h * 0.62),
                c + Vec2::new(-h * 0.78, h * 0.62),
            ];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            let ink = BG;
            p.line_segment([c + Vec2::new(0.0, -h * 0.28), c + Vec2::new(0.0, h * 0.18)], Stroke::new(w, ink));
            p.circle_filled(c + Vec2::new(0.0, h * 0.42), w * 0.7, ink);
        }
        Icon::Folder => {
            let base = Rect::from_min_max(c + Vec2::new(-h * 0.85, -h * 0.35), c + Vec2::new(h * 0.85, h * 0.68));
            let tab = Rect::from_min_max(c + Vec2::new(-h * 0.85, -h * 0.62), c + Vec2::new(-h * 0.1, -h * 0.25));
            p.rect_filled(tab, cr(2), color);
            p.rect_filled(base, cr(3), color);
        }
        Icon::Menu => {
            for i in -1..=1 {
                let y = c.y + i as f32 * h * 0.38;
                p.line_segment([Pos2::new(c.x - h * 0.7, y), Pos2::new(c.x + h * 0.7, y)], st);
            }
        }
        Icon::ArrowDown => {
            p.line_segment([c + Vec2::new(0.0, -h * 0.72), c + Vec2::new(0.0, h * 0.42)], st);
            p.line_segment([c + Vec2::new(-h * 0.58, h * 0.02), c + Vec2::new(0.0, h * 0.6)], st);
            p.line_segment([c + Vec2::new(0.0, h * 0.6), c + Vec2::new(h * 0.58, h * 0.02)], st);
        }
    }
}

/// Köríves „pörgő” futó eszközhöz.
pub fn paint_spinner(p: &egui::Painter, c: Pos2, r: f32, color: Color32, phase: f32) {
    let start = phase * 2.0 * PI;
    let mut pts = Vec::new();
    for i in 0..=10 {
        let ang = start + (PI * 1.3) * (i as f32 / 10.0);
        pts.push(c + Vec2::new(ang.cos() * r, ang.sin() * r));
    }
    p.add(egui::Shape::line(pts, Stroke::new((r * 0.32).max(1.2), color)));
}

/// Felhő (becsült) szélesség: a tördeléshez.
#[allow(dead_code)]
pub fn galley_width(ui: &Ui, text: &str, font: FontId) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, TEXT_PRIMARY)
        .size()
        .x
}

pub fn center_text(p: &egui::Painter, center: Pos2, text: &str, size: f32, color: Color32) {
    p.text(center, Align2::CENTER_CENTER, text, FontId::proportional(size), color);
}
