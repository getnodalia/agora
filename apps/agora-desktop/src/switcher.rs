// SPDX-License-Identifier: MIT OR Apache-2.0
//! The quick switcher (Ctrl+K): jump to a channel, a direct message or a person by typing a few
//! letters of the name.

use agora_core::roles::ChannelKind;
use egui::{pos2, vec2, CornerRadius, FontId, Key, Modifiers, RichText, Sense, TextEdit, Ui};
use nodalia_theme::creator::{self as cr, Look};
use nodalia_theme::font_size;
use nodalia_theme::for_egui::color;

use crate::app::{Action, Main};
use crate::i18n::{tr, trf};
use crate::model::peer_name;

/// Rows shown at most; typing narrows the list.
const MAX_ROWS: usize = 40;

struct Item {
    label: String,
    hint: String,
    group: &'static str,
    action: Action,
}

/// Whether every word of `query` appears in `text` (case-insensitive).
fn hit(text: &str, query: &str) -> bool {
    let text = text.to_lowercase();
    query
        .split_whitespace()
        .all(|w| text.contains(&w.to_lowercase()))
}

fn items(main: &Main, query: &str) -> Vec<Item> {
    let mut rooms: Vec<Item> = Vec::new();
    let mut direct: Vec<Item> = Vec::new();
    let mut people: Vec<Item> = Vec::new();
    let me = main.model.me.id;

    let (joined, dms) = main.model.sidebar();
    for c in joined {
        if !hit(&c.name, query) {
            continue;
        }
        let prefix = if c.kind == ChannelKind::Private {
            "🔒 "
        } else {
            "# "
        };
        rooms.push(Item {
            label: format!("{prefix}{}", c.name),
            hint: unread_hint(c.unread, c.mentions),
            group: "channel",
            action: Action::SelectChannel(c.id),
        });
    }
    for c in main.model.browsable() {
        if !hit(&c.name, query) {
            continue;
        }
        rooms.push(Item {
            label: format!("# {}", c.name),
            hint: tr("Join").to_string(),
            group: "channel",
            action: Action::JoinChannel(c.id),
        });
    }
    for c in dms {
        let name = peer_name(c);
        let username = c.peer.as_ref().map(|p| p.username.as_str()).unwrap_or("");
        if !hit(&format!("{name} {username}"), query) {
            continue;
        }
        direct.push(Item {
            label: name,
            hint: unread_hint(c.unread, c.mentions),
            group: "direct",
            action: Action::SelectChannel(c.id),
        });
    }
    // Someone with no conversation yet: opening it creates one.
    let talking: Vec<_> = main
        .model
        .sidebar()
        .1
        .iter()
        .filter_map(|c| c.peer.as_ref().map(|p| p.id))
        .collect();
    if let Some(list) = main
        .model
        .workspace
        .and_then(|w| main.model.members.get(&w))
    {
        for m in list {
            if m.user.id == me || talking.contains(&m.user.id) {
                continue;
            }
            if !hit(
                &format!("{} {}", m.user.display_name, m.user.username),
                query,
            ) {
                continue;
            }
            people.push(Item {
                label: m.user.display_name.clone(),
                hint: format!("@{}", m.user.username),
                group: "person",
                action: Action::OpenDirect(m.user.id),
            });
        }
    }
    let mut out = Vec::new();
    out.append(&mut rooms);
    out.append(&mut direct);
    out.append(&mut people);
    out.truncate(MAX_ROWS);
    out
}

fn unread_hint(unread: u32, mentions: u32) -> String {
    if mentions > 0 {
        trf("{} mentions", &[&mentions.to_string()])
    } else if unread > 0 {
        trf("{} unread", &[&unread.to_string()])
    } else {
        String::new()
    }
}

pub fn show(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    query: &mut String,
    selected: &mut usize,
    actions: &mut Vec<Action>,
    close: &mut bool,
) {
    let p = &look.palette;
    let before = query.clone();
    let response = cr::field_frame(look)
        .inner_margin(egui::Margin::symmetric(8, 0))
        .show(ui, |ui| {
            ui.add(
                TextEdit::singleline(query)
                    .frame(egui::Frame::NONE)
                    .hint_text(tr("Jump to a channel or a person"))
                    .align(egui::Align2::LEFT_CENTER)
                    .desired_width(ui.available_width()),
            )
        })
        .inner;
    if !response.has_focus() && ui.memory(|m| m.focused().is_none()) {
        response.request_focus();
    }
    if *query != before {
        *selected = 0;
    }
    let list = items(main, query.trim());
    let (down, up, enter) = ui.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::ArrowUp),
            i.consume_key(Modifiers::NONE, Key::Enter),
        )
    });
    if !list.is_empty() {
        if down {
            *selected = (*selected + 1) % list.len();
        }
        if up {
            *selected = (*selected + list.len() - 1) % list.len();
        }
    }
    *selected = (*selected).min(list.len().saturating_sub(1));
    ui.add_space(8.0);
    if list.is_empty() {
        ui.label(
            RichText::new(tr("Nothing matches."))
                .size(font_size::SMALL)
                .color(color(p.text_secondary)),
        );
        return;
    }
    let mut chosen = if enter { Some(*selected) } else { None };
    // egui sizes a scroller from the previous frame, so when the list grows (the query was
    // cleared) it would stay as short as the last, shorter list until the next input. Ask for the
    // height the content had and draw once more when it changes.
    let key = egui::Id::unique("switcher-list-height");
    let known: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(0.0);
    let out = egui::ScrollArea::vertical()
        .id_salt("switcher-list")
        .max_height(340.0)
        .min_scrolled_height(known.min(340.0))
        .show(ui, |ui| {
            let mut group = "";
            for (i, item) in list.iter().enumerate() {
                if item.group != group {
                    group = item.group;
                    let heading = match group {
                        "direct" => tr("Direct messages"),
                        "person" => tr("People"),
                        _ => tr("Channels"),
                    };
                    ui.add_space(if i == 0 { 0.0 } else { 6.0 });
                    ui.label(
                        RichText::new(heading)
                            .size(font_size::SMALL)
                            .color(color(p.text_secondary)),
                    );
                    ui.add_space(2.0);
                }
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
                if response.hovered() && ui.input(|s| s.pointer.delta() != egui::Vec2::ZERO) {
                    *selected = i;
                }
                if i == *selected {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), color(p.accent_subtle));
                    ui.scroll_to_rect(rect, None);
                }
                ui.painter().text(
                    pos2(rect.min.x + 10.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    truncate(&item.label, 44),
                    FontId::proportional(font_size::BODY),
                    color(p.text_primary),
                );
                if !item.hint.is_empty() {
                    ui.painter().text(
                        pos2(rect.max.x - 10.0, rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        truncate(&item.hint, 28),
                        FontId::proportional(font_size::SMALL),
                        color(p.text_secondary),
                    );
                }
                if response.clicked() {
                    chosen = Some(i);
                }
            }
        });
    if (out.content_size.y - known).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(key, out.content_size.y));
        ui.ctx().request_repaint();
    }
    if let Some(item) = chosen.and_then(|i| list.get(i)) {
        *close = true;
        actions.push(item.action.clone());
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{cut}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_must_match_in_any_order() {
        assert!(hit("Marta Iglesias", "igl mar"));
        assert!(!hit("Marta Iglesias", "luis"));
        assert!(hit("general", ""));
    }

    #[test]
    fn long_names_are_cut_on_a_character_boundary() {
        assert_eq!(truncate("ñandú", 10), "ñandú");
        assert_eq!(truncate("áéíóúáéíóú", 4), "áéí…");
    }
}
