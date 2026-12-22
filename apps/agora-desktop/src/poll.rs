// SPDX-License-Identifier: MIT OR Apache-2.0
//! Polls in a conversation. A poll is an encrypted message like any other; a vote is a reaction
//! with the number of its answer, which is why the server can count votes without knowing what
//! was asked.

use agora_core::content::{Poll, POLL_MARKS};
use agora_core::{ChannelId, MessageId, UserId};
use agora_protocol::{Message, Reaction};
use egui::{vec2, Align, CornerRadius, Layout, Margin, RichText, Sense, Stroke, Ui, UiBuilder};
use nodalia_theme::creator::{self as cr, Look};
use nodalia_theme::font_size;
use nodalia_theme::for_egui::color;

use crate::app::Action;
use crate::i18n::{tr, trf};
use crate::model::Model;
use crate::widgets::{icon, icon_button};

/// The answer a reaction votes for, when it is one of this poll's.
pub fn answer(poll: &Poll, emoji: &str) -> Option<usize> {
    POLL_MARKS
        .iter()
        .position(|m| *m == emoji)
        .filter(|i| *i < poll.options.len())
}

/// Who chose each answer, in the poll's order.
pub fn votes(poll: &Poll, reactions: &[Reaction]) -> Vec<Vec<UserId>> {
    let mut out = vec![Vec::new(); poll.options.len()];
    for r in reactions {
        if let Some(slot) = answer(poll, &r.emoji).and_then(|i| out.get_mut(i)) {
            slot.clone_from(&r.users);
        }
    }
    out
}

/// The marks to flip, in order, so that `me` chooses `option`: choosing it again takes the vote
/// back, and a poll with one answer moves the vote.
pub fn flips(poll: &Poll, reactions: &[Reaction], me: UserId, option: usize) -> Vec<&'static str> {
    let votes = votes(poll, reactions);
    let mine = |i: usize| votes.get(i).is_some_and(|v| v.contains(&me));
    let mut out: Vec<&'static str> = Vec::new();
    if !poll.multiple && !mine(option) {
        out.extend(
            (0..poll.options.len())
                .filter(|i| mine(*i))
                .filter_map(|i| POLL_MARKS.get(i)),
        );
    }
    if option < poll.options.len() {
        out.extend(POLL_MARKS.get(option));
    }
    out
}

/// The poll in its message.
pub fn card(
    ui: &mut Ui,
    model: &Model,
    look: &Look,
    message: &Message,
    poll: &Poll,
    actions: &mut Vec<Action>,
) {
    let p = &look.palette;
    let votes = votes(poll, &message.reactions);
    let mut voters: Vec<UserId> = votes.iter().flatten().copied().collect();
    voters.sort_unstable_by_key(|u| u.0);
    voters.dedup();
    let most = votes.iter().map(Vec::len).max().unwrap_or(0);
    let width = (ui.available_width() - 4.0).min(440.0);
    ui.add_space(2.0);
    ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
        egui::Frame::NONE
            .fill(color(p.surface_sunken))
            .stroke(Stroke::new(1.0, color(p.border_subtle)))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(width - 30.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal_top(|ui| {
                    icon(ui, "chart-bar", 18.0, color(p.accent_text));
                    ui.add(
                        egui::Label::new(
                            RichText::new(&poll.question)
                                .size(font_size::LARGE)
                                .strong()
                                .color(color(p.text_primary)),
                        )
                        .wrap(),
                    );
                });
                ui.add_space(2.0);
                for (i, option) in poll.options.iter().enumerate() {
                    let who = votes.get(i).map(Vec::as_slice).unwrap_or_default();
                    let row = Row {
                        option,
                        votes: who.len(),
                        voters: voters.len(),
                        mine: who.contains(&model.me.id),
                        leading: who.len() == most && most > 0,
                        multiple: poll.multiple,
                    };
                    let response = row.show(ui, look);
                    let clicked = response.clicked();
                    if !who.is_empty() {
                        response.on_hover_ui(|ui| {
                            ui.label(names(model, who));
                        });
                    }
                    if clicked {
                        actions.push(Action::Vote(message.id, i));
                    }
                }
                let people = match voters.len() {
                    0 => tr("No votes yet").to_string(),
                    1 => tr("1 person voted").to_string(),
                    n => trf("{} people voted", &[&n.to_string()]),
                };
                let kind = if poll.multiple {
                    tr("several answers allowed")
                } else {
                    tr("one answer each")
                };
                ui.label(
                    RichText::new(format!("{people} · {kind}"))
                        .size(font_size::CAPTION)
                        .color(color(p.text_secondary)),
                );
            });
    });
}

fn names(model: &Model, who: &[UserId]) -> String {
    let mut out: Vec<String> = who
        .iter()
        .take(12)
        .map(|id| {
            model
                .person(*id)
                .map_or_else(|| tr("Someone").to_string(), |u| u.display_name.clone())
        })
        .collect();
    if who.len() > out.len() {
        out.push("…".to_string());
    }
    out.join(", ")
}

