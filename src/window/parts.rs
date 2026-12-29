//! The controls of the window: rows, switches, lists, buttons. They only draw and say what was clicked.
use super::look::{Look, WINDOWS, icon};
use egui::{Align2, Color32, CornerRadius, CursorIcon, Galley, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, Role, pos2, vec2};
use std::sync::Arc;

/// Where a row is in its section. Mac and Linux join them into one box.
#[derive(Clone, Copy, PartialEq)]
pub struct Place {
    pub first: bool,
    pub last: bool,
}

pub fn layout(ui: &Ui, text: &str, font: egui::FontId, color: Color32, width: f32, lines: usize) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
    job.wrap.max_rows = lines;
    job.wrap.break_anywhere = lines == 1;
    ui.ctx().fonts_mut(|f| f.layout_job(job))
}

/// The ring that shows where the keyboard is.
pub fn ring(ui: &Ui, look: &Look, r: &Response, radius: u8) {
    if r.has_focus() {
        ui.painter().rect_stroke(r.rect.expand(1.0), CornerRadius::same(radius + 1), Stroke::new(2.0, look.text), StrokeKind::Outside);
    }
}

fn shade(ui: &Ui, r: &Response, from: Color32, to: Color32) -> Color32 {
    let t = ui.ctx().animate_bool_with_time(r.id.with("hover"), r.hovered() || r.has_focus(), 0.15);
    from.lerp_to_gamma(to, t)
}

/// One color over another, for a control that lies on a card.
pub fn over(below: Color32, above: Color32) -> Color32 {
    below.blend(above)
}

pub fn heading(ui: &mut Ui, look: &Look, text: &str) {
    ui.add_space(20.0);
    let g = layout(ui, text, look.strong(14.0), look.text, ui.available_width(), 1);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y), Sense::hover());
    ui.painter().galley(r.min, g, look.text);
    ui.add_space(8.0);
}

/// A title, one sentence, and one control at the right.
#[expect(clippy::too_many_arguments)]
pub fn row(ui: &mut Ui, look: &Look, picture: &str, title: &str, text: &str, control_width: f32, place: Place, control: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    let left = if WINDOWS { 56.0 } else { 16.0 };
    let room = (width - left - control_width - 32.0).max(80.0);
    let title = layout(ui, title, look.font(14.0), look.text, room, 2);
    let text = layout(ui, text, look.font(12.0), look.quiet, room, 4);
    let high = title.size().y + if text.is_empty() { 0.0 } else { text.size().y + 1.0 };
    let least = if WINDOWS { 68.0 } else { 56.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(width, (high + 24.0).max(least).ceil()), Sense::hover());
    let r = look.card_radius;
    let corners = if WINDOWS {
        CornerRadius::same(r)
    } else {
        CornerRadius { nw: if place.first { r } else { 0 }, ne: if place.first { r } else { 0 }, sw: if place.last { r } else { 0 }, se: if place.last { r } else { 0 } }
    };
    ui.painter().rect_filled(rect, corners, look.card);
    if WINDOWS {
        ui.painter().text(pos2(rect.left() + 28.0, rect.center().y), Align2::CENTER_CENTER, picture, look.icon(20.0), look.text);
    } else if !place.last {
        ui.painter().hline(rect.x_range().shrink(16.0), rect.bottom(), Stroke::new(1.0, look.line));
    }
    let top = rect.center().y - high / 2.0;
    let under = top + title.size().y + 1.0;
    ui.painter().galley(pos2(rect.left() + left, top), title, look.text);
    ui.painter().galley(pos2(rect.left() + left, under), text, look.quiet);
    let inner = Rect::from_min_max(pos2(rect.right() - control_width - 16.0, rect.top()), pos2(rect.right() - 16.0, rect.bottom()));
    let mut child = ui.new_child(UiBuilder::new().max_rect(inner).layout(egui::Layout::right_to_left(egui::Align::Center)));
    control(&mut child);
    if WINDOWS {
        ui.add_space(look.row_gap);
    }
}

