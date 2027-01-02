// SPDX-License-Identifier: MIT OR Apache-2.0
//! Integration notices in a conversation. Those that arrive together from one integration make
//! one card with a line each, so a busy repository does not push the people's messages away.
//! Clicking a line shows it whole.

use agora_protocol::IntegrationNotice;
use egui::{
    pos2, vec2, Align, Align2, CornerRadius, FontId, Id, Layout, Rect, RichText, Sense, Shape,
    Stroke, Ui, UiBuilder,
};
use nodalia_theme::creator::{self as cr, Look};
use nodalia_theme::for_egui::color;
use nodalia_theme::{font_size, Palette};

use crate::formats::clock;
use crate::i18n::{tr, trf};
use crate::widgets::icon;

/// The widest a card gets, however wide the conversation is.
const MAX_WIDTH: f32 = 640.0;
const ROW: f32 = 28.0;

/// What a line's mark says at a glance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Failed,
    Pushed,
    Done,
    Other,
}

/// A notice as a line: what happened, and the rest of it on one line.
pub fn line(notice: &IntegrationNotice) -> (String, String) {
    let mut parts = notice.text.lines().map(str::trim).filter(|l| !l.is_empty());
    let headline = parts.next().unwrap_or_default().to_string();
    let detail = parts
        .map(|l| l.trim_start_matches('•').trim_start())
        .collect::<Vec<_>>()
        .join(" · ");
    (headline, detail)
}

/// Read from the words the server writes; anything else gets the plain mark.
pub fn mark(headline: &str) -> Mark {
    let words = headline.to_lowercase();
    let has = |w: &str| words.split(' ').any(|x| x == w);
    if has("failed") || words.contains("timed out") {
        Mark::Failed
    } else if has("pushed") {
        Mark::Pushed
    } else if has("merged") || has("approved") || words.starts_with("released ") {
        Mark::Done
    } else {
        Mark::Other
    }
}

/// Whether `next` goes in the same card as `first`: the same integration, saying something
/// about the same thing.
pub fn joins(first: &IntegrationNotice, next: &IntegrationNotice) -> bool {
    first.integration_id == next.integration_id && first.channel_id == next.channel_id
}

fn paint_mark(ui: &Ui, p: &Palette, center: egui::Pos2, mark: Mark) {
    let (ink, fill) = match mark {
        Mark::Failed => (p.status_danger_fg, p.status_danger_bg),
        Mark::Pushed => (p.accent_text, p.accent_subtle),
        Mark::Done => (p.status_success_fg, p.status_success_bg),
        Mark::Other => (p.text_tertiary, p.control_bg_hover),
    };
    let painter = ui.painter();
    painter.circle_filled(center, 9.0, color(fill));
    let stroke = Stroke::new(1.8, color(ink));
    let at = |x: f32, y: f32| center + vec2(x, y);
    match mark {
        Mark::Failed => {
            painter.line_segment([at(-3.0, -3.0), at(3.0, 3.0)], stroke);
            painter.line_segment([at(3.0, -3.0), at(-3.0, 3.0)], stroke);
        }
        Mark::Pushed => {
            painter.line_segment([at(0.0, 4.0), at(0.0, -4.0)], stroke);
            painter.add(Shape::line(
                vec![at(-3.5, -0.5), at(0.0, -4.0), at(3.5, -0.5)],
                stroke,
            ));
        }
        Mark::Done => {
            painter.add(Shape::line(
                vec![at(-4.0, 0.0), at(-1.0, 3.0), at(4.0, -3.0)],
                stroke,
            ));
        }
        Mark::Other => {
            painter.circle_filled(center, 2.5, color(ink));
        }
    }
}

/// The name over a card: the repository when every notice is about the same one.
fn subject(run: &[&IntegrationNotice]) -> Option<String> {
    let title = run.first()?.title.clone()?;
    run.iter()
        .all(|n| n.title.as_deref() == Some(title.as_str()))
        .then_some(title)
}

fn one_line(
    ui: &Ui,
    job_text: &str,
    font: FontId,
    ink: egui::Color32,
    width: f32,
) -> (std::sync::Arc<egui::Galley>, f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(job_text.to_owned(), font, ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let galley = ui.painter().layout_job(job);
    let used = galley.size().x;
    (galley, used)
}

/// Draw one card for `run`, notices of one integration in the order they came.
pub fn card(ui: &mut Ui, look: &Look, run: &[&IntegrationNotice]) -> Option<Rect> {
    let first = run.first()?;
    let p = &look.palette;
    let subject = subject(run);
    ui.add_space(8.0);
    let room = ui.available_rect_before_wrap();
    let left = room.left() + 62.0;
    let width = (room.right() - 16.0 - left).clamp(0.0, MAX_WIDTH);
    let area = Rect::from_min_size(pos2(left, room.top()), vec2(width, f32::INFINITY));
    let drawn = ui
        .scope_builder(
            UiBuilder::new()
                .max_rect(area)
                .layout(Layout::top_down(Align::Min))
                .id_salt(("notices", first.id)),
            |ui| {
                cr::island(look)
                    .inner_margin(10)
                    .stroke(Stroke::new(1.0, color(p.border_subtle)))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        // Lines of text, not of controls: no minimum height.
                        ui.scope(|ui| {
                            ui.spacing_mut().interact_size.y = 0.0;
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&first.integration_name)
                                            .strong()
                                            .color(color(p.text_primary)),
                                    )
                                    .truncate(),
                                );
                                if let Some(subject) = &subject {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(subject).color(color(p.text_secondary)),
                                        )
                                        .truncate(),
                                    );
                                }
                                if run.len() > 1 {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(trf(
                                                "{} notices",
                                                &[&run.len().to_string()],
                                            ))
                                            .size(font_size::CAPTION)
                                            .color(color(p.text_tertiary)),
                                        )
                                        .truncate(),
                                    );
                                }
                            });
                            ui.horizontal(|ui| {
                                icon(ui, "lock", 11.0, color(p.text_tertiary));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(tr("Not end-to-end encrypted"))
                                            .size(font_size::CAPTION)
                                            .color(color(p.text_tertiary)),
                                    )
                                    .truncate(),
                                );
                            });
                        });
                        ui.add_space(2.0);
                        for notice in run {
                            row(ui, look, notice, subject.is_none());
                        }
                    })
                    .response
                    .rect
            },
        )
        .inner;
    ui.advance_cursor_after_rect(Rect::from_min_max(
        room.min,
        pos2(room.right(), drawn.bottom()),
    ));
    Some(drawn)
}

