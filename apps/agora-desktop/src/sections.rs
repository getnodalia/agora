// SPDX-License-Identifier: MIT OR Apache-2.0
//! The sections of the rail besides the conversation: what is new, mentions, saved messages,
//! files and calls. Each has a short sidebar to narrow it to one conversation.
//!
//! Messages are end-to-end encrypted, so mentions and files are found among what this device has
//! decrypted; the server cannot list them.

use agora_core::content::{self, Attachment, Content};
use agora_core::{ChannelId, ChannelKind};
use agora_protocol::{Channel, Message};
use egui::{RichText, Ui};
use nodalia_theme::creator::{self as cr, Look};
use nodalia_theme::enterprise::{self as ent, shell, Count, Row};
use nodalia_theme::font_size;
use nodalia_theme::for_egui::color;

use crate::app::{Action, Main};
use crate::formats::date;
use crate::i18n::{tr, trf};
use crate::model::{peer_name, Model};
use crate::widgets::badge;

/// What the rail shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Chat,
    Mentions,
    Saved,
    Files,
    Calls,
}

impl Section {
    /// In the rail's order.
    pub const ALL: [Section; 5] = [
        Section::Chat,
        Section::Mentions,
        Section::Saved,
        Section::Files,
        Section::Calls,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Chat => tr("Chat"),
            Section::Mentions => tr("Mentions"),
            Section::Saved => tr("Saved"),
            Section::Files => tr("Files"),
            Section::Calls => tr("Calls"),
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Section::Chat => "comment",
            Section::Mentions => "bell",
            Section::Saved => "bookmark",
            Section::Files => "file",
            Section::Calls => "headphones",
        }
    }
}

/// The rail's sections, with what waits in each.
pub fn rail_items(model: &Model) -> [shell::RailItem<'static>; 5] {
    let (unread, mentions) = model
        .workspace
        .map_or((0, 0), |ws| model.workspace_unread(ws));
    let calls = calls_here(model).len();
    Section::ALL.map(|section| shell::RailItem {
        icon: section.icon(),
        label: section.label(),
        badge: match section {
            Section::Chat => unread,
            Section::Mentions => mentions,
            Section::Calls => u32::try_from(calls).unwrap_or(u32::MAX),
            Section::Saved | Section::Files => 0,
        },
    })
}

/// The workspace's conversations, rooms first.
fn conversations(model: &Model) -> Vec<&Channel> {
    let (rooms, direct) = model.sidebar();
    rooms.into_iter().chain(direct).collect()
}

/// A conversation's name as it is read: "#general", or the person's name.
pub fn place(model: &Model, channel: ChannelId) -> String {
    model
        .channel_info(channel)
        .map(|c| {
            if c.kind == ChannelKind::Direct {
                peer_name(c)
            } else {
                format!("#{}", c.name)
            }
        })
        .unwrap_or_default()
}

fn channel_icon(c: &Channel) -> &'static str {
    match c.kind {
        ChannelKind::Direct => "user",
        ChannelKind::Private => "lock",
        _ => "hash",
    }
}

/// The calls going on in the current workspace, with who is in each, in a fixed order.
fn calls_here(model: &Model) -> Vec<(ChannelId, Vec<String>)> {
    conversations(model)
        .iter()
        .filter_map(|c| {
            let people = model.calls.get(&c.id).filter(|p| !p.is_empty())?;
            let names = people
                .iter()
                .map(|p| {
                    model
                        .person(p.user_id)
                        .map_or_else(|| tr("Someone").to_string(), |u| u.display_name.clone())
                })
                .collect();
            Some((c.id, names))
        })
        .collect()
}

/// The section's sidebar: everything, or one conversation.
pub fn sidebar(ui: &mut Ui, main: &Main, look: &Look, actions: &mut Vec<Action>) {
    shell::side_title(ui, look, main.section.label(), None);
    egui::ScrollArea::vertical()
        .id_salt(("section-sidebar", main.section.label()))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let all = Row::new(tr("All conversations"))
                .icon("inbox")
                .selected(main.filter.is_none())
                .show(ui, look);
            if all.clicked() {
                actions.push(Action::Filter(None));
            }
            ui.add_space(8.0);
            for c in conversations(&main.model) {
                let name = place(&main.model, c.id);
                let mut row = Row::new(&name)
                    .icon(channel_icon(c))
                    .selected(main.filter == Some(c.id));
                if main.section == Section::Calls {
                    let in_call = main.model.calls.get(&c.id).map_or(0, Vec::len);
                    row = row.count(Count::Strong(u32::try_from(in_call).unwrap_or(u32::MAX)));
                }
                if row.show(ui, look).clicked() {
                    actions.push(Action::Filter(Some(c.id)));
                }
            }
        });
}