pub fn switch(ui: &mut Ui, look: &Look, name: &str, on: bool) -> bool {
    let size = if WINDOWS { vec2(40.0, 20.0) } else { vec2(42.0, 24.0) };
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Switch, true, on, name));
    let t = ui.ctx().animate_bool_with_time(r.id, on, 0.12);
    let p = ui.painter();
    let round = (size.y / 2.0) as u8;
    let ground = look.control.lerp_to_gamma(look.accent, t);
    p.rect_filled(rect, round, ground);
    if WINDOWS && t < 1.0 {
        p.rect_stroke(rect, round, Stroke::new(1.0, look.quiet.gamma_multiply(1.0 - t)), StrokeKind::Inside);
    }
    let small = if WINDOWS { if r.hovered() { 7.0 } else { 6.0 } } else { size.y / 2.0 - 2.0 };
    let edge = size.y / 2.0;
    let x = egui::lerp(rect.left() + edge..=rect.right() - edge, t);
    let knob = if WINDOWS { look.quiet.lerp_to_gamma(look.on_accent, t) } else { Color32::WHITE };
    p.circle_filled(pos2(x, rect.center().y), small, knob);
    ring(ui, look, &r, round);
    if WINDOWS {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(if on { "On" } else { "Off" }).font(look.font(14.0)).color(look.text));
    }
    r.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A button as wide as its text, but at least `least`.
pub fn button(ui: &mut Ui, look: &Look, picture: &str, text: &str, main: bool, least: f32) -> Response {
    let color = if main { look.on_accent } else { look.text };
    let g = layout(ui, text, look.font(14.0), color, 400.0, 1);
    let icon_wide = if picture.is_empty() { 0.0 } else { 24.0 };
    let size = vec2((g.size().x + icon_wide + 24.0).max(least), 32.0);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    let ground = if main { shade(ui, &r, look.accent, look.accent.gamma_multiply(0.9)) } else { shade(ui, &r, look.control, over(look.control, look.hover)) };
    ui.painter().rect_filled(rect, look.radius, ground);
    let x = rect.center().x - (g.size().x + icon_wide) / 2.0;
    if !picture.is_empty() {
        ui.painter().text(pos2(x + 8.0, rect.center().y), Align2::CENTER_CENTER, picture, look.icon(16.0), color);
    }
    ui.painter().galley(pos2(x + icon_wide, rect.center().y - g.size().y / 2.0), g, color);
    ring(ui, look, &r, look.radius);
    r
}

/// Only an icon, with its name in a tip.
pub fn icon_button(ui: &mut Ui, look: &Look, picture: &str, name: &str, color: Color32) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    ui.painter().rect_filled(rect, look.radius, shade(ui, &r, look.control, over(look.control, look.hover)));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, picture, look.icon(16.0), color);
    ring(ui, look, &r, look.radius);
    r.on_hover_text(name)
}