fn row(ui: &mut Ui, look: &Look, notice: &IntegrationNotice, name_subject: bool) {
    let p = &look.palette;
    let (mut headline, detail) = line(notice);
    if headline.is_empty() {
        headline = notice.title.clone().unwrap_or_default();
    } else if name_subject {
        if let Some(title) = &notice.title {
            headline = format!("{title}: {headline}");
        }
    }
    let open_id = Id::unique(("notice-open", notice.id));
    let open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    let response = ui.interact(rect, open_id.with("row"), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), color(p.control_bg_hover));
    }
    paint_mark(
        ui,
        p,
        pos2(rect.left() + 12.0, rect.center().y),
        mark(&headline),
    );
    let time = ui.painter().text(
        pos2(rect.right() - 6.0, rect.center().y),
        Align2::RIGHT_CENTER,
        clock(notice.created_at),
        FontId::proportional(font_size::CAPTION),
        color(p.text_tertiary),
    );
    let start = rect.left() + 28.0;
    let room = time.left() - 10.0 - start;
    let (title, used) = one_line(
        ui,
        &headline,
        FontId::new(font_size::SMALL, look.strong.clone()),
        color(p.text_primary),
        room,
    );
    ui.painter().galley(
        pos2(start, rect.center().y - title.size().y / 2.0),
        title,
        color(p.text_primary),
    );
    if !detail.is_empty() && room - used > 40.0 {
        let (rest, _) = one_line(
            ui,
            &detail,
            FontId::proportional(font_size::SMALL),
            color(p.text_secondary),
            room - used - 10.0,
        );
        ui.painter().galley(
            pos2(start + used + 10.0, rect.center().y - rest.size().y / 2.0),
            rest,
            color(p.text_secondary),
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, headline.as_str()));
    if response.clicked() {
        ui.data_mut(|d| d.insert_temp(open_id, !open));
    }
    if open {
        egui::Frame::NONE
            .inner_margin(egui::Margin {
                left: 28,
                right: 6,
                top: 2,
                bottom: 6,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(
                    egui::Label::new(RichText::new(&notice.text).color(color(p.text_primary)))
                        .wrap()
                        .selectable(true),
                );
                if let Some(url) = &notice.url {
                    ui.hyperlink_to(tr("Open"), url);
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_protocol::IntegrationKind;

    fn notice(id: i64, integration: i64, text: &str) -> IntegrationNotice {
        IntegrationNotice {
            id,
            integration_id: integration,
            channel_id: agora_core::ChannelId(1),
            integration_name: "GitHub".into(),
            kind: IntegrationKind::GitHub,
            title: Some("getnodalia/celdas".into()),
            text: text.into(),
            url: None,
            created_at: 0,
        }
    }

    #[test]
    fn a_notice_reads_as_one_line() {
        let push = notice(
            1,
            1,
            "ana pushed 4 commits to main\n• Fix the grid\n• Add a test\n\n… and 1 more",
        );
        assert_eq!(
            line(&push),
            (
                "ana pushed 4 commits to main".into(),
                "Fix the grid · Add a test · … and 1 more".into()
            )
        );
        assert_eq!(line(&notice(2, 1, "")), (String::new(), String::new()));
    }

    #[test]
    fn the_mark_says_what_happened() {
        assert_eq!(mark("CI failed on main"), Mark::Failed);
        assert_eq!(mark("Release timed out on main"), Mark::Failed);
        assert_eq!(mark("ana pushed 1 commit to main"), Mark::Pushed);
        assert_eq!(mark("ana merged pull request #3: x"), Mark::Done);
        assert_eq!(mark("Released 0.3.0 (v0.3.0)"), Mark::Done);
        assert_eq!(mark("ana opened issue #2: it failedly"), Mark::Other);
    }

    #[test]
    fn only_one_integration_shares_a_card() {
        let a = notice(1, 1, "x");
        assert!(joins(&a, &notice(2, 1, "y")));
        assert!(!joins(&a, &notice(3, 2, "y")));
    }

    #[test]
    fn a_very_long_notice_stays_inside_the_conversation() {
        let ctx = egui::Context::default();
        let look = Look::new(*nodalia_theme::Mode::Light.palette());
        let long = notice(
            1,
            1,
            &format!("ana pushed 1 commit to {}", "x".repeat(4000)),
        );
        for width in [360.0, 1400.0] {
            let mut card_rect = None;
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 600.0))),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    card_rect = card(ui, &look, &[&long]);
                });
                out.textures_delta.clear();
            }
            let rect = card_rect.expect("a card");
            assert!(rect.right() <= width, "{width}: {rect:?}");
            assert!(rect.width() <= MAX_WIDTH + 1.0, "{width}: {rect:?}");
        }
    }
}