struct Row<'a> {
    option: &'a str,
    votes: usize,
    voters: usize,
    mine: bool,
    leading: bool,
    multiple: bool,
}

impl Row<'_> {
    fn show(&self, ui: &mut Ui, look: &Look) -> egui::Response {
        let p = &look.palette;
        let width = ui.available_width();
        let share = self.votes as f32 / self.voters.max(1) as f32;
        let count = ui.painter().layout_no_wrap(
            format!("{} · {}%", self.votes, (share * 100.0).round() as u32),
            egui::FontId::proportional(font_size::SMALL),
            color(p.text_secondary),
        );
        let room = width - 34.0 - count.size().x - 20.0;
        let text = ui.painter().layout(
            self.option.to_string(),
            egui::FontId::proportional(font_size::BODY),
            color(p.text_primary),
            room.max(40.0),
        );
        let (rect, response) = ui.allocate_exact_size(
            vec2(width, (text.size().y + 14.0).max(34.0)),
            Sense::click(),
        );
        let corners = CornerRadius::same(10);
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            corners,
            color(if response.hovered() {
                p.control_bg_hover
            } else {
                p.surface_raised
            }),
        );
        if self.votes > 0 {
            let mut bar = rect;
            bar.set_width((width * share).max(20.0));
            let fill = if self.leading {
                color(p.accent_subtle)
            } else {
                color(p.control_track).gamma_multiply(0.4)
            };
            painter.rect_filled(bar, corners, fill);
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect,
                corners,
                Stroke::new(2.0, color(p.border_focus)),
                egui::StrokeKind::Inside,
            );
        }
        // Round for one answer, square for several, as everywhere.
        let mark = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 18.0, rect.center().y),
            vec2(16.0, 16.0),
        );
        let round = CornerRadius::same(if self.multiple { 5 } else { 8 });
        if self.mine {
            painter.rect_filled(mark, round, color(p.accent_default));
            if let Some(check) = nodalia_theme::icons::get("check") {
                nodalia_theme::icons::paint(
                    painter,
                    mark.shrink(2.5),
                    check,
                    nodalia_theme::icons::Style::bold(color(p.text_on_accent)),
                );
            }
        } else {
            painter.rect_stroke(
                mark,
                round,
                Stroke::new(1.5, color(p.text_tertiary)),
                egui::StrokeKind::Inside,
            );
        }
        painter.galley(
            egui::pos2(rect.left() + 34.0, rect.center().y - text.size().y / 2.0),
            text,
            color(p.text_primary),
        );
        painter.galley(
            egui::pos2(
                rect.right() - 10.0 - count.size().x,
                rect.center().y - count.size().y / 2.0,
            ),
            count,
            color(p.text_secondary),
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                if self.multiple {
                    egui::Role::CheckBox
                } else {
                    egui::Role::RadioButton
                },
                true,
                self.mine,
                self.option,
            )
        });
        response
    }
}

// --- Making one ----------------------------------------------------------------------------------

/// The poll being written.
#[derive(Clone, Debug)]
pub struct Draft {
    pub channel: ChannelId,
    pub thread: Option<MessageId>,
    question: String,
    options: Vec<String>,
    multiple: bool,
    /// Which field takes the keyboard next: the question is 0, the answers follow.
    focus: Option<usize>,
}

impl Draft {
    pub fn new(channel: ChannelId, thread: Option<MessageId>) -> Draft {
        Draft {
            channel,
            thread,
            question: String::new(),
            options: vec![String::new(); 2],
            multiple: false,
            focus: Some(0),
        }
    }

    fn poll(&self) -> Poll {
        Poll {
            question: self.question.trim().to_string(),
            options: self
                .options
                .iter()
                .map(|o| o.trim().to_string())
                .filter(|o| !o.is_empty())
                .collect(),
            multiple: self.multiple,
        }
    }

    /// Keep one empty answer at the end while there is room, so there is always where to write.
    fn grow(&mut self) {
        if self.options.len() < POLL_MARKS.len()
            && self.options.last().is_some_and(|o| !o.trim().is_empty())
        {
            self.options.push(String::new());
        }
    }
}

