//! The launcher's look, in the style of Ultim@te Race Pro's menus: a dark, rust-brown ground
//! with brushed streaks, frames of teal-grey metal with rounded corners around dark panels,
//! salmon text, amber for what is chosen, a red chrome title and a chequered flag on Play.
//! All of it is drawn here: no picture, font or other file of the game goes into the launcher.

use launcher::Look;
use launcher::egui::text::{LayoutJob, TextFormat};
use launcher::egui::{
    self, Color32, CornerRadius, FontId, Frame, Galley, Margin, Painter, Pos2, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, Vec2, pos2, vec2,
};
use std::sync::Arc;

/// The ground: rust brown, darker to the right and downwards.
const RUST_LIGHT: Color32 = Color32::from_rgb(92, 54, 34);
const RUST_DARK: Color32 = Color32::from_rgb(26, 15, 11);
/// Inside a frame: almost black, a little warm.
const INSIDE: Color32 = Color32::from_rgb(22, 14, 12);
/// The metal of the frames: light edge, body, dark edge.
const METAL_LIGHT: Color32 = Color32::from_rgb(170, 214, 206);
const METAL: Color32 = Color32::from_rgb(104, 150, 144);
const METAL_DARK: Color32 = Color32::from_rgb(36, 60, 60);
/// Text: salmon, its outline dark red; dimmer for notes.
const TEXT: Color32 = Color32::from_rgb(246, 200, 172);
const TEXT_DIM: Color32 = Color32::from_rgb(176, 140, 122);
const OUTLINE: Color32 = Color32::from_rgb(60, 14, 8);
/// What is chosen: the amber of the game's ticked boxes.
const AMBER: Color32 = Color32::from_rgb(236, 150, 46);
const AMBER_HOT: Color32 = Color32::from_rgb(255, 196, 96);
/// Text on amber.
const INK: Color32 = Color32::from_rgb(34, 16, 6);
/// The title's chrome red.
const RED: Color32 = Color32::from_rgb(196, 28, 22);
const RED_DARK: Color32 = Color32::from_rgb(96, 8, 6);

pub struct GameLook;

impl Look for GameLook {
    fn window_size(&self) -> ([f32; 2], [f32; 2]) {
        ([800.0, 600.0], [660.0, 500.0])
    }

    fn install(&self, ctx: &egui::Context) {
        let mut style = (*ctx.global_style()).clone();
        style.visuals = egui::Visuals::dark();
        let v = &mut style.visuals;
        v.override_text_color = Some(TEXT);
        v.panel_fill = RUST_DARK;
        v.window_fill = INSIDE;
        v.window_stroke = Stroke::new(2.0, METAL);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(6);
        v.extreme_bg_color = Color32::from_rgb(14, 9, 8);
        v.faint_bg_color = INSIDE;
        v.hyperlink_color = AMBER_HOT;
        v.error_fg_color = self.error_colour();
        v.warn_fg_color = AMBER_HOT;
        v.selection.bg_fill = AMBER;
        v.selection.stroke = Stroke::new(1.0, INK);
        let w = &mut v.widgets;
        for (wv, fill, stroke, text) in [
            (&mut w.noninteractive, INSIDE, alpha(METAL, 120), TEXT),
            (&mut w.inactive, Color32::from_rgb(44, 30, 26), METAL, TEXT),
            (&mut w.hovered, Color32::from_rgb(64, 42, 32), AMBER_HOT, Color32::WHITE),
            (&mut w.active, AMBER, AMBER_HOT, INK),
            (&mut w.open, Color32::from_rgb(64, 42, 32), AMBER, TEXT),
        ] {
            wv.bg_fill = fill;
            wv.weak_bg_fill = fill;
            wv.bg_stroke = Stroke::new(1.0, stroke);
            wv.fg_stroke = Stroke::new(1.5, text);
            wv.corner_radius = CornerRadius::same(3);
            wv.expansion = 0.0;
        }
        use egui::FontFamily::{Monospace, Proportional};
        for (s, size, family) in [
            (TextStyle::Small, 12.0, Proportional),
            (TextStyle::Body, 15.0, Proportional),
            (TextStyle::Button, 15.0, Proportional),
            (TextStyle::Heading, 22.0, Proportional),
            (TextStyle::Monospace, 14.0, Monospace),
        ] {
            style.text_styles.insert(s, FontId::new(size, family));
        }
        ctx.set_global_style(style);
    }

