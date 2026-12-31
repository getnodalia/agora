//! Messages as speech bubbles: this person's on the right in the app's tint, everyone else's on
//! the left beside their avatar.

use eframe::egui::{self, pos2, vec2, CornerRadius, Margin, Rect, Ui, UiBuilder};
use nodalia_theme::creator::Look;
use nodalia_theme::for_egui::color;

/// The widest a bubble grows, however wide the window is.
const WIDEST: f32 = 620.0;
/// Room left of this person's widest bubble, so it never reads as someone else's.
const OWN_SHARE: f32 = 0.82;
const ROUND: u8 = 16;
/// The corner that points at whoever is speaking, on the first bubble of their run.
const TAIL: u8 = 4;

/// The widest a bubble may be in `room` points.
pub fn cap(room: f32, own: bool) -> f32 {
    let share = if own { OWN_SHARE } else { 1.0 };
    (room * share).clamp(0.0, WIDEST)
}

/// Lays `add` out at most `cap` wide against the right edge `right`. The width it takes is only
/// known once it is drawn, so it is remembered under `id` and the frame redrawn when it changes.
pub fn at_right<R>(
    ui: &mut Ui,
    id: egui::Id,
    right: f32,
    cap: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let known = ui.data(|d| d.get_temp::<f32>(id));
    let width = known.unwrap_or(cap).min(cap);
    let max = Rect::from_min_size(
        pos2(right - width, ui.cursor().min.y),
        vec2(cap, ui.available_height().max(0.0)),
    );
    let shown = ui.scope_builder(UiBuilder::new().max_rect(max), add);
    let drawn = shown.response.rect.width();
    if known.is_none_or(|w| (w - drawn).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(id, drawn));
        ui.ctx().request_discard("bubble width");
    }
    shown
}

/// The bubble itself. `first` is the first message of a run from the same person.
pub fn frame(look: &Look, own: bool, first: bool) -> egui::Frame {
    let p = &look.palette;
    let mut radius = CornerRadius::same(ROUND);
    if first {
        if own {
            radius.ne = TAIL;
        } else {
            radius.nw = TAIL;
        }
    }
    egui::Frame::NONE
        .fill(color(if own { p.accent_subtle } else { p.control_bg }))
        .corner_radius(radius)
        .inner_margin(Margin::symmetric(12, 8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_bubbles_stop_short_of_the_left_edge_and_never_grow_past_the_widest() {
        assert!(cap(500.0, true) < cap(500.0, false));
        assert_eq!(cap(2000.0, true), WIDEST);
        assert_eq!(cap(-5.0, false), 0.0);
    }

    #[test]
    fn a_bubble_ends_on_the_right_edge_once_its_width_is_known() {
        let ctx = egui::Context::default();
        let mut rect = Rect::NOTHING;
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let shown = at_right(ui, egui::Id::unique("bubble"), 700.0, 400.0, |ui| {
                    ui.allocate_exact_size(vec2(120.0, 20.0), egui::Sense::hover());
                });
                rect = shown.response.rect;
            });
            output.textures_delta.clear();
        }
        assert!((rect.right() - 700.0).abs() < 0.6, "{rect:?}");
        assert!((rect.width() - 120.0).abs() < 0.6, "{rect:?}");
    }
}