/// A list that opens. Gives the value that was chosen.
pub fn choose(ui: &mut Ui, look: &Look, name: &str, list: &[(&'static str, &'static str)], now: &str, width: f32) -> Option<&'static str> {
    let shown = list.iter().find(|c| c.0 == now).map_or("", |c| c.1);
    let (rect, r) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, format!("{name}: {shown}")));
    ui.painter().rect_filled(rect, look.radius, shade(ui, &r, look.control, over(look.control, look.hover)));
    let g = layout(ui, shown, look.font(14.0), look.text, width - 44.0, 1);
    ui.painter().galley(pos2(rect.left() + 12.0, rect.center().y - g.size().y / 2.0), g, look.text);
    ui.painter().text(pos2(rect.right() - 18.0, rect.center().y), Align2::CENTER_CENTER, icon::DOWN, look.icon(12.0), look.quiet);
    ring(ui, look, &r, look.radius);
    let mut chosen = None;
    let frame = egui::Frame::new().fill(look.popup).corner_radius(look.popup_radius).inner_margin(4).shadow(egui::Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(if look.dark { 90 } else { 40 }),
    });
    let high = ui.ctx().content_rect().height() - 40.0;
    egui::Popup::from_toggle_button_response(&r).frame(frame).width(width).gap(4.0).align(egui::RectAlign::BOTTOM_START).show(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        egui::ScrollArea::vertical().max_height(high).show(ui, |ui| {
            for (value, text) in list {
                let wide = (width - 8.0).max(ui.available_width());
                let (rect, r) = ui.allocate_exact_size(vec2(wide, 32.0), Sense::click());
                r.widget_info(|| WidgetInfo::selected(Role::ListBoxOption, true, *value == now, *text));
                if r.hovered() || r.has_focus() || *value == now {
                    ui.painter().rect_filled(rect, look.popup_radius.saturating_sub(4), look.hover);
                }
                if *value == now {
                    if WINDOWS {
                        let bar = Rect::from_center_size(pos2(rect.left() + 1.5, rect.center().y), vec2(3.0, 16.0));
                        ui.painter().rect_filled(bar, 1.5, look.accent);
                    }
                    r.scroll_to_me_once(ui);
                }
                let g = layout(ui, text, look.font(14.0), look.text, wide - 20.0, 1);
                ui.painter().galley(pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0), g, look.text);
                if r.clicked() {
                    chosen = Some(*value);
                    ui.close();
                }
            }
        });
    });
    chosen.filter(|c| *c != now)
}

trait ScrollOnce {
    fn scroll_to_me_once(&self, ui: &Ui);
}

impl ScrollOnce for Response {
    /// Brings the chosen one into view when the list opens, and not again while the person scrolls.
    fn scroll_to_me_once(&self, ui: &Ui) {
        let id = self.id.with("seen");
        let frame = ui.ctx().cumulative_frame_nr();
        let last: Option<u64> = ui.data(|d| d.get_temp(id));
        if last.is_none_or(|l| l + 2 < frame) {
            self.scroll_to_me(Some(egui::Align::Center));
        }
        ui.data_mut(|d| d.insert_temp(id, frame));
    }
}

/// From 0 to `most` in steps of 10. Gives the value while it moves, and whether it was let go.
pub fn slider(ui: &mut Ui, look: &Look, name: &str, value: u32, most: u32, width: f32) -> Option<(u32, bool)> {
    let (rect, r) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click_and_drag());
    r.widget_info(|| WidgetInfo::slider(true, value as f64, name));
    let id = r.id.with("value");
    let held: Option<u32> = ui.data(|d| d.get_temp(id));
    let mut now = held.unwrap_or(value);
    let before = now;
    let mut done = false;
    let line = rect.x_range().shrink(10.0);
    if let Some(p) = r.interact_pointer_pos() {
        let t = ((p.x - line.min) / line.span()).clamp(0.0, 1.0);
        now = (t * most as f32 / 10.0).round() as u32 * 10;
        done = r.drag_stopped() || r.clicked();
    }
    if r.has_focus() {
        use egui::Key;
        ui.memory_mut(|m| m.set_focus_lock_filter(r.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
        let (less, more) = ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
        if less || more {
            now = if more { (now + 10).min(most) } else { now.saturating_sub(10) };
            done = true;
        }
    }
    let p = ui.painter();
    let y = rect.center().y;
    let x = line.min + line.span() * now as f32 / most as f32;
    let thick = |a: f32, b: f32| Rect::from_min_max(pos2(a, y - 2.0), pos2(b, y + 2.0));
    p.rect_filled(thick(line.min, line.max), 2.0, over(look.control, look.hover));
    p.rect_filled(thick(line.min, x), 2.0, look.accent);
    let (big, small) = if WINDOWS { (10.0, if r.hovered() { 7.0 } else { 6.0 }) } else { (10.0, 0.0) };
    p.circle_filled(pos2(x, y), big, if WINDOWS && look.dark { Color32::from_gray(0x45) } else { Color32::WHITE });
    if WINDOWS {
        p.circle_filled(pos2(x, y), small, look.accent);
    } else {
        p.circle_stroke(pos2(x, y), big, Stroke::new(1.0, look.line));
    }
    ring(ui, look, &r, 4);
    if done {
        ui.data_mut(|d| d.remove::<u32>(id));
    } else if r.dragged() {
        ui.data_mut(|d| d.insert_temp(id, now));
    }
    (done || now != before).then_some((now, done))
}

/// One page in the sidebar.
pub fn menu_row(ui: &mut Ui, look: &Look, picture: &str, text: &str, chosen: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), look.menu_row), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::ListBoxOption, true, chosen, text));
    let full = cfg!(target_os = "macos") && chosen;
    let color = if full { Color32::WHITE } else { look.text };
    let ground = if full {
        look.accent
    } else if chosen {
        look.selected
    } else {
        shade(ui, &r, Color32::TRANSPARENT, look.hover)
    };
    let radius = if WINDOWS { look.radius } else { 8 };
    ui.painter().rect_filled(rect, radius, ground);
    if WINDOWS && chosen {
        ui.painter().rect_filled(Rect::from_center_size(pos2(rect.left() + 1.5, rect.center().y), vec2(3.0, 16.0)), 1.5, look.accent);
    }
    ui.painter().text(pos2(rect.left() + 20.0, rect.center().y), Align2::CENTER_CENTER, picture, look.icon(16.0), color);
    ui.painter().text(pos2(rect.left() + 40.0, rect.center().y), Align2::LEFT_CENTER, text, look.font(14.0), color);
    ring(ui, look, &r, radius);
    r.clicked()
}