    fn background(&self, painter: &Painter, rect: Rect) {
        // rust brown, lightest at the upper left
        let mut mesh = egui::Mesh::default();
        let mid = lerp(RUST_LIGHT, RUST_DARK, 0.55);
        mesh.colored_vertex(rect.left_top(), RUST_LIGHT);
        mesh.colored_vertex(rect.right_top(), mid);
        mesh.colored_vertex(rect.right_bottom(), RUST_DARK);
        mesh.colored_vertex(rect.left_bottom(), mid);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(Shape::mesh(mesh));

        // brushed streaks, leaning a little: a fixed pseudo-random pattern (same every frame)
        let mut seed = 0x2f6b_1d35u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32
        };
        let (w, h) = (rect.width(), rect.height());
        for _ in 0..220 {
            let x = rect.left() + next() * w;
            let y = rect.top() + next() * h;
            let len = 30.0 + next() * 160.0;
            let light = next() < 0.45;
            let a = (6.0 + next() * 16.0) as u8;
            let c = if light {
                Color32::from_rgba_unmultiplied(255, 200, 150, a)
            } else {
                Color32::from_rgba_unmultiplied(0, 0, 0, a + 10)
            };
            let width = 1.0 + next() * 2.5;
            painter.line_segment(
                [pos2(x, y), pos2(x + len, y - len * 0.18)],
                Stroke::new(width, c),
            );
        }