/// Only what is in the chosen conversation, or everything.
fn filtered<'a>(main: &Main, messages: &'a [Message]) -> impl Iterator<Item = &'a Message> {
    let filter = main.filter;
    messages
        .iter()
        .filter(move |m| filter.is_none_or(|c| m.channel_id == c))
}

fn quiet(ui: &mut Ui, look: &Look, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).color(color(look.palette.text_secondary))).wrap());
}

/// The section's page.
pub fn page(ui: &mut Ui, main: &mut Main, look: &Look, actions: &mut Vec<Action>) {
    match main.section {
        Section::Chat => inbox(ui, main, look, actions),
        Section::Mentions => mentions(ui, main, look, actions),
        Section::Saved => saved(ui, main, look, actions),
        Section::Files => files(ui, main, look, actions),
        Section::Calls => calls(ui, main, look, actions),
    }
}

/// Everything with something unread, mentions first.
pub fn unread(model: &Model) -> Vec<&Channel> {
    let mut list: Vec<&Channel> = conversations(model)
        .into_iter()
        .filter(|c| c.unread > 0 || c.mentions > 0)
        .collect();
    list.sort_by_key(|c| std::cmp::Reverse((c.mentions, c.unread)));
    list
}

fn inbox(ui: &mut Ui, main: &Main, look: &Look, actions: &mut Vec<Action>) {
    shell::page(
        ui,
        look,
        "inbox",
        tr("Everything new"),
        tr("The conversations with messages you have not read."),
        |ui| {
            let list = unread(&main.model);
            if list.is_empty() {
                quiet(ui, look, tr("You are up to date."));
                return;
            }
            shell::card(ui, look, |ui| {
                for c in list {
                    let detail = if c.unread == 1 {
                        tr("1 new message").to_string()
                    } else {
                        trf("{} new messages", &[&c.unread.to_string()])
                    };
                    let name = place(&main.model, c.id);
                    let row = shell::list_row(
                        ui,
                        look,
                        ("unread", c.id.0),
                        channel_icon(c),
                        &name,
                        &detail,
                        |ui| {
                            if c.mentions > 0 {
                                badge(ui, look, c.mentions, true);
                            } else {
                                badge(ui, look, c.unread, false);
                            }
                        },
                    );
                    if row.clicked() {
                        actions.push(Action::SelectChannel(c.id));
                    }
                }
            });
        },
    );
}

fn messages_page(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    (salt, title, subtitle, empty): (&str, &str, &str, &str),
    messages: Option<&[Message]>,
    remove: Option<(&str, &dyn Fn(agora_core::MessageId) -> Action)>,
    actions: &mut Vec<Action>,
) {
    shell::page(ui, look, salt, title, subtitle, |ui| {
        let Some(messages) = messages else {
            ui.spinner();
            return;
        };
        let shown: Vec<Message> = filtered(main, messages).cloned().collect();
        if shown.is_empty() {
            quiet(ui, look, empty);
            return;
        }
        shell::card(ui, look, |ui| {
            crate::view::message_rows(ui, main, look, &shown, empty, remove, actions);
        });
    });
}

fn mentions(ui: &mut Ui, main: &Main, look: &Look, actions: &mut Vec<Action>) {
    messages_page(
        ui,
        main,
        look,
        (
            "mentions",
            tr("Mentions"),
            tr("Messages that name you, among those this computer has read."),
            tr("Nobody has mentioned you here yet."),
        ),
        main.mentions.as_deref(),
        None,
        actions,
    );
}

fn saved(ui: &mut Ui, main: &Main, look: &Look, actions: &mut Vec<Action>) {
    messages_page(
        ui,
        main,
        look,
        (
            "saved",
            tr("Saved messages"),
            tr("Only you can see this list."),
            tr("Nothing saved yet. Save a message to find it here, only you can see this list."),
        ),
        Some(&main.model.saved),
        Some((tr("Remove"), &|id| Action::SetSaved(id, false))),
        actions,
    );
}

/// The file a message carries, if any.
pub fn attachment(message: &Message) -> Option<Attachment> {
    if message.deleted {
        return None;
    }
    match content::parse(&message.body) {
        Content::File { attachment, .. } => Some(attachment),
        _ => None,
    }
}

/// What kind of file it is, from its name: "PDF", "PNG".
pub fn kind(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, ext)| ext)
        .filter(|ext| !ext.is_empty() && ext.len() <= 5)
        .map_or_else(|| tr("File").to_string(), str::to_uppercase)
}