pub fn line(ui: &mut Ui, look: &Look) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, look.line));
}

pub fn search(ui: &mut Ui, look: &Look, hint: &str, text: &mut String) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), if cfg!(target_os = "macos") { 28.0 } else { 32.0 }), Sense::hover());
    ui.painter().rect_filled(rect, look.radius, look.control);
    ui.painter().text(pos2(rect.left() + 18.0, rect.center().y), Align2::CENTER_CENTER, icon::SEARCH, look.icon(14.0), look.quiet);
    let right = if text.is_empty() { 8.0 } else { 32.0 };
    let inner = Rect::from_min_max(pos2(rect.left() + 32.0, rect.top()), pos2(rect.right() - right, rect.bottom()));
    let edit = egui::TextEdit::singleline(text)
        .hint_text(egui::RichText::new(hint).font(look.font(14.0)).color(look.quiet))
        .font(look.font(14.0))
        .text_color(look.text)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .align(egui::Align2::LEFT_CENTER)
        .min_size(inner.size())
        .desired_width(inner.width());
    let r = ui.put(inner, edit);
    if r.has_focus() && WINDOWS {
        ui.painter().hline(rect.x_range().shrink(2.0), rect.bottom() - 1.0, Stroke::new(2.0, look.accent));
    }
    if !text.is_empty() {
        let at = Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), Vec2::splat(24.0));
        let x = ui.interact(at, ui.scope_id().with("clear"), Sense::click());
        x.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Clear the search"));
        ui.painter().text(at.center(), Align2::CENTER_CENTER, icon::DISMISS, look.icon(12.0), if x.hovered() { look.text } else { look.quiet });
        if x.clicked() {
            text.clear();
            r.request_focus();
        }
    }
    r
}

/// A picture that fills `rect`, with round corners.
pub fn picture(ui: &Ui, rect: Rect, id: egui::TextureId, radius: u8, tint: Color32) {
    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    ui.painter().add(egui::epaint::RectShape::filled(rect, CornerRadius::same(radius), tint).with_texture(id, whole));
}

pub fn empty(ui: &mut Ui, look: &Look, title: &str, text: &str) {
    let width = ui.available_width();
    ui.add_space((ui.available_height() * 0.38 - 30.0).max(24.0));
    for (t, font, color, wide) in [(title, look.strong(20.0), look.text, width), (text, look.font(14.0), look.quiet, 360.0)] {
        let g = layout(ui, t, font, color, wide.min(width), 4);
        let (r, _) = ui.allocate_exact_size(vec2(width, g.size().y + 4.0), Sense::hover());
        ui.painter().galley(pos2(r.center().x - g.size().x / 2.0, r.top()), g, color);
    }
}