        // the big rounded metal curve of the game's menu screens, down the left and along
        // the bottom, faint behind everything
        let r = 46.0;
        let path = rounded_corner_path(
            pos2(rect.left() + 18.0, rect.top() + 70.0),
            pos2(rect.right() - 18.0, rect.bottom() - 18.0),
            r,
        );
        painter.add(Shape::line(path.clone(), Stroke::new(7.0, alpha(METAL_DARK, 150))));
        painter.add(Shape::line(path, Stroke::new(2.0, alpha(METAL, 90))));
    }

    fn header(&self, ui: &mut Ui, title: &str, version: &str) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::hover());
        let p = ui.painter();

        // the title in red chrome, outlined, as the game's screen titles
        let size = 36.0;
        let text = title.to_uppercase();
        let at = pos2(rect.left() + 8.0, rect.top() + 4.0);
        let g = layout(p, &text, size, RED, false);
        // a metal plate behind it, open to the right like the game's title corner
        let plate = Rect::from_min_size(
            at - vec2(10.0, 6.0),
            vec2(g.size().x + 34.0, g.size().y + 12.0),
        );
        metal_frame(p, plate, 12.0, alpha(INSIDE, 150));
        chrome_text(p, at, &text, size);

        // right: "launcher" and the version
        let what = layout(p, "LAUNCHER", 14.0, TEXT_DIM, true);
        let ver = layout(p, &format!("v{version}"), 14.0, AMBER, true);
        let y = rect.top() + 14.0;
        let vx = rect.right() - ver.size().x - 6.0;
        outlined(p, pos2(vx, y), &ver, OUTLINE);
        outlined(p, pos2(vx - what.size().x - 8.0, y), &what, OUTLINE);
    }

    fn tab(&self, ui: &mut Ui, text: &str, size: Vec2, on: bool) -> Response {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let hot = response.hovered() && ui.is_enabled();
        let p = ui.painter();
        // the game's tabs: metal frames rounded at the top
        let fill = if on {
            Color32::from_rgb(70, 40, 24)
        } else if hot {
            alpha(INSIDE, 235)
        } else {
            alpha(INSIDE, 190)
        };
        let corners = CornerRadius {
            nw: 9,
            ne: 9,
            sw: 2,
            se: 2,
        };
        p.rect_filled(rect, corners, fill);
        p.rect_stroke(rect, corners, Stroke::new(3.0, METAL_DARK), StrokeKind::Inside);
        let edge = if on {
            AMBER
        } else if hot {
            METAL_LIGHT
        } else {
            METAL
        };
        p.rect_stroke(rect.shrink(1.5), corners, Stroke::new(1.0, edge), StrokeKind::Inside);
        let colour = if on {
            AMBER_HOT
        } else if hot {
            Color32::WHITE
        } else {
            TEXT
        };
        let g = layout(p, &text.to_uppercase(), 14.0, colour, true);
        outlined(p, rect.center() - g.size() / 2.0, &g, OUTLINE);
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    fn panel(&self, painter: &Painter, rect: Rect) {
        metal_frame(painter, rect, 12.0, alpha(INSIDE, 215));
    }

    fn section(&self, ui: &mut Ui, text: &str) {
        ui.add_space(4.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let p = ui.painter();
        // a row of the game's option lists: the name, a teal line under it
        let g = layout(p, text, 16.0, TEXT, true);
        outlined(p, pos2(rect.left() + 4.0, rect.center().y - g.size().y / 2.0), &g, OUTLINE);
        let y = rect.bottom() - 1.0;
        p.hline(rect.left()..=rect.right(), y, Stroke::new(1.0, METAL));
        p.hline(rect.left()..=rect.right(), y + 1.0, Stroke::new(1.0, alpha(Color32::BLACK, 160)));
        ui.add_space(4.0);
    }

    fn note(&self, ui: &mut Ui, text: &str) {
        ui.label(RichText::new(text).size(13.5).color(TEXT_DIM));
    }

    fn button(&self, ui: &mut Ui, text: &str) -> Response {
        let g = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(15.0), TEXT);
        let (rect, response) = ui.allocate_exact_size(vec2(g.size().x + 32.0, 28.0), Sense::click());
        let enabled = ui.is_enabled();
        let hot = response.hovered() && enabled;
        let down = hot && response.is_pointer_button_down_on();
        let p = ui.painter();
        let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
        let fill = if down {
            AMBER
        } else if hot {
            Color32::from_rgb(64, 40, 28)
        } else {
            Color32::from_rgb(36, 24, 20)
        };
        bevel(p, rect, 5.0, dim(fill), down);
        let colour = if down {
            INK
        } else if hot {
            AMBER_HOT
        } else {
            TEXT
        };
        let g = layout(p, text, 15.0, dim(colour), false);
        let at = rect.center() - g.size() / 2.0;
        if down {
            p.galley(at, g, INK);
        } else {
            outlined(p, at, &g, OUTLINE);
        }
        if enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }

    fn big_button(&self, ui: &mut Ui, text: &str, size: Vec2, main: bool) -> Response {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let enabled = ui.is_enabled();
        let hot = response.hovered() && enabled;
        let down = hot && response.is_pointer_button_down_on();
        let p = ui.painter();
        let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
        let fill = match (main, hot) {
            (true, false) => AMBER,
            (true, true) => AMBER_HOT,
            (false, false) => Color32::from_rgb(36, 24, 20),
            (false, true) => Color32::from_rgb(64, 40, 28),
        };
        bevel(p, rect, 8.0, dim(fill), down);
        let mut text_left = rect.center().x;
        if main {
            // a chequered flag at the left end, as the game's "go" button
            let cell = (rect.height() * 0.16).round().max(4.0);
            let flag = Rect::from_min_size(
                pos2(rect.left() + 14.0, rect.center().y - cell * 2.0),
                vec2(cell * 4.0, cell * 4.0),
            );
            chequered(p, flag, cell, dim(INK), dim(Color32::from_rgb(250, 236, 214)));
            text_left = (rect.center().x + flag.right()) / 2.0 + 6.0;
        }
        let colour = match (main, hot) {
            (true, _) => INK,
            (false, true) => AMBER_HOT,
            (false, false) => TEXT,
        };
        let g = layout(p, &text.to_uppercase(), size.y * 0.42, dim(colour), true);
        let at = pos2(text_left - g.size().x / 2.0, rect.center().y - g.size().y / 2.0);
        if main {
            // heavier: drawn twice, a little apart
            p.galley(at, g.clone(), INK);
            p.galley(at + vec2(0.8, 0.0), g, INK);
        } else {
            outlined(p, at, &g, OUTLINE);
        }
        if enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }

    fn dialog_title(&self, ui: &mut Ui, text: &str) {
        ui.label(RichText::new(text.to_uppercase()).size(19.0).italics().color(AMBER_HOT));
    }

    fn dialog_frame(&self, ctx: &egui::Context) -> Frame {
        Frame::popup(&ctx.global_style())
            .fill(INSIDE)
            .stroke(Stroke::new(3.0, METAL))
            .corner_radius(10)
            .inner_margin(Margin::same(18))
    }

    fn error_colour(&self) -> Color32 {
        Color32::from_rgb(255, 96, 80)
    }

    /// Right of the metal curve's corner at the lower left (`background`).
    fn status_inset(&self) -> f32 {
        48.0
    }
}

fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Text laid out on one line; `italic` leaning as the game's menu text.
fn layout(p: &Painter, text: &str, size: f32, colour: Color32, italic: bool) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    job.append(
        text,
        0.0,
        TextFormat {
            font_id: FontId::proportional(size),
            color: colour,
            italics: italic,
            ..Default::default()
        },
    );
    p.layout_job(job)
}

/// A galley with a dark outline around it, as all of the game's menu text.
fn outlined(p: &Painter, at: Pos2, g: &Arc<Galley>, outline: Color32) {
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (1.0, 1.0)] {
        p.galley_with_override_text_color(at + vec2(dx, dy), g.clone(), outline);
    }
    p.galley(at, g.clone(), Color32::WHITE);
}

/// The title as the game's screen titles: red chrome with a black outline, light above the
/// middle and dark below it.
fn chrome_text(p: &Painter, at: Pos2, text: &str, size: f32) {
    let g = layout(p, text, size, RED, false);
    let o = 2.0;
    for (dx, dy) in [
        (-o, 0.0),
        (o, 0.0),
        (0.0, -o),
        (0.0, o),
        (-o, -o),
        (o, -o),
        (-o, o),
        (o, o),
        (o + 1.0, o + 1.0),
    ] {
        p.galley_with_override_text_color(at + vec2(dx, dy), g.clone(), Color32::BLACK);
    }
    // bands from light to dark, top to bottom: the same text clipped to each band (the
    // letters' ink starts below the galley's top, so the bands follow the ink's height)
    let (x0, x1) = (at.x - 4.0, at.x + g.size().x + 4.0);
    let ink_top = at.y + g.size().y * 0.22;
    let ink_h = g.size().y * 0.58;
    let bands = [
        (0.00, 0.18, Color32::from_rgb(255, 150, 140)),
        (0.18, 0.50, RED),
        (0.50, 0.56, Color32::from_rgb(70, 6, 4)),
        (0.56, 1.00, RED_DARK),
    ];
    for (k, (a, b, colour)) in bands.into_iter().enumerate() {
        let top = if k == 0 { at.y - 4.0 } else { ink_top + ink_h * a };
        let bottom = if k == bands.len() - 1 { at.y + g.size().y + 4.0 } else { ink_top + ink_h * b };
        let clip = Rect::from_min_max(pos2(x0, top), pos2(x1, bottom));
        let band = p.with_clip_rect(clip);
        // a little bolder: twice, half a point apart
        band.galley_with_override_text_color(at, g.clone(), colour);
        band.galley_with_override_text_color(at + vec2(0.6, 0.0), g.clone(), colour);
    }
}

/// A frame of the game's teal metal: a dark rim, the metal, a light inner edge, `fill` inside.
fn metal_frame(p: &Painter, rect: Rect, radius: f32, fill: Color32) {
    let r = radius as u8;
    p.rect_filled(rect, r, fill);
    p.rect_stroke(rect, r, Stroke::new(1.0, Color32::BLACK), StrokeKind::Outside);
    p.rect_stroke(rect, r, Stroke::new(5.0, METAL), StrokeKind::Inside);
    p.rect_stroke(rect, r, Stroke::new(1.5, METAL_LIGHT), StrokeKind::Inside);
    p.rect_stroke(rect.shrink(5.0), r.saturating_sub(4), Stroke::new(1.0, METAL_DARK), StrokeKind::Outside);
}