/// One row per file, with where and who, and a button to save it.
pub fn file_rows(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    messages: &[&Message],
    with_place: bool,
    actions: &mut Vec<Action>,
) {
    for m in messages {
        let Some(file) = attachment(m) else {
            continue;
        };
        let size = content::human_size(file.size);
        let detail = if with_place {
            format!(
                "{} · {size} · {} · {} · {}",
                kind(&file.name),
                place(&main.model, m.channel_id),
                m.author.display_name,
                date(m.created_at),
            )
        } else {
            format!("{} · {size} · {}", kind(&file.name), date(m.created_at))
        };
        let mut save = false;
        let row = shell::list_row(
            ui,
            look,
            ("file", m.id.0),
            "file",
            &file.name,
            &detail,
            |ui| {
                save = ent::icon_button(ui, look, "arrow-down", tr("Save file"), false).clicked();
            },
        );
        if save {
            actions.push(Action::SaveFile(file));
        } else if row.clicked() {
            actions.push(Action::OpenResult((*m).clone()));
        }
    }
}

fn files(ui: &mut Ui, main: &Main, look: &Look, actions: &mut Vec<Action>) {
    shell::page(
        ui,
        look,
        "files",
        tr("Files"),
        tr("The newest files among the messages this computer has read."),
        |ui| {
            let Some(messages) = main.files.as_deref() else {
                ui.spinner();
                return;
            };
            let shown: Vec<&Message> = filtered(main, messages)
                .filter(|m| attachment(m).is_some())
                .collect();
            if shown.is_empty() {
                quiet(ui, look, tr("No files here yet."));
                return;
            }
            shell::card(ui, look, |ui| {
                file_rows(ui, main, look, &shown, true, actions);
            });
        },
    );
}

fn calls(ui: &mut Ui, main: &Main, look: &Look, actions: &mut Vec<Action>) {
    shell::page(
        ui,
        look,
        "calls",
        tr("Calls"),
        tr("Calls are end-to-end encrypted."),
        |ui| {
            let going: Vec<_> = calls_here(&main.model)
                .into_iter()
                .filter(|(c, _)| main.filter.is_none_or(|f| f == *c))
                .collect();
            if going.is_empty() {
                quiet(ui, look, tr("Nobody is in a call right now."));
            }
            for (channel, names) in going {
                shell::card(ui, look, |ui| {
                    let name = place(&main.model, channel);
                    let row = shell::list_row(
                        ui,
                        look,
                        ("call", channel.0),
                        "headphones",
                        &name,
                        &names.join(", "),
                        |ui| {
                            let here = main.call.as_ref().is_some_and(|c| c.channel == channel);
                            if !here
                                && cr::primary_button(ui, look, tr("Join call"), true).clicked()
                            {
                                actions.push(Action::JoinCall(channel));
                                actions.push(Action::SelectChannel(channel));
                            }
                        },
                    );
                    if row.clicked() {
                        actions.push(Action::SelectChannel(channel));
                    }
                });
            }
            ui.add_space(8.0);
            let target = main
                .filter
                .filter(|c| !main.model.calls.contains_key(c))
                .filter(|c| main.model.channel_info(*c).is_some());
            match target {
                Some(channel) => {
                    let label = trf("Start a call in {}", &[&place(&main.model, channel)]);
                    if cr::secondary_button(ui, look, &label, true).clicked() {
                        actions.push(Action::JoinCall(channel));
                        actions.push(Action::SelectChannel(channel));
                    }
                }
                None => {
                    ui.label(
                        RichText::new(tr("Pick a conversation at the left to start a call there."))
                            .size(font_size::SMALL)
                            .color(color(look.palette.text_tertiary)),
                    );
                }
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name the set does not have draws nothing, without a word.
    #[test]
    fn every_section_and_pane_has_an_icon_in_the_set() {
        let panes = crate::prefs::panes();
        let names = Section::ALL
            .iter()
            .map(|section| section.icon())
            .chain(panes.iter().map(|pane| pane.2));
        for name in names {
            assert!(nodalia_theme::icons::get(name).is_some(), "no icon {name}");
        }
    }

    #[test]
    fn names_a_file_by_its_extension() {
        assert_eq!(kind("Lista.pdf"), "PDF");
        assert_eq!(kind("foto.final.jpeg"), "JPEG");
        assert_eq!(kind("LICENSE"), tr("File"));
        assert_eq!(kind("acabado."), tr("File"));
        assert_eq!(kind("notas.de la semana"), tr("File"));
    }
}