/// The dialog. `true` when it should close.
pub fn edit(ui: &mut Ui, look: &Look, draft: &mut Draft, actions: &mut Vec<Action>) -> bool {
    let p = &look.palette;
    let label = |ui: &mut Ui, text: &str| {
        ui.add_space(6.0);
        ui.label(
            RichText::new(text)
                .size(font_size::SMALL)
                .color(color(p.text_secondary)),
        );
    };
    let field = |ui: &mut Ui, text: &mut String, hint: &str, width: f32| {
        cr::field_frame(look)
            .inner_margin(Margin::symmetric(8, 0))
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(text)
                        .frame(egui::Frame::NONE)
                        .hint_text(hint)
                        .char_limit(200)
                        .align(egui::Align2::LEFT_CENTER)
                        .desired_width(width - 18.0),
                )
            })
            .inner
    };
    let width = ui.available_width();
    label(ui, tr("Question"));
    let question = field(
        ui,
        &mut draft.question,
        tr("What do you want to ask?"),
        width,
    );
    // Enter goes on to the next field.
    let focus = draft.focus.take();
    let mut next = None;
    let mut keys = |ui: &Ui, response: &egui::Response, at: usize| {
        if focus == Some(at) {
            response.request_focus();
            response.scroll_to_me(None);
        }
        if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            next = Some(at + 1);
        }
    };
    keys(ui, &question, 0);
    label(ui, tr("Answers"));
    let mut remove = None;
    let removable = draft.options.len() > 2;
    egui::ScrollArea::vertical()
        .id_salt("poll-answers")
        .max_height(320.0)
        .show(ui, |ui| {
            for (i, option) in draft.options.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let hint = trf("Answer {}", &[&(i + 1).to_string()]);
                    let room = if removable { width - 38.0 } else { width };
                    let answer = field(ui, option, &hint, room);
                    keys(ui, &answer, i + 1);
                    if removable
                        && icon_button(ui, look, "close", tr("Remove this answer"), false).clicked()
                    {
                        remove = Some(i);
                    }
                });
            }
        });
    if let Some(i) = remove {
        draft.options.remove(i);
    }
    draft.grow();
    draft.focus = next.filter(|at| *at <= draft.options.len());
    ui.add_space(8.0);
    ui.checkbox(&mut draft.multiple, tr("People can choose several answers"));
    ui.add_space(16.0);
    let mut close = false;
    let poll = draft.poll();
    let text = poll.text();
    ui.scope_builder(UiBuilder::new(), |ui| {
        ui.allocate_ui_with_layout(
            vec2(width, 32.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                let send = cr::primary_button(ui, look, tr("Send poll"), text.is_some()).clicked();
                if let (true, Some(text)) = (send, text) {
                    actions.push(Action::SendPoll {
                        channel: draft.channel,
                        thread: draft.thread,
                        text,
                    });
                }
                close = cr::secondary_button(ui, look, tr("Cancel"), true).clicked();
            },
        );
    });
    close
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    fn poll(multiple: bool) -> Poll {
        Poll {
            question: "Lunch?".into(),
            options: vec!["Soup".into(), "Rice".into(), "Salad".into()],
            multiple,
        }
    }

    fn reaction(emoji: &str, users: &[i64]) -> Reaction {
        Reaction {
            emoji: emoji.into(),
            count: users.len() as u32,
            users: users.iter().map(|u| UserId(*u)).collect(),
        }
    }

    #[test]
    fn votes_are_counted_and_other_reactions_are_not() {
        let reactions = [
            reaction("②", &[1, 2]),
            reaction("👍", &[3]),
            // The poll has three answers: a mark beyond them is just a reaction.
            reaction("⑨", &[4]),
        ];
        let v = votes(&poll(false), &reactions);
        assert_eq!(v[0].len(), 0);
        assert_eq!(v[1], vec![UserId(1), UserId(2)]);
        assert_eq!(answer(&poll(false), "⑨"), None);
        assert_eq!(answer(&poll(false), "👍"), None);
    }

    #[test]
    fn one_answer_moves_the_vote_and_several_add_to_it() {
        let me = UserId(1);
        let reactions = [reaction("②", &[1, 2])];
        assert_eq!(flips(&poll(false), &reactions, me, 0), ["②", "①"]);
        assert_eq!(flips(&poll(true), &reactions, me, 0), ["①"]);
        // Choosing the same answer again takes the vote back.
        assert_eq!(flips(&poll(false), &reactions, me, 1), ["②"]);
        assert_eq!(flips(&poll(false), &[], me, 2), ["③"]);
        assert!(flips(&poll(false), &[], me, 7).is_empty());
    }

    #[test]
    fn a_draft_always_has_room_for_one_more_answer_up_to_ten() {
        let mut draft = Draft::new(ChannelId(1), None);
        draft.question = "Lunch?".into();
        assert_eq!(draft.poll().text(), None, "a poll needs two answers");
        for i in 0..20 {
            if let Some(last) = draft.options.last_mut() {
                *last = format!("Dish {i}");
            }
            if let Some(first) = draft.options.first_mut() {
                *first = "Dish".into();
            }
            draft.grow();
        }
        assert_eq!(draft.options.len(), POLL_MARKS.len());
        let text = draft.poll().text().unwrap();
        assert_eq!(Poll::parse(&text), Some(draft.poll()));
    }
}