/// A raised button: `fill`, light above and left, dark below and right (the other way when
/// `down`), in a thin metal rim.
fn bevel(p: &Painter, rect: Rect, radius: f32, fill: Color32, down: bool) {
    let r = radius as u8;
    p.rect_filled(rect, r, fill);
    let (hi, lo) = if down {
        (alpha(Color32::BLACK, 150), alpha(Color32::WHITE, 70))
    } else {
        (alpha(Color32::WHITE, 70), alpha(Color32::BLACK, 150))
    };
    let inner = rect.shrink(2.0);
    p.hline(inner.left() + radius..=inner.right() - radius, inner.top(), Stroke::new(1.5, hi));
    p.vline(inner.left(), inner.top() + radius..=inner.bottom() - radius, Stroke::new(1.5, hi));
    p.hline(inner.left() + radius..=inner.right() - radius, inner.bottom(), Stroke::new(1.5, lo));
    p.vline(inner.right(), inner.top() + radius..=inner.bottom() - radius, Stroke::new(1.5, lo));
    p.rect_stroke(rect, r, Stroke::new(2.0, METAL), StrokeKind::Inside);
    p.rect_stroke(rect, r, Stroke::new(1.0, Color32::BLACK), StrokeKind::Outside);
}

/// A chequered square, slightly waving like a flag.
fn chequered(p: &Painter, rect: Rect, cell: f32, dark: Color32, light: Color32) {
    let n = (rect.width() / cell).round() as usize;
    for c in 0..n {
        for r in 0..n {
            let x = rect.left() + c as f32 * cell;
            let wave = |x: f32| ((x - rect.left()) / rect.width() * std::f32::consts::PI).sin() * cell * 0.35;
            let y = rect.top() + r as f32 * cell;
            let colour = if (c + r) % 2 == 0 { dark } else { light };
            let (x0, x1) = (x, x + cell);
            p.add(Shape::convex_polygon(
                vec![
                    pos2(x0, y - wave(x0)),
                    pos2(x1, y - wave(x1)),
                    pos2(x1, y + cell - wave(x1)),
                    pos2(x0, y + cell - wave(x0)),
                ],
                colour,
                Stroke::NONE,
            ));
        }
    }
}

/// Points along a line down from `top_left`, round the lower left corner with radius `r`,
/// then right to `bottom_right`.
fn rounded_corner_path(top_left: Pos2, bottom_right: Pos2, r: f32) -> Vec<Pos2> {
    let mut v = vec![top_left];
    let centre = pos2(top_left.x + r, bottom_right.y - r);
    for k in 0..=12 {
        let a = std::f32::consts::FRAC_PI_2 * k as f32 / 12.0;
        v.push(pos2(centre.x - r * a.cos(), centre.y + r * a.sin()));
    }
    v.push(bottom_right);
    v
}

/// The window's icon: a red "@" in an amber ring on rust brown.
pub fn icon() -> egui::IconData {
    const N: usize = 64;
    let mut rgba = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5 - 32.0, y as f32 + 0.5 - 32.0);
            let d = (fx * fx + fy * fy).sqrt();
            let t = (x + y) as f32 / (2 * N) as f32;
            let mut px = lerp(RUST_LIGHT, RUST_DARK, t);
            // a chequered flag in the ring's middle
            if d < 17.0 {
                let c = ((x / 6) + (y / 6)) % 2 == 0;
                px = if c { INK } else { Color32::from_rgb(250, 236, 214) };
            }
            // the ring: metal outside, amber inside
            if (17.0..23.0).contains(&d) {
                px = AMBER;
            } else if (23.0..29.0).contains(&d) {
                px = if fy < 0.0 { METAL_LIGHT } else { METAL };
            } else if (29.0..31.0).contains(&d) {
                px = METAL_DARK;
            }
            let a = if d < 31.5 { 255 } else { 0 };
            rgba[(y * N + x) * 4..][..4].copy_from_slice(&[px.r(), px.g(), px.b(), a]);
        }
    }
    egui::IconData {
        rgba,
        width: N as u32,
        height: N as u32,
    }
}
