//! The signed-in window: the top bar, and three islands. Left: workspace, channels and direct
//! messages. Centre: the conversation and the composer. Right (optional): details, a thread or
//! search results.

use agora_core::{ChannelId, ChannelKind, MessageId, UserId};
use agora_protocol::{Channel, IntegrationNotice, Message, Reaction, Timestamp};
use egui::{
    pos2, vec2, Align, Color32, CornerRadius, Id, Key, Layout, Margin, Modifiers, Rect, RichText,
    Sense, Stroke, TextEdit, Ui, UiBuilder,
};
use nodalia_theme::creator::{self as cr, Look};
use nodalia_theme::enterprise::{self as ent, shell, shell::Panes, Account, Count, Row, Tone};
use nodalia_theme::for_egui::color;
use nodalia_theme::{font_size, Mode};

use crate::app::{Action, App, Main, Panel, Screen};
use crate::bubbles;
use crate::chrome;
use crate::dialogs::{self, Dialog};
use crate::formats::{clock, date};
use crate::i18n::{tr, trf};
use crate::model::{peer_name, Connection, Model, Pending};
use crate::people::{self, avatar, avatar_button};
use crate::sections::{self, Section};
use crate::settings_page;
use crate::widgets::{self, badge, icon, icon_button};

/// Messages by the same person closer than this share one header.
const GROUP_MS: i64 = 5 * 60 * 1000;
pub const QUICK_REACTIONS: [&str; 8] = ["👍", "❤", "😂", "🎉", "👀", "🙏", "✅", "🔥"];

pub fn show(ui: &mut Ui, app: &mut App, now: f64) -> Vec<Action> {
    let mut actions = Vec::new();
    let ctx = ui.ctx().clone();
    let (look, mode) = app.look(&ctx);
    let ndl = app.ndl_controls();
    let panel_open = app.settings.context_panel;
    let full = ui.max_rect();
    ui.painter()
        .rect_filled(full, 0.0, color(look.palette.surface_window));

    {
        let App {
            screen, settings, ..
        } = app;
        let Screen::Main(main) = screen else {
            return actions;
        };
        if main.call.is_none() {
            main.call_fullscreen = false;
        }
        // The window follows the call: full screen while the call is, back when it stops.
        if main.call_fullscreen != main.window_fullscreen {
            main.window_fullscreen = main.call_fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(main.call_fullscreen));
        }
        if main.call_fullscreen {
            let escape = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            if escape && main.dialog.is_none() {
                actions.push(Action::ToggleCallFullscreen);
            }
            call_stage(ui, main, &look, full, &mut actions);
            dialogs::show(&ctx, main, settings, &look, &mut actions);
            toasts(ui, app, &look);
            return actions;
        }
        shortcuts(&ctx, main, &mut actions);

        let in_settings = settings_page::open(main);
        let conversing = main.section == Section::Chat && !main.inbox && !in_settings;
        let panes = Panes::new(full, true, panel_open && conversing);
        top_bar(ui, panes.bar, main, &look, mode, ndl, &mut actions);
        ent::island(ui, &look, panes.rail, "rail", |ui| {
            rail(ui, main, &look, &mut actions)
        });
        if let Some(side) = panes.side {
            ent::island(ui, &look, side, "sidebar", |ui| {
                if in_settings {
                    settings_page::sidebar(ui, main, &look, &mut actions);
                } else if main.section == Section::Chat {
                    sidebar(ui, main, &look, &mut actions);
                } else {
                    sections::sidebar(ui, main, &look, &mut actions);
                }
            });
        }
        ent::island(ui, &look, panes.center, "center", |ui| {
            if in_settings {
                settings_page::page(ui, main, settings, &look, &mut actions);
            } else if !conversing {
                sections::page(ui, main, &look, &mut actions);
            } else if panes.squeezed && main.panel != Panel::Details {
                // Too narrow for both: what was asked for takes the conversation's place.
                context_panel(ui, main, &look, now, &mut actions);
            } else {
                conversation(ui, main, &look, now, panel_open, &mut actions);
            }
        });
        if let Some(detail) = panes.detail {
            ent::island(ui, &look, detail, "context", |ui| {
                context_panel(ui, main, &look, now, &mut actions)
            });
        }
        dialogs::show(&ctx, main, settings, &look, &mut actions);
    }
    toasts(ui, app, &look);
    if ndl {
        chrome::resize_edges(ui, full);
    }
    actions
}

fn shortcuts(ctx: &egui::Context, main: &mut Main, actions: &mut Vec<Action>) {
    let (switcher, search, prefs, up, down, escape) = ctx.input_mut(|i| {
        (
            i.consume_key(Modifiers::COMMAND, Key::K),
            i.consume_key(Modifiers::COMMAND, Key::F),
            i.consume_key(Modifiers::COMMAND, Key::Comma),
            i.consume_key(Modifiers::ALT, Key::ArrowUp),
            i.consume_key(Modifiers::ALT, Key::ArrowDown),
            i.key_pressed(Key::Escape),
        )
    });
    if switcher && main.dialog.as_ref().is_none_or(settings_page::is_page) {
        actions.push(Action::Dialog(Dialog::Switcher {
            query: String::new(),
            selected: 0,
        }));
    }
    if search {
        main.focus_search = true;
    }
    if prefs {
        actions.push(Action::Dialog(Dialog::Preferences));
    }
    if up || down {
        let (rooms, direct) = main.model.sidebar();
        let order: Vec<ChannelId> = rooms.iter().chain(direct.iter()).map(|c| c.id).collect();
        let at = main
            .model
            .channel
            .and_then(|id| order.iter().position(|c| *c == id));
        let next = match (at, up) {
            (Some(i), true) => i.checked_sub(1),
            (Some(i), false) => Some(i + 1),
            (None, _) => Some(0),
        };
        if let Some(id) = next.and_then(|i| order.get(i)) {
            actions.push(Action::SelectChannel(*id));
        }
    }
    let typing = ctx.memory(|m| m.focused().is_some()) || egui::Popup::is_any_open(ctx);
    if escape && settings_page::open(main) && !typing {
        actions.push(Action::CloseDialog);
    }
    if escape && main.dialog.is_none() && main.panel != Panel::Details {
        actions.push(Action::ClosePanel);
    }
}

// --- Top bar -----------------------------------------------------------------------------------

fn top_bar(
    ui: &mut Ui,
    bar: Rect,
    main: &mut Main,
    look: &Look,
    mode: Mode,
    ndl: bool,
    actions: &mut Vec<Action>,
) {
    chrome::top_bar(ui, look, mode, ndl, bar, |ui| {
        ent::main_menu(ui, look, tr("Main menu"), |ui| {
            if ui.button(tr("Quick switcher")).clicked() {
                actions.push(Action::Dialog(Dialog::Switcher {
                    query: String::new(),
                    selected: 0,
                }));
            }
            ui.separator();
            if ui.button(tr("Your profile")).clicked() {
                actions.push(Action::EditProfile);
            }
            let mut busy = main
                .model
                .me
                .status_at(people::now())
                .is_some_and(|s| s.busy);
            if ui.checkbox(&mut busy, tr("Do not disturb")).changed() {
                actions.push(Action::SetBusy(busy));
            }
            if ui.button(tr("Security and devices")).clicked() {
                actions.push(Action::Security(crate::security::SecurityAction::Load));
            }
            if ui.button(tr("Preferences")).clicked() {
                actions.push(Action::Dialog(Dialog::Preferences));
            }
            ui.separator();
            if ui.button(tr("Keyboard shortcuts")).clicked() {
                actions.push(Action::Dialog(Dialog::Shortcuts));
            }
            if ui.button(tr("Check for updates…")).clicked() {
                actions.push(Action::CheckForUpdates);
            }
            if ui.button(tr("About Ágora")).clicked() {
                actions.push(Action::Dialog(Dialog::About));
            }
            ui.separator();
            if ui.button(tr("Log out")).clicked() {
                actions.push(Action::Logout);
            }
            if ui.button(tr("Log out and forget this computer")).clicked() {
                actions.push(Action::LogoutForget);
            }
        });
        ent::brand(ui, look, &crate::icon::texture(ui.ctx(), 22.0), "Ágora");
        let workspace = main
            .model
            .current_workspace()
            .map_or(tr("Workspaces").to_string(), |w| w.name.clone());
        shell::bar_workspace(ui, look, &workspace, tr("Workspaces"), |ui| {
            workspace_menu(ui, &main.model, look, actions)
        });

        if settings_page::open(main) {
            ent::trailing(ui, |ui| {
                ui.add_space(10.0);
                settings_page::done(ui, look, actions);
                ui.add_space(8.0);
                connection_pill(ui, look, &main.model.connection);
            });
            return;
        }

        let keys = ui
            .ctx()
            .format_shortcut(&egui::KeyboardShortcut::new(Modifiers::COMMAND, Key::F));
        let response = shell::bar_search(
            ui,
            look,
            &mut main.search,
            tr("Search messages and files"),
            &keys,
            300.0,
        );
        if main.focus_search {
            response.request_focus();
            main.focus_search = false;
        }
        if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            actions.push(Action::Search);
        }

        ent::trailing(ui, |ui| {
            // Clear of the window buttons.
            ui.add_space(10.0);
            if cr::primary_button(ui, look, tr("New message"), true).clicked() {
                actions.push(Action::Dialog(Dialog::Switcher {
                    query: String::new(),
                    selected: 0,
                }));
            }
            ui.add_space(8.0);
            connection_pill(ui, look, &main.model.connection);
        });
    });
}

fn connection_pill(ui: &mut Ui, look: &Look, connection: &Connection) {
    let (tone, text) = match connection {
        Connection::Connected => (Tone::Success, tr("Connected").to_string()),
        Connection::Connecting => (Tone::Info, tr("Connecting…").to_string()),
        Connection::Retrying(s) => (
            Tone::Warning,
            trf("Disconnected. Retrying in {} s.", &[&s.to_string()]),
        ),
    };
    ent::status_pill(ui, look, tone, &text);
}

/// The app icon, drawn from the embedded PNG.
pub fn logo(ui: &mut Ui, _look: &Look, size: f32) {
    ent::logo(ui, &crate::icon::texture(ui.ctx(), size), size);
}

// --- Sidebar -----------------------------------------------------------------------------------

/// The sections of the window, with settings and the person at the foot.
fn rail(ui: &mut Ui, main: &Main, look: &Look, actions: &mut Vec<Action>) {
    let me = &main.model.me;
    let online = main.model.connection == Connection::Connected;
    let items = sections::rail_items(&main.model);
    let selected = Section::ALL.iter().position(|s| *s == main.section);
    let foot = shell::RailFoot {
        settings: tr("Settings"),
        in_settings: settings_page::open(main),
        account: Account {
            seed: people::seed_of(me),
            name: &me.display_name,
            detail: "",
            online: Some(online),
        },
        account_label: tr("Your profile"),
    };
    let out = shell::rail(ui, look, &items, selected, &foot);
    if let Some(face) = out.face {
        people::over(ui, look, me, face, Some(online));
    }
    if let Some(section) = out.item.and_then(|i| Section::ALL.get(i)) {
        actions.push(Action::ShowSection(*section));
    }
    if out.settings {
        actions.push(Action::Dialog(Dialog::Preferences));
    }
    if out.account {
        actions.push(Action::EditProfile);
    }
}

fn sidebar(ui: &mut Ui, main: &mut Main, look: &Look, actions: &mut Vec<Action>) {
    if shell::side_title(ui, look, tr("Chat"), Some(tr("New direct message"))) {
        actions.push(Action::Dialog(Dialog::NewDirect {
            filter: String::new(),
        }));
    }
    let Some(ws) = main.model.current_workspace().cloned() else {
        return;
    };
    egui::ScrollArea::vertical()
        .id_salt(("sidebar", ws.id.0))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let waiting = sections::unread(&main.model).len();
            let everything = Row::new(tr("Everything new"))
                .icon("inbox")
                .selected(main.inbox)
                .count(Count::Quiet(u32::try_from(waiting).unwrap_or(u32::MAX)))
                .show(ui, look);
            if everything.clicked() {
                actions.push(Action::ShowInbox);
            }
            ui.add_space(10.0);
            let open = (!main.inbox).then_some(main.model.channel).flatten();
            let (rooms, direct) = main.model.sidebar();
            let create = if ws.role.can_create_channel() {
                Some(tr("Create a channel"))
            } else {
                None
            };
            if ent::section_heading(ui, look, tr("Channels"), create) {
                actions.push(Action::Dialog(Dialog::create_channel()));
            }
            for c in rooms {
                let kind = if c.kind == ChannelKind::Private {
                    "lock"
                } else {
                    "hash"
                };
                let r = channel_row(
                    ui,
                    look,
                    Row::new(&c.name).icon(kind).muted(muted(c)),
                    open == Some(c.id),
                    c.unread,
                    c.mentions,
                );
                if r.clicked() {
                    actions.push(Action::SelectChannel(c.id));
                }
            }
            for c in main.model.browsable() {
                if main.model.channel == Some(c.id) {
                    continue;
                }
                let r = channel_row(
                    ui,
                    look,
                    Row::new(&c.name).icon("hash").muted(true),
                    false,
                    0,
                    0,
                );
                if r.clicked() {
                    actions.push(Action::SelectChannel(c.id));
                }
            }
            ui.add_space(10.0);
            if ent::section_heading(
                ui,
                look,
                tr("Direct messages"),
                Some(tr("New direct message")),
            ) {
                actions.push(Action::Dialog(Dialog::NewDirect {
                    filter: String::new(),
                }));
            }
            for c in direct {
                let peer = c.peer.as_ref();
                let online = peer.map(|u| main.model.online.contains(&u.id));
                let seed = peer.map_or(c.id.0, people::seed_of);
                let name = peer_name(c);
                let r = channel_row(
                    ui,
                    look,
                    Row::new(&name).avatar(seed, online).muted(muted(c)),
                    open == Some(c.id),
                    c.unread,
                    c.mentions,
                );
                if let Some(peer) = peer {
                    let face = Rect::from_center_size(
                        pos2(r.rect.left() + 18.0, r.rect.center().y),
                        vec2(20.0, 20.0),
                    );
                    people::over(ui, look, peer, face, online);
                }
                if r.clicked() {
                    actions.push(Action::SelectChannel(c.id));
                }
            }
        });
}

/// A conversation that never asks for attention is drawn quietly.
fn muted(c: &Channel) -> bool {
    c.notify == agora_protocol::Notify::Nothing
}

fn workspace_menu(ui: &mut Ui, model: &Model, look: &Look, actions: &mut Vec<Action>) {
    let p = &look.palette;
    ui.label(
        RichText::new(tr("Workspaces"))
            .size(font_size::CAPTION)
            .color(color(p.text_secondary)),
    );
    for w in &model.workspaces {
        let (unread, mentions) = model.workspace_unread(w.id);
        let selected = model.workspace == Some(w.id);
        let (row, response) = ui.allocate_exact_size(
            vec2((ent::layout::SIDEBAR - 40.0).max(200.0), 36.0),
            Sense::click(),
        );
        let fill = if selected {
            color(p.accent_subtle)
        } else if response.hovered() {
            color(p.control_bg_hover)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(row, CornerRadius::same(8), fill);
        let tile = Rect::from_min_size(row.min + vec2(6.0, 6.0), vec2(24.0, 24.0));
        ui.painter()
            .rect_filled(tile, CornerRadius::same(7), color(p.accent_default));
        ui.painter().text(
            tile.center(),
            egui::Align2::CENTER_CENTER,
            w.name
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_default(),
            egui::FontId::proportional(13.0),
            color(p.text_on_accent),
        );
        ui.painter().text(
            pos2(tile.right() + 8.0, row.center().y - 6.0),
            egui::Align2::LEFT_CENTER,
            &w.name,
            egui::FontId::proportional(font_size::BODY),
            color(p.text_primary),
        );
        ui.painter().text(
            pos2(tile.right() + 8.0, row.center().y + 8.0),
            egui::Align2::LEFT_CENTER,
            crate::dialogs::organization_role_label(w.role),
            egui::FontId::proportional(font_size::CAPTION),
            color(p.text_secondary),
        );
        if mentions > 0 || unread > 0 {
            let badge_rect =
                Rect::from_center_size(pos2(row.right() - 22.0, row.center().y), vec2(28.0, 22.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(badge_rect), |ui| {
                if mentions > 0 {
                    badge(ui, look, mentions, true);
                } else {
                    badge(ui, look, unread, false);
                }
            });
        }
        if response.clicked() {
            actions.push(Action::SelectWorkspace(w.id));
        }
    }
    ui.separator();
    if model.workspace.is_some() && ui.button(tr("GitHub activity")).clicked() {
        actions.push(Action::OpenGitHubEvents);
    }
    if ui.button(tr("Organizations")).clicked() {
        actions.push(Action::OpenOrganizations);
    }
    if ui.button(tr("Create a workspace")).clicked() {
        actions.push(Action::Dialog(Dialog::CreateWorkspace {
            name: String::new(),
        }));
    }
    if ui.button(tr("Join a workspace")).clicked() {
        actions.push(Action::Dialog(Dialog::JoinWorkspace {
            code: String::new(),
        }));
    }
    if let Some(w) = model.current_workspace() {
        ui.separator();
        if w.role.can_invite() && ui.button(tr("Manage this workspace…")).clicked() {
            actions.push(Action::Dialog(Dialog::Workspace {
                id: w.id,
                name: w.name.clone(),
                pending: false,
                remove: None,
            }));
        }
        if w.role != agora_core::Role::Owner && ui.button(tr("Leave this workspace…")).clicked() {
            actions.push(Action::Dialog(Dialog::LeaveWorkspace {
                id: w.id,
                name: w.name.clone(),
                pending: false,
            }));
        }
    }
    if let Some(w) = model
        .current_workspace()
        .filter(|w| w.role == agora_core::Role::Owner)
    {
        let delete = ui.add(egui::Button::new(
            RichText::new(tr("Delete this workspace…")).color(color(p.status_danger_fg)),
        ));
        if delete.clicked() {
            actions.push(Action::Dialog(Dialog::DeleteWorkspace {
                id: w.id,
                name: w.name.clone(),
                typed: String::new(),
                pending: false,
            }));
        }
    }
}

/// A sidebar row for a channel or a direct message: the name in the strong face when something
/// is unread, with the mention count in the accent or the unread count quiet.
fn channel_row(
    ui: &mut Ui,
    look: &Look,
    row: Row<'_>,
    selected: bool,
    unread: u32,
    mentions: u32,
) -> egui::Response {
    let count = if mentions > 0 {
        Count::Strong(mentions)
    } else {
        Count::Quiet(unread)
    };
    row.selected(selected)
        .bold(unread > 0)
        .count(count)
        .show(ui, look)
}

// --- Conversation ------------------------------------------------------------------------------

fn conversation(
    ui: &mut Ui,
    main: &mut Main,
    look: &Look,
    now: f64,
    panel_open: bool,
    actions: &mut Vec<Action>,
) {
    if main.model.workspaces.is_empty() {
        empty_state(
            ui,
            look,
            tr("You don't belong to any workspace yet."),
            |ui| {
                if cr::primary_button_min(ui, look, tr("Create a workspace"), true, 220.0).clicked()
                {
                    actions.push(Action::Dialog(Dialog::CreateWorkspace {
                        name: String::new(),
                    }));
                }
                ui.add_space(6.0);
                if cr::secondary_button_min(ui, look, tr("Join a workspace"), true, 220.0).clicked()
                {
                    actions.push(Action::Dialog(Dialog::JoinWorkspace {
                        code: String::new(),
                    }));
                }
            },
        );
        return;
    }
    let Some(channel) = main.model.current_channel().cloned() else {
        empty_state(ui, look, tr("No channel selected"), |_| {});
        return;
    };

    conversation_header(ui, main, look, &channel, panel_open, actions);
    call_bar(ui, main, look, &channel, actions);

    let hint = if channel.kind == ChannelKind::Direct {
        trf("Message {}", &[&peer_name(&channel)])
    } else {
        trf("Message #{}", &[&channel.name])
    };
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        let mut area = ui.max_rect().shrink2(vec2(16.0, 0.0));
        area.max.y -= 14.0;
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(area)
                .layout(Layout::bottom_up(Align::Min)),
            |ui| {
                if channel.archived {
                    signin_hint(ui, look, tr("This channel is archived. It is read-only."));
                } else if channel.joined || channel.kind != ChannelKind::Public {
                    composer(ui, main, look, channel.id, None, &hint, actions);
                } else {
                    signin_hint(ui, look, tr("You are not a member of this channel."));
                }
                typing_line(ui, look, &main.model, channel.id, None, now);
            },
        );
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            history(ui, main, look, &channel, actions);
        });
    });
}

/// Who and what the conversation is, then its people, calls, pins and the details switch.
fn conversation_header(
    ui: &mut Ui,
    main: &mut Main,
    look: &Look,
    channel: &Channel,
    panel_open: bool,
    actions: &mut Vec<Action>,
) {
    let p = &look.palette;
    let direct = channel.kind == ChannelKind::Direct;
    let role = main.model.current_workspace().map(|w| w.role);
    ui.scope_builder(
        UiBuilder::new().max_rect(ui.max_rect().shrink2(vec2(16.0, 0.0))),
        |ui| {
            ui.set_height(52.0);
            ui.horizontal_centered(|ui| {
                if direct {
                    if let Some(peer) = &channel.peer {
                        let online = main.model.online.contains(&peer.id);
                        let face = avatar(ui, look, peer, 28.0, Some(online));
                        if face.interact(Sense::click()).clicked() {
                            actions.push(Action::OpenProfile(peer.id));
                        }
                    }
                } else {
                    let kind = if channel.kind == ChannelKind::Private {
                        "lock"
                    } else {
                        "hash"
                    };
                    icon(ui, kind, 18.0, color(p.text_secondary));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    header_actions(ui, main, look, channel, role, panel_open, actions);
                    // The name and the topic take what the buttons leave.
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let title = if direct {
                            peer_name(channel)
                        } else {
                            channel.name.clone()
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(title)
                                    .size(font_size::TITLE)
                                    .strong()
                                    .color(color(p.text_primary)),
                            )
                            .truncate(),
                        );
                        let line = if direct {
                            channel.peer.as_ref().map(|u| {
                                let state = if main.model.online.contains(&u.id) {
                                    tr("Online")
                                } else {
                                    tr("Offline")
                                };
                                people::status_line(u)
                                    .map_or_else(|| state.to_string(), |s| format!("{state} · {s}"))
                            })
                        } else {
                            (!channel.topic.is_empty()).then(|| channel.topic.clone())
                        };
                        // Left out rather than cut to a few dots.
                        if let Some(line) = line.filter(|_| ui.available_width() > 96.0) {
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(line)
                                        .size(font_size::SMALL)
                                        .color(color(p.text_secondary)),
                                )
                                .truncate(),
                            );
                        }
                    });
                });
            });
        },
    );
}

/// The header's buttons, laid out from the right.
fn header_actions(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    channel: &Channel,
    role: Option<agora_core::Role>,
    panel_open: bool,
    actions: &mut Vec<Action>,
) {
    let p = &look.palette;
    let direct = channel.kind == ChannelKind::Direct;
    let toggle = icon_button(
        ui,
        look,
        "panel-right",
        tr("Show or hide the details panel"),
        panel_open,
    );
    if toggle.clicked() {
        actions.push(Action::TogglePanel);
    }
    let pins_open = panel_open && main.panel == Panel::Pins;
    let pin_count = main.model.pins.get(&channel.id).map_or(0, Vec::len);
    if pin_count > 0 {
        ui.label(
            RichText::new(pin_count.to_string())
                .size(font_size::CAPTION)
                .color(color(p.text_secondary)),
        );
    }
    if icon_button(ui, look, "pin", tr("Pinned messages"), pins_open).clicked() {
        actions.push(if pins_open {
            Action::ClosePanel
        } else {
            Action::OpenPins
        });
        if !panel_open {
            actions.push(Action::TogglePanel);
        }
    }
    let calls_here = main.model.calls.contains_key(&channel.id)
        || main.call.as_ref().is_some_and(|c| c.channel == channel.id);
    if !calls_here
        && (channel.joined || channel.kind != ChannelKind::Public)
        && icon_button(ui, look, "headphones", tr("Start a call"), false).clicked()
    {
        actions.push(Action::JoinCall(channel.id));
    }
    if !channel.joined && channel.kind == ChannelKind::Public {
        if cr::primary_button(ui, look, tr("Join channel"), true).clicked() {
            actions.push(Action::JoinChannel(channel.id));
        }
    } else if role.is_some_and(|r| r.can_invite())
        && !direct
        && icon_button(ui, look, "users", tr("Invite people"), false).clicked()
    {
        actions.push(Action::Dialog(Dialog::Invite {
            invite: None,
            uses: 5,
            hours: 168,
        }));
    }
    if channel.archived {
        ui.label(
            RichText::new(tr("Archived"))
                .size(font_size::SMALL)
                .strong()
                .color(color(p.status_warning_fg)),
        );
    }
    if !direct {
        ui.add_space(6.0);
        let count = if channel.member_count == 1 {
            tr("1 member").to_string()
        } else {
            trf("{} members", &[&channel.member_count.to_string()])
        };
        // The count gives way before the channel's name is cut short.
        let name_width = ui
            .painter()
            .layout_no_wrap(
                channel.name.clone(),
                egui::FontId::proportional(font_size::TITLE),
                color(p.text_primary),
            )
            .size()
            .x;
        if shows_member_count(ui.available_width(), name_width) {
            ui.label(
                RichText::new(count)
                    .size(font_size::SMALL)
                    .color(color(p.text_secondary)),
            );
        }
        member_faces(ui, main, look, channel.id);
    }
}

/// Whether "N members" fits beside the faces and still leaves the channel's name whole.
fn shows_member_count(room: f32, name_width: f32) -> bool {
    /// The words, the three faces and the spacing around them.
    const COUNT_AND_FACES: f32 = 150.0;
    room - COUNT_AND_FACES >= name_width
}

/// Up to three of the people whose devices are in the channel's encryption group.
fn member_faces(ui: &mut Ui, main: &Main, look: &Look, channel: ChannelId) {
    let mut users: Vec<UserId> = Vec::new();
    for leaf in main.model.devices.get(&channel).into_iter().flatten() {
        if users.len() < 3 && !users.contains(&leaf.user) {
            users.push(leaf.user);
        }
    }
    let faces: Vec<_> = users.iter().filter_map(|u| main.model.person(*u)).collect();
    if faces.is_empty() {
        return;
    }
    const SIZE: f32 = 24.0;
    const STEP: f32 = 17.0;
    let width = SIZE + STEP * (faces.len() - 1) as f32;
    let (rect, _) = ui.allocate_exact_size(vec2(width, SIZE), Sense::hover());
    for (i, user) in faces.iter().enumerate() {
        let at = Rect::from_min_size(
            pos2(rect.left() + STEP * i as f32, rect.top()),
            vec2(SIZE, SIZE),
        );
        ui.painter().circle_filled(
            at.center(),
            SIZE / 2.0 + 1.5,
            color(look.palette.surface_panel),
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(at));
        avatar(&mut child, look, user, SIZE, None);
    }
}

/// The call going on in a channel: who is in it, with their pictures when their cameras are on,
/// and the controls for this device's part.
fn call_bar(
    ui: &mut Ui,
    main: &mut Main,
    look: &Look,
    channel: &Channel,
    actions: &mut Vec<Action>,
) {
    let p = &look.palette;
    let people = main
        .model
        .calls
        .get(&channel.id)
        .cloned()
        .unwrap_or_default();
    let in_call = main.call.as_ref().is_some_and(|c| c.channel == channel.id);
    if !in_call && people.is_empty() {
        return;
    }
    if let Some(call) = main.call.as_mut().filter(|c| c.channel == channel.id) {
        call.refresh_textures(ui.ctx());
        for problem in call.take_problems() {
            main.notices.push(device_problem(&problem));
        }
        // Pictures arrive on other threads: look again soon.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }
    ui.add_space(8.0);
    ui.scope_builder(
        UiBuilder::new().max_rect(ui.max_rect().shrink2(vec2(16.0, 0.0))),
        |ui| {
            cr::island(look).inner_margin(10).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    for person in &people {
                        call_tile(ui, main, look, channel, person, vec2(168.0, 126.0));
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if let Some(call) = main.call.as_ref().filter(|c| c.channel == channel.id) {
                        let muted = call.muted();
                        if icon_button(
                            ui,
                            look,
                            if muted { "mute" } else { "microphone" },
                            if muted {
                                tr("Turn the microphone on")
                            } else {
                                tr("Turn the microphone off")
                            },
                            muted,
                        )
                        .clicked()
                        {
                            actions.push(Action::ToggleMute);
                        }
                        let camera = call.camera_on;
                        if icon_button(
                            ui,
                            look,
                            if camera { "camera" } else { "eye-off" },
                            if camera {
                                tr("Turn the camera off")
                            } else {
                                tr("Turn the camera on")
                            },
                            camera,
                        )
                        .clicked()
                        {
                            actions.push(Action::ToggleCamera);
                        }
                        if icon_button(ui, look, "fullscreen", tr("Full screen"), false).clicked() {
                            actions.push(Action::ToggleCallFullscreen);
                        }
                        if cr::secondary_button(ui, look, tr("Leave call"), true).clicked() {
                            actions.push(Action::LeaveCall);
                        }
                    } else if cr::primary_button(ui, look, tr("Join call"), true).clicked() {
                        actions.push(Action::JoinCall(channel.id));
                    }
                    ui.label(
                        RichText::new(if people.len() == 1 {
                            tr("1 person in the call").to_string()
                        } else {
                            trf("{} people in the call", &[&people.len().to_string()])
                        })
                        .size(font_size::SMALL)
                        .color(color(p.text_secondary)),
                    );
                    ui.label(
                        RichText::new(tr("Calls are end-to-end encrypted."))
                            .size(font_size::CAPTION)
                            .color(color(p.text_tertiary)),
                    );
                });
            });
        },
    );
}

/// The call over the whole window: every person's picture as large as the screen allows, and
/// the controls underneath.
fn call_stage(ui: &mut Ui, main: &mut Main, look: &Look, full: Rect, actions: &mut Vec<Action>) {
    let p = &look.palette;
    let Some(channel_id) = main.call.as_ref().map(|c| c.channel) else {
        return;
    };
    let Some(channel) = main.model.channel_info(channel_id).cloned() else {
        return;
    };
    let people = main
        .model
        .calls
        .get(&channel_id)
        .cloned()
        .unwrap_or_default();
    if let Some(call) = main.call.as_mut() {
        call.refresh_textures(ui.ctx());
        for problem in call.take_problems() {
            main.notices.push(device_problem(&problem));
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }
    ui.painter().rect_filled(full, 0.0, color(p.surface_sunken));
    let bar_height = 72.0;
    let gap = 12.0;
    let area = Rect::from_min_max(
        full.min + vec2(16.0, 16.0),
        pos2(full.right() - 16.0, full.bottom() - bar_height - 8.0),
    );
    let count = people.len().max(1);
    let columns = (count as f32).sqrt().ceil().max(1.0) as usize;
    let rows = count.div_ceil(columns);
    let cell = vec2(
        ((area.width() - gap * (columns as f32 - 1.0)) / columns as f32).max(80.0),
        ((area.height() - gap * (rows as f32 - 1.0)) / rows as f32).max(60.0),
    );
    for (i, person) in people.iter().enumerate() {
        let (row, col) = (i / columns, i % columns);
        // The last row is centred when it is not full.
        let in_row = if row + 1 == rows {
            count - row * columns
        } else {
            columns
        };
        let row_width = in_row as f32 * cell.x + (in_row as f32 - 1.0) * gap;
        let left = area.left() + (area.width() - row_width) / 2.0;
        let at = pos2(
            left + (col as f32) * (cell.x + gap),
            area.top() + (row as f32) * (cell.y + gap),
        );
        let rect = Rect::from_min_size(at, cell);
        ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
            call_tile(ui, main, look, &channel, person, cell);
        });
    }
    let bar = Rect::from_center_size(
        pos2(full.center().x, full.bottom() - bar_height / 2.0 - 4.0),
        vec2(360.0, 48.0),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(bar)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            cr::island(look).inner_margin(8).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(call) = main.call.as_ref() {
                        let muted = call.muted();
                        if icon_button(
                            ui,
                            look,
                            if muted { "mute" } else { "microphone" },
                            if muted {
                                tr("Turn the microphone on")
                            } else {
                                tr("Turn the microphone off")
                            },
                            muted,
                        )
                        .clicked()
                        {
                            actions.push(Action::ToggleMute);
                        }
                        let camera = call.camera_on;
                        if icon_button(
                            ui,
                            look,
                            if camera { "camera" } else { "eye-off" },
                            if camera {
                                tr("Turn the camera off")
                            } else {
                                tr("Turn the camera on")
                            },
                            camera,
                        )
                        .clicked()
                        {
                            actions.push(Action::ToggleCamera);
                        }
                    }
                    if icon_button(ui, look, "fullscreen-exit", tr("Exit full screen"), true)
                        .clicked()
                    {
                        actions.push(Action::ToggleCallFullscreen);
                    }
                    if cr::secondary_button(ui, look, tr("Leave call"), true).clicked() {
                        actions.push(Action::LeaveCall);
                    }
                });
            });
        },
    );
}

fn call_tile(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    channel: &Channel,
    person: &agora_protocol::CallParticipant,
    size: egui::Vec2,
) {
    let p = &look.palette;
    let name = if person.user_id == main.model.me.id {
        main.model.me.display_name.clone()
    } else {
        member_name(&main.model, channel, person.user_id)
    };
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(12), color(p.surface_sunken));
    let texture = main
        .call
        .as_ref()
        .filter(|c| c.channel == channel.id)
        .and_then(|c| c.textures.get(&person.user_id))
        .filter(|_| person.video);
    if let Some((_, texture)) = texture {
        ui.put(
            rect,
            egui::Image::new(texture)
                .fit_to_exact_size(size)
                .corner_radius(CornerRadius::same(12)),
        );
    } else {
        let diameter = (size.min_elem() / 3.0).clamp(48.0, 160.0);
        let mut centre = ui.new_child(UiBuilder::new().max_rect(rect.shrink(8.0)));
        centre.vertical_centered(|ui| {
            ui.add_space(((size.y - diameter) / 2.0 - 8.0).max(0.0));
            let user = main.model.person(person.user_id).cloned();
            let user =
                user.unwrap_or_else(|| agora_protocol::User::new(person.user_id, "", name.clone()));
            avatar(ui, look, &user, diameter, None);
        });
    }
    let label = ui.painter().layout_no_wrap(
        name,
        egui::FontId::proportional(font_size::CAPTION),
        color(p.text_primary),
    );
    let at = rect.left_bottom() + vec2(8.0, -8.0 - label.size().y);
    ui.painter().rect_filled(
        egui::Rect::from_min_size(at - vec2(4.0, 2.0), label.size() + vec2(8.0, 4.0)),
        CornerRadius::same(6),
        color(p.surface_raised),
    );
    ui.painter().galley(at, label, color(p.text_primary));
    if !person.audio {
        let mut spot = ui.new_child(UiBuilder::new().max_rect(egui::Rect::from_min_size(
            rect.right_top() + vec2(-26.0, 6.0),
            vec2(20.0, 20.0),
        )));
        icon(&mut spot, "mute", 18.0, color(p.text_secondary));
    }
}

/// A member's name in the open workspace.
fn member_name(model: &crate::model::Model, channel: &Channel, user: agora_core::UserId) -> String {
    model
        .members
        .get(&channel.workspace_id)
        .and_then(|m| m.iter().find(|m| m.user.id == user))
        .map_or_else(|| tr("Someone").to_owned(), |m| m.user.display_name.clone())
}

/// What a device that would not open means for the person, in words.
pub fn device_problem(problem: &crate::call::devices::Problem) -> String {
    use crate::call::devices::Device;
    let detail = problem.detail.as_deref().unwrap_or_default();
    match (problem.device, problem.detail.is_some()) {
        (Device::Microphone, false) => tr("No microphone was found.").to_owned(),
        (Device::Microphone, true) => trf("The microphone cannot be used: {}", &[detail]),
        (Device::Speaker, false) => tr("No speaker was found.").to_owned(),
        (Device::Speaker, true) => trf("The speaker cannot be used: {}", &[detail]),
        (Device::Camera, false) => tr("No camera was found.").to_owned(),
        (Device::Camera, true) => trf("The camera cannot be used: {}", &[detail]),
    }
}

fn signin_hint(ui: &mut Ui, look: &Look, text: &str) {
    ui.label(RichText::new(text).color(color(look.palette.text_secondary)));
}

fn empty_state(ui: &mut Ui, look: &Look, text: &str, extra: impl FnOnce(&mut Ui)) {
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() / 2.0 - 80.0).max(16.0));
        logo(ui, look, 56.0);
        ui.add_space(12.0);
        ui.label(
            RichText::new(text)
                .size(font_size::LARGE)
                .color(color(look.palette.text_secondary)),
        );
        ui.add_space(12.0);
        extra(ui);
    });
}

fn history(
    ui: &mut Ui,
    main: &mut Main,
    look: &Look,
    channel: &Channel,
    actions: &mut Vec<Action>,
) {
    let p = &look.palette;
    let Some(conv) = main.model.conversations.get(&channel.id) else {
        return;
    };
    if !conv.loaded {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.spinner();
            ui.label(RichText::new(tr("Loading…")).color(color(p.text_secondary)));
        });
        return;
    }
    let messages = conv.messages.clone();
    let has_more = conv.has_more;
    let loading = conv.loading;
    let first_unread = conv.first_unread;
    // Notices from before the oldest loaded message wait until older messages load.
    let since = if has_more {
        messages.first().map_or(Timestamp::MAX, |m| m.created_at)
    } else {
        Timestamp::MIN
    };
    let notices: Vec<IntegrationNotice> = main
        .model
        .notices
        .get(&channel.id)
        .map(|all| {
            all.iter()
                .filter(|n| n.created_at >= since)
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let pending: Vec<Pending> = main
        .model
        .pending
        .iter()
        .filter(|x| x.channel == channel.id && x.thread_root.is_none())
        .cloned()
        .collect();
    let key = (channel.id, None);
    let memo = main.scroll.get(&key).cloned().unwrap_or_default();
    let ids: Vec<MessageId> = messages.iter().map(|m| m.id).collect();
    let out = egui::ScrollArea::vertical()
        .id_salt(("history", channel.id.0))
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(ui, |ui| {
            ui.add_space(8.0);
            if has_more {
                ui.vertical_centered(|ui| {
                    if loading {
                        ui.spinner();
                    } else if cr::secondary_button(ui, look, tr("Load older messages"), true)
                        .clicked()
                    {
                        actions.push(Action::LoadOlder(channel.id));
                    }
                });
            } else {
                let start = if channel.kind == ChannelKind::Direct {
                    trf(
                        "This is the start of your conversation with {}.",
                        &[&peer_name(channel)],
                    )
                } else {
                    trf("This is the start of #{}.", &[&channel.name])
                };
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    let title = if channel.kind == ChannelKind::Direct {
                        peer_name(channel)
                    } else {
                        format!("# {}", channel.name)
                    };
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            RichText::new(title)
                                .strong()
                                .size(font_size::HEADLINE)
                                .color(color(p.text_primary)),
                        );
                        ui.label(RichText::new(start).color(color(p.text_secondary)));
                    });
                });
                ui.add_space(6.0);
                if messages.is_empty() && pending.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        ui.label(
                            RichText::new(tr("No messages yet. Say hello."))
                                .color(color(p.text_tertiary)),
                        );
                    });
                }
            }
            let feed = Feed {
                messages: &messages,
                notices: &notices,
                first_unread,
                anchor: memo.first.map(|(id, _)| id),
            };
            let tops = message_list(ui, main, look, feed, true, actions);
            pending_list(ui, look, &pending, actions);
            ui.add_space(8.0);
            // Older messages arrived above: keep what was being read where it was, instead of
            // leaving the view on the oldest of them.
            if crate::scroll::prepended(memo.first.map(|(id, _)| id), &ids) {
                if let (Some((_, wanted)), Some(now)) = (memo.first, tops.anchor) {
                    ui.scroll_to_rect_animation(
                        Rect::from_min_size(
                            pos2(ui.max_rect().left(), now - wanted),
                            vec2(1.0, 1.0),
                        ),
                        Some(Align::TOP),
                        egui::style::ScrollAnimation::none(),
                    );
                }
            }
            // This person just sent something: show it.
            if memo.to_latest {
                ui.scroll_to_cursor(Some(Align::BOTTOM));
            }
            tops
        });
    let view = out.inner_rect;
    let tops = out.inner;
    let from_bottom = crate::scroll::from_bottom(
        out.content_size.y,
        view.height(),
        out.state.clamped_offset().y,
    );
    let mut next = crate::scroll::Memo {
        to_latest: false,
        first: match (messages.first(), tops.first) {
            (Some(m), Some(top)) => Some((m.id, top - view.top())),
            _ => memo.first,
        },
        bottom: if from_bottom < 2.0 {
            messages.last().map(|m| m.id)
        } else {
            memo.bottom
        },
        from_bottom,
    };
    if next.away() && jump_to_latest(ui, look, view, crate::scroll::unseen(next.bottom, &ids)) {
        next.to_latest = true;
        ui.ctx().request_repaint();
    }
    main.scroll.insert(key, next);
}

/// The button over the end of a conversation that someone is reading further up: it says how much
/// arrived since they left the end, and takes them back to the newest message.
fn jump_to_latest(ui: &mut Ui, look: &Look, view: Rect, unseen: usize) -> bool {
    let p = &look.palette;
    let label = match unseen {
        0 => tr("Jump to latest").to_string(),
        1 => tr("1 new message").to_string(),
        n => trf("{} new messages", &[&n.to_string()]),
    };
    let width = 150.0 + if unseen > 0 { 18.0 } else { 0.0 };
    let rect = Rect::from_center_size(
        pos2(view.center().x, view.bottom() - 26.0),
        vec2(width, 32.0),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let fill = if unseen > 0 {
        color(p.accent_default)
    } else {
        color(p.surface_raised)
    };
    let ink = if unseen > 0 {
        color(p.text_on_accent)
    } else {
        color(p.text_primary)
    };
    egui::Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0, color(p.border_default)))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(12, 0))
        .show(&mut child, |ui| {
            ui.set_min_size(rect.size() - vec2(24.0, 0.0));
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.horizontal_centered(|ui| {
                icon(ui, "arrow-down", 14.0, ink);
                ui.add(
                    egui::Label::new(
                        RichText::new(label)
                            .size(font_size::SMALL)
                            .strong()
                            .color(ink),
                    )
                    .selectable(false),
                );
            });
        });
    let hit = child.interact(
        rect,
        child.scope_id().with("jump-to-latest"),
        egui::Sense::click(),
    );
    if hit.hovered() {
        child.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    hit.clicked()
}

/// What a conversation shows, in time order once drawn.
#[derive(Clone, Copy)]
struct Feed<'a> {
    messages: &'a [Message],
    /// Notices from integrations, drawn between the messages by time.
    notices: &'a [IntegrationNotice],
    first_unread: Option<MessageId>,
    /// A message whose place on screen the caller wants to know (see [`Tops`]).
    anchor: Option<MessageId>,
}

/// Where on screen two messages of a list were drawn: the oldest, and the one asked for.
#[derive(Default)]
struct Tops {
    first: Option<f32>,
    anchor: Option<f32>,
}

fn message_list(
    ui: &mut Ui,
    main: &mut Main,
    look: &Look,
    feed: Feed<'_>,
    threads: bool,
    actions: &mut Vec<Action>,
) -> Tops {
    let Feed {
        messages,
        notices,
        first_unread,
        anchor,
    } = feed;
    let mut tops = Tops::default();
    let mut previous: Option<&Message> = None;
    let mut last_day: Option<Option<chrono::NaiveDate>> = None;
    let mut notices = notices.iter().peekable();
    let mut separate = |ui: &mut Ui, at: Timestamp| {
        if last_day != Some(day(at)) {
            day_separator(ui, look, at);
            last_day = Some(day(at));
        }
    };
    let mut skip = 0usize;
    for (at, message) in messages.iter().enumerate() {
        if skip > 0 {
            skip -= 1;
            continue;
        }
        while let Some(head) = notices.next_if(|n| n.created_at < message.created_at) {
            separate(ui, head.created_at);
            let mut run = vec![head];
            while let Some(next) = notices.next_if(|n| {
                n.created_at < message.created_at
                    && crate::notices::joins(head, n)
                    && day(n.created_at) == day(head.created_at)
            }) {
                run.push(next);
            }
            notice_group(ui, look, &run);
            previous = None;
        }
        separate(ui, message.created_at);
        if at == 0 {
            tops.first = Some(ui.cursor().min.y);
        }
        if anchor == Some(message.id) {
            tops.anchor = Some(ui.cursor().min.y);
        }
        // A run of messages this device holds no key for is one quiet line, not a wall of
        // identical placeholders.
        if is_blank(message) {
            let run = messages
                .get(at..)
                .unwrap_or_default()
                .iter()
                .take_while(|m| is_blank(m) && first_unread != Some(m.id))
                .count()
                .max(1);
            if first_unread == Some(message.id) {
                new_messages_line(ui, look);
            }
            unreadable_run(ui, look, run);
            skip = run - 1;
            previous = None;
            continue;
        }
        let unread_line = first_unread == Some(message.id);
        if unread_line {
            new_messages_line(ui, look);
        }
        let grouped = previous.is_some_and(|prev| {
            prev.author.id == message.author.id
                && !unread_line
                && message.created_at.saturating_sub(prev.created_at) < GROUP_MS
                && day(prev.created_at) == day(message.created_at)
                && !prev.deleted
                && (prev.reply_count == 0 || !threads)
        });
        message_item(ui, main, look, message, grouped, threads, actions);
        previous = Some(message);
    }
    while let Some(head) = notices.next() {
        separate(ui, head.created_at);
        let mut run = vec![head];
        while let Some(next) = notices.next_if(|n| {
            crate::notices::joins(head, n) && day(n.created_at) == day(head.created_at)
        }) {
            run.push(next);
        }
        notice_group(ui, look, &run);
    }
    tops
}

/// Draws a row of a conversation in its own column, as wide as the room there is. Something in
/// it too wide to wrap then overflows that row alone, instead of widening every row after it and
/// pushing the column under the panel beside it.
fn column_row(ui: &mut Ui, salt: Id, add: impl FnOnce(&mut Ui)) {
    let room = ui.available_rect_before_wrap();
    let mut row = ui.new_child(UiBuilder::new().id_salt(salt).max_rect(room));
    add(&mut row);
    let drawn = vec2(room.width(), row.min_rect().height());
    ui.advance_cursor_after_rect(Rect::from_min_size(room.min, drawn));
}

/// A notice another app posted: its name, a link mark, and that the server can read it.
fn notice_group(ui: &mut Ui, look: &Look, run: &[&IntegrationNotice]) {
    let Some(head) = run.first() else {
        return;
    };
    column_row(ui, Id::unique(("notice-row", head.id)), |ui| {
        crate::notices::card(ui, look, run);
    });
}

/// Keep the text column fixed even when a consecutive message has no avatar.
fn message_gutter(ui: &mut Ui, grouped: bool, draw_avatar: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        vec2(36.0, if grouped { 18.0 } else { 36.0 }),
        Layout::top_down(Align::Min),
        |ui| {
            if grouped {
                ui.allocate_exact_size(vec2(36.0, 18.0), egui::Sense::hover());
            } else {
                draw_avatar(ui);
            }
        },
    );
}

fn message_item(
    ui: &mut Ui,
    main: &mut Main,
    look: &Look,
    message: &Message,
    grouped: bool,
    threads: bool,
    actions: &mut Vec<Action>,
) {
    let salt = Id::unique(("message-row", message.id, threads));
    column_row(ui, salt, |ui| {
        message_row(ui, main, look, message, grouped, threads, actions);
    });
}

fn message_row(
    ui: &mut Ui,
    main: &mut Main,
    look: &Look,
    message: &Message,
    grouped: bool,
    threads: bool,
    actions: &mut Vec<Action>,
) {
    let me = main.model.me.clone();
    let own = message.author.id == me.id;
    let top = ui.cursor().min.y;
    ui.add_space(match (grouped, main.behaviour.compact) {
        (true, _) => 1.0,
        (false, true) => 4.0,
        (false, false) => 9.0,
    });
    let status = main.model.status(message);
    let key = ui.scope_id().with(("bubble", message.id, threads));
    let bubble = if own {
        let right = ui.max_rect().right() - 16.0;
        let cap = bubbles::cap(ui.max_rect().width() - 32.0, true);
        let shown = bubbles::at_right(ui, key, right, cap, |ui| {
            bubble(ui, main, look, message, grouped, status, threads, actions)
        });
        let under = key.with("reactions");
        if has_reactions(message) {
            bubbles::at_right(ui, under, right, cap, |ui| {
                reactions(ui, look, message, me.id, actions);
            });
        }
        if threads && message.reply_count > 0 {
            bubbles::at_right(ui, key.with("replies"), right, cap, |ui| {
                reply_link(ui, look, message, actions);
            });
        }
        shown.inner
    } else {
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            message_gutter(ui, grouped, |ui| {
                avatar_button(ui, look, &message.author, 36.0, actions);
            });
            ui.add_space(10.0);
            let cap = bubbles::cap(ui.available_width() - 16.0, false);
            ui.vertical(|ui| {
                ui.set_max_width(cap);
                ui.spacing_mut().item_spacing.y = 2.0;
                let rect = bubble(ui, main, look, message, grouped, status, threads, actions);
                reactions(ui, look, message, me.id, actions);
                if threads && message.reply_count > 0 {
                    reply_link(ui, look, message, actions);
                }
                rect
            })
            .inner
        })
        .inner
    };
    ui.add_space(2.0);
    let rect = Rect::from_min_max(
        pos2(ui.max_rect().left(), top),
        pos2(ui.max_rect().right(), ui.cursor().min.y),
    );
    let popup_open = egui::Popup::is_any_open(ui.ctx());
    if ui.rect_contains_pointer(rect) && !popup_open {
        main.hovered = Some((message.id, threads));
    }
    if main.hovered == Some((message.id, threads)) {
        if !ui.rect_contains_pointer(rect) && !popup_open {
            main.hovered = None;
        } else if !message.deleted {
            toolbar(ui, main, look, message, (rect, bubble), threads, actions);
        }
    }
}

/// One message's bubble: who wrote it on the first of their run, what it carries, and its time.
/// Returns where it was drawn.
#[allow(clippy::too_many_arguments)]
fn bubble(
    ui: &mut Ui,
    main: &mut Main,
    look: &Look,
    message: &Message,
    grouped: bool,
    status: Option<crate::model::Status>,
    threads: bool,
    actions: &mut Vec<Action>,
) -> Rect {
    let p = &look.palette;
    let own = message.author.id == main.model.me.id;
    let username = main.model.me.username.clone();
    bubbles::frame(look, own, !grouped)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if !grouped && !own {
                ui.label(
                    RichText::new(&message.author.display_name)
                        .strong()
                        .color(color(p.accent_text)),
                );
            }
            if message.deleted {
                ui.label(
                    RichText::new(tr("deleted message"))
                        .italics()
                        .color(color(p.text_tertiary)),
                );
            } else if unreadable(message) {
                ui.horizontal_wrapped(|ui| {
                    icon(ui, "lock", 14.0, color(p.text_tertiary));
                    ui.label(
                        RichText::new(tr(
                            "Encrypted before this device could read this conversation.",
                        ))
                        .italics()
                        .color(color(p.text_tertiary)),
                    );
                });
            } else {
                message_content(ui, main, look, message, &username, actions);
            }
            let ticks = status.map(|s| (message.id, threads, s));
            bubble_foot(ui, look, message, ticks);
        })
        .response
        .rect
}

/// The time at the foot of a bubble, with whether it was edited and, on this person's own, how
/// far it got.
fn bubble_foot(
    ui: &mut Ui,
    look: &Look,
    message: &Message,
    ticks: Option<(MessageId, bool, crate::model::Status)>,
) {
    let p = &look.palette;
    let mut text = clock(message.created_at);
    if message.edited_at.is_some() && !message.deleted {
        text = format!("{} {text}", tr("(edited)"));
    }
    let galley = ui.painter().layout_no_wrap(
        text,
        egui::FontId::proportional(font_size::CAPTION),
        color(p.text_tertiary),
    );
    let room = if ticks.is_some() { 24.0 } else { 0.0 };
    let width = ui.min_rect().width().max(galley.size().x + room);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 14.0), Sense::hover());
    let at = pos2(
        rect.right() - room - galley.size().x,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(at, galley, color(p.text_tertiary));
    if let Some((id, threads, status)) = ticks {
        let anchor = pos2(rect.right() - 9.0, rect.center().y);
        widgets::ticks(ui.painter(), look, anchor, status.delivery);
        ui.interact(
            Rect::from_center_size(anchor, vec2(20.0, 14.0)),
            ui.scope_id().with(("ticks", id, threads)),
            egui::Sense::hover(),
        )
        .on_hover_text(status_text(status));
    }
}

fn reply_link(ui: &mut Ui, look: &Look, message: &Message, actions: &mut Vec<Action>) {
    let text = if message.reply_count == 1 {
        tr("1 reply").to_string()
    } else {
        trf("{} replies", &[&message.reply_count.to_string()])
    };
    if ui
        .link(
            RichText::new(text)
                .strong()
                .color(color(look.palette.accent_text)),
        )
        .clicked()
    {
        actions.push(Action::OpenThread(message.id));
    }
}

/// What the ticks beside one of this person's messages mean, in words.
fn status_text(status: crate::model::Status) -> String {
    use crate::model::Delivery;
    if status.others == 0 {
        return tr("Sent").to_string();
    }
    let (n, total) = (status.read.to_string(), status.others.to_string());
    match status.delivery {
        Delivery::Read => tr("Read").to_string(),
        Delivery::Delivered => trf("Delivered · read by {} of {}", &[&n, &total]),
        Delivery::Sent => trf(
            "Sent · delivered to {} of {}",
            &[&status.delivered.to_string(), &total],
        ),
    }
}

/// An encrypted message this device holds no key for: sent before it joined the conversation.
fn unreadable(message: &Message) -> bool {
    message.encrypted && !message.deleted && message.body.is_empty()
}

/// An unreadable message with nothing on it that would be lost by folding it into a run.
fn is_blank(message: &Message) -> bool {
    unreadable(message) && message.reactions.is_empty() && message.reply_count == 0
}

/// One line for `count` messages sent before this device could read the conversation.
fn unreadable_run(ui: &mut Ui, look: &Look, count: usize) {
    let p = &look.palette;
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        egui::Frame::NONE
            .fill(color(p.surface_sunken))
            .stroke(Stroke::new(1.0, color(p.border_subtle)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_max_width((ui.available_width() - 16.0).min(520.0));
                ui.horizontal_top(|ui| {
                    icon(ui, "lock", 16.0, color(p.accent_text));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let text = if count == 1 {
                            tr("1 earlier message was encrypted before this device joined.")
                                .to_string()
                        } else {
                            trf(
                                "{} earlier messages were encrypted before this device joined.",
                                &[&count.to_string()],
                            )
                        };
                        ui.label(
                            RichText::new(text)
                                .strong()
                                .color(color(p.text_primary)),
                        );
                        ui.label(
                            RichText::new(tr(
                                "Someone who can read them can share them: Details, then Share earlier messages.",
                            ))
                            .size(font_size::SMALL)
                            .color(color(p.text_secondary)),
                        );
                    });
                });
            });
    });
    ui.add_space(4.0);
}

fn toolbar(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    message: &Message,
    (row, bubble): (Rect, Rect),
    threads: bool,
    actions: &mut Vec<Action>,
) {
    let p = &look.palette;
    let own = message.author.id == main.model.me.id;
    // Text this device cannot read cannot be edited from it either.
    let mine = message.author.id == main.model.me.id && !unreadable(message);
    // Reply in a thread is not offered inside one.
    let count = 4 + usize::from(threads);
    let width = count as f32 * 30.0 + 8.0;
    // Beside the bubble, on the side with room; over its top edge when the window is too narrow.
    let beside = if own {
        bubble.left() - width - 8.0
    } else {
        bubble.right() + 8.0
    };
    let x = beside.clamp(
        row.left() + 8.0,
        (row.right() - width - 16.0).max(row.left() + 8.0),
    );
    let y = if (x - beside).abs() < 0.5 {
        bubble.top()
    } else {
        row.top() - 10.0
    };
    let bar = Rect::from_min_size(pos2(x, y), vec2(width, 34.0));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(bar)
            .layout(Layout::left_to_right(Align::Center)),
    );
    egui::Frame::NONE
        .fill(color(p.surface_raised))
        .stroke(Stroke::new(1.0, color(p.border_default)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(3))
        .show(&mut child, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let react = icon_button(ui, look, "heart", tr("Add a reaction"), false);
            egui::Popup::menu(&react).show(|ui| {
                ui.horizontal(|ui| {
                    for emoji in QUICK_REACTIONS {
                        if ui.button(RichText::new(emoji).size(18.0)).clicked() {
                            actions.push(Action::React(message.id, emoji.to_string()));
                            ui.close();
                        }
                    }
                });
                ui.separator();
                if let Some(emoji) = crate::emoji::picker(ui, look) {
                    actions.push(Action::React(message.id, emoji));
                    ui.close();
                }
            });
            if threads && icon_button(ui, look, "reply", tr("Reply in thread"), false).clicked() {
                actions.push(Action::OpenThread(message.id));
            }
            if icon_button(ui, look, "quote", tr("Quote"), false).clicked() {
                let root = main.model.thread.as_ref().map(|t| t.root.id);
                actions.push(Action::Quote {
                    message: message.id,
                    thread: if threads { None } else { root },
                });
            }
            if icon_button(ui, look, "forward", tr("Forward"), false).clicked() {
                actions.push(Action::Dialog(Dialog::Forward {
                    body: message.body.clone(),
                    author: message.author.display_name.clone(),
                    filter: String::new(),
                }));
            }
            let more = icon_button(ui, look, "more-horizontal", tr("More"), false);
            egui::Popup::menu(&more).show(|ui| more_menu(ui, main, look, message, mine, actions));
        });
}

/// What else can be done with a message.
fn more_menu(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    message: &Message,
    mine: bool,
    actions: &mut Vec<Action>,
) {
    use agora_core::content::{parse, Content};
    let content = parse(&message.body);
    let words = match &content {
        Content::Text(text) => Some(*text),
        Content::Poll(_) => Some(message.body.as_str()),
        Content::File { caption, .. } => Some(*caption),
        Content::History(_) => None,
    };
    if let Some(words) = words.filter(|w| !w.is_empty()) {
        if ui.button(tr("Copy text")).clicked() {
            actions.push(Action::Copy(words.to_string()));
        }
    }
    if let Content::File { attachment, .. } = &content {
        if ui.button(tr("Save file")).clicked() {
            actions.push(Action::SaveFile(attachment.clone()));
        }
    }
    let saved = main.model.is_saved(message.id);
    let label = if saved {
        tr("Remove from saved")
    } else {
        tr("Save for later")
    };
    if ui.button(label).clicked() {
        actions.push(Action::SetSaved(message.id, !saved));
    }
    let pinned = main.model.is_pinned(message.channel_id, message.id);
    let label = if pinned {
        tr("Unpin from channel")
    } else {
        tr("Pin to channel")
    };
    if ui.button(label).clicked() {
        actions.push(Action::SetPinned(message.id, !pinned));
    }
    let text = matches!(content, Content::Text(_));
    if mine && text && ui.button(tr("Edit")).clicked() {
        actions.push(Action::Dialog(Dialog::Edit {
            id: message.id,
            body: message.body.clone(),
        }));
    }
    if main.can_delete(message) {
        ui.separator();
        let delete = ui.add(egui::Button::new(
            RichText::new(tr("Delete")).color(color(look.palette.status_danger_fg)),
        ));
        if delete.clicked() {
            actions.push(Action::Dialog(Dialog::ConfirmDelete { id: message.id }));
        }
    }
}

/// The reactions to show under a message: a poll shows its votes itself.
fn shown_reactions(message: &Message) -> Vec<&Reaction> {
    let poll = agora_core::content::Poll::parse(&message.body);
    message
        .reactions
        .iter()
        .filter(|r| {
            poll.as_ref()
                .is_none_or(|p| crate::poll::answer(p, &r.emoji).is_none())
        })
        .collect()
}

fn has_reactions(message: &Message) -> bool {
    !shown_reactions(message).is_empty()
}

fn reactions(ui: &mut Ui, look: &Look, message: &Message, me: UserId, actions: &mut Vec<Action>) {
    let p = &look.palette;
    let shown = shown_reactions(message);
    if shown.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for Reaction {
            emoji,
            count,
            users,
        } in shown
        {
            let mine = users.contains(&me);
            let (fill, stroke, ink) = if mine {
                (p.accent_subtle, p.accent_default, p.accent_text)
            } else {
                (p.surface_sunken, p.border_subtle, p.text_secondary)
            };
            let button =
                egui::Button::new(RichText::new(format!("{emoji} {count}")).color(color(ink)))
                    .fill(color(fill))
                    .stroke(Stroke::new(1.0, color(stroke)))
                    .corner_radius(CornerRadius::same(10))
                    .selected(mine);
            if ui.add(button).clicked() {
                actions.push(Action::React(message.id, emoji.clone()));
            }
        }
    });
}

/// A file in a message. A picture shows as a thumbnail once it has been fetched (it is requested
/// the first time it is drawn); anything else, and a picture still on its way or that cannot be
/// decoded, is the file card. Either way the person can save the original.
fn file_message(
    ui: &mut Ui,
    look: &Look,
    attachment: &agora_core::content::Attachment,
    actions: &mut Vec<Action>,
) {
    use crate::preview::{self, Preview};
    let state = if preview::wanted(&attachment.mime, attachment.size) {
        let id = preview::id(attachment.file);
        let state = ui.data(|d| d.get_temp::<Preview>(id));
        if state.is_none() {
            ui.data_mut(|d| d.insert_temp(id, Preview::Loading));
            actions.push(Action::LoadPreview(attachment.clone()));
        }
        state
    } else {
        None
    };
    if let Some(Preview::Ready(texture, [w, h])) = state {
        let p = &look.palette;
        let size = picture_size(w as f32, h as f32, ui.available_width());
        let response = ui
            .add(
                egui::Image::new((texture.id(), size))
                    .corner_radius(10)
                    .sense(egui::Sense::click()),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tr("Save"));
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &attachment.name));
        ui.horizontal(|ui| {
            // The name is cut short, not the size after it.
            let room = (ui.available_width() - 72.0).max(0.0);
            ui.scope(|ui| {
                ui.set_max_width(room);
                ui.add(
                    egui::Label::new(
                        RichText::new(&attachment.name)
                            .size(font_size::CAPTION)
                            .color(color(p.text_secondary)),
                    )
                    .truncate(),
                );
            });
            ui.label(
                RichText::new(agora_core::content::human_size(attachment.size))
                    .size(font_size::CAPTION)
                    .color(color(p.text_tertiary)),
            );
        });
        if response.clicked() {
            actions.push(Action::SaveFile(attachment.clone()));
        }
    } else if widgets::file_card(ui, look, attachment) {
        actions.push(Action::SaveFile(attachment.clone()));
    }
}

/// What a message has attached: a voice message to listen to, or a file.
fn attached(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    attachment: &agora_core::content::Attachment,
    actions: &mut Vec<Action>,
) {
    match &attachment.voice {
        Some(voice) => crate::voice_view::card(ui, main, look, attachment, voice, actions),
        None => file_message(ui, look, attachment, actions),
    }
}

/// What a decrypted message carries: text, a file, or earlier messages shared with newcomers.
fn message_content(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    message: &Message,
    me: &str,
    actions: &mut Vec<Action>,
) {
    use agora_core::content::{parse, Content};
    let body = message.body.as_str();
    match parse(body) {
        Content::Text(text) => widgets::message_body(ui, look, text, me),
        Content::Poll(poll) => crate::poll::card(ui, &main.model, look, message, &poll, actions),
        Content::File {
            attachment,
            caption,
        } => {
            attached(ui, main, look, &attachment, actions);
            if !caption.is_empty() {
                widgets::message_body(ui, look, caption, me);
            }
        }
        Content::History(messages) => {
            let p = &look.palette;
            egui::Frame::NONE
                .fill(color(p.surface_sunken))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    let id = Id::unique(("agora-history", body));
                    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                    if history_header(ui, look, messages.len(), open) {
                        open = !open;
                        ui.data_mut(|d| d.insert_temp(id, open));
                    }
                    if !open {
                        return;
                    }
                    for shared in &messages {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(&shared.author)
                                    .strong()
                                    .color(color(p.text_primary)),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} · {}",
                                    date(shared.at),
                                    clock(shared.at)
                                ))
                                .size(font_size::CAPTION)
                                .color(color(p.text_tertiary)),
                            );
                        });
                        match parse(&shared.body) {
                            Content::File {
                                attachment,
                                caption,
                            } => {
                                attached(ui, main, look, &attachment, actions);
                                if !caption.is_empty() {
                                    widgets::message_body(ui, look, caption, me);
                                }
                            }
                            _ => widgets::message_body(ui, look, &shared.body, me),
                        }
                    }
                });
        }
    }
}

/// A picture as it shows in a message: never larger than itself, 360 by 270, or the room the
/// bubble has.
fn picture_size(w: f32, h: f32, room: f32) -> egui::Vec2 {
    let scale = (360.0 / w).min(270.0 / h).min(room.max(0.0) / w).min(1.0);
    egui::vec2(w * scale, h * scale)
}

/// The line that opens and closes the history a newcomer was given. Wraps, so it is never wider
/// than the bubble it sits in. Returns whether it was clicked.
fn history_header(ui: &mut Ui, look: &Look, count: usize, open: bool) -> bool {
    let p = &look.palette;
    let mut clicked = false;
    ui.horizontal(|ui| {
        icon(ui, "history", 14.0, color(p.text_secondary));
        let label = trf(
            "Earlier messages shared with new members ({})",
            &[&count.to_string()],
        );
        let room = (ui.available_width() - ent::layout::ICON_BUTTON - ui.spacing().item_spacing.x)
            .max(0.0);
        ui.scope(|ui| {
            ui.set_max_width(room);
            clicked |= ui
                .add(
                    egui::Button::new(
                        RichText::new(label)
                            .size(font_size::SMALL)
                            .strong()
                            .color(color(p.text_secondary)),
                    )
                    .wrap()
                    .frame(false),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked();
        });
        let chevron = if open { "chevron-up" } else { "chevron-down" };
        clicked |= icon_button(ui, look, chevron, tr("Show or hide"), false).clicked();
    });
    clicked
}

/// One line for lists and notifications, in the person's language.
pub fn preview(body: &str, max: usize) -> String {
    use agora_core::content::{parse, Content};
    match parse(body) {
        Content::Text(text) => agora_core::format::preview(text, max),
        Content::File { attachment, .. } => match &attachment.voice {
            Some(voice) => format!(
                "🎤 {} ({})",
                tr("Voice message"),
                agora_core::content::human_duration(voice.duration_ms)
            ),
            None => format!("📎 {}", attachment.name),
        },
        Content::Poll(poll) => agora_core::format::preview(&format!("📊 {}", poll.question), max),
        Content::History(messages) => trf(
            "Earlier messages shared with new members ({})",
            &[&messages.len().to_string()],
        ),
    }
}

fn pending_list(ui: &mut Ui, look: &Look, pending: &[Pending], actions: &mut Vec<Action>) {
    let p = &look.palette;
    for item in pending {
        ui.add_space(4.0);
        let right = ui.max_rect().right() - 16.0;
        let cap = bubbles::cap(ui.max_rect().width() - 32.0, true);
        let key = ui.scope_id().with(("pending", &item.nonce));
        bubbles::at_right(ui, key, right, cap, |ui| {
            bubbles::frame(look, true, true).show(ui, |ui| {
                ui.label(RichText::new(preview(&item.body, 300)).color(color(p.text_secondary)));
                if item.failed {
                    ui.horizontal(|ui| {
                        if ui
                            .link(
                                RichText::new(tr("Failed to send. Click to retry."))
                                    .color(color(p.status_danger_fg)),
                            )
                            .clicked()
                        {
                            actions.push(Action::Retry(item.nonce.clone()));
                        }
                        if ui.small_button(tr("Delete")).clicked() {
                            actions.push(Action::Discard(item.nonce.clone()));
                        }
                    });
                } else {
                    ui.label(
                        RichText::new(tr("Sending…"))
                            .size(font_size::CAPTION)
                            .color(color(p.text_tertiary)),
                    );
                }
            });
        });
    }
}

fn day_separator(ui: &mut Ui, look: &Look, at: Timestamp) {
    let p = &look.palette;
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    let text = date(at);
    let galley = ui.painter().layout_no_wrap(
        text,
        egui::FontId::proportional(font_size::CAPTION),
        color(p.text_secondary),
    );
    let half = galley.size().x / 2.0 + 10.0;
    let y = rect.center().y;
    let stroke = Stroke::new(1.0, color(p.border_subtle));
    ui.painter().line_segment(
        [pos2(rect.left() + 16.0, y), pos2(rect.center().x - half, y)],
        stroke,
    );
    ui.painter().line_segment(
        [
            pos2(rect.center().x + half, y),
            pos2(rect.right() - 16.0, y),
        ],
        stroke,
    );
    ui.painter().galley(
        rect.center() - galley.size() / 2.0,
        galley,
        color(p.text_secondary),
    );
}

fn new_messages_line(ui: &mut Ui, look: &Look) {
    let ink = color(look.palette.status_danger_fg);
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    let y = rect.center().y;
    ui.painter().line_segment(
        [pos2(rect.left() + 16.0, y), pos2(rect.right() - 120.0, y)],
        Stroke::new(1.0, ink),
    );
    ui.painter().text(
        pos2(rect.right() - 16.0, y),
        egui::Align2::RIGHT_CENTER,
        tr("New messages"),
        egui::FontId::proportional(font_size::CAPTION),
        ink,
    );
}

fn typing_line(
    ui: &mut Ui,
    look: &Look,
    model: &Model,
    channel: ChannelId,
    thread: Option<MessageId>,
    now: f64,
) {
    let names: Vec<&str> = model
        .typists(channel, thread, now)
        .iter()
        .map(|u| u.display_name.as_str())
        .collect();
    let text = match names.as_slice() {
        [] => String::new(),
        [one] => trf("{} is typing…", &[one]),
        many => trf("{} people are typing…", &[&many.len().to_string()]),
    };
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 18.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(
                RichText::new(text)
                    .size(font_size::CAPTION)
                    .color(color(look.palette.text_secondary)),
            );
        },
    );
}

fn composer(
    ui: &mut Ui,
    main: &mut Main,
    look: &Look,
    channel: ChannelId,
    thread: Option<MessageId>,
    hint: &str,
    actions: &mut Vec<Action>,
) {
    if let Some(recorder) = main
        .recorder
        .as_ref()
        .filter(|r| r.channel == channel && r.thread == thread)
    {
        crate::voice_view::recording(ui, look, recorder, actions);
        return;
    }
    let id = crate::voice_view::composer_id(channel, thread);
    let focused = ui.memory(|m| m.has_focus(id));
    let ctx = ui.ctx().clone();
    // `@name` completion: who matches what is being typed, and the keys that choose one.
    let cursor = egui::TextEdit::load_state(&ctx, id)
        .and_then(|s| s.cursor.char_range())
        .map(|r| usize::from(r.primary.index));
    let typed = main
        .drafts
        .get(&(channel, thread))
        .zip(cursor)
        .filter(|_| focused)
        .and_then(|(draft, c)| crate::mention::fragment(draft, c));
    let people: Vec<(String, String)> = match &typed {
        Some((_, fragment)) => main
            .model
            .workspace
            .and_then(|w| main.model.members.get(&w))
            .map(|list| {
                list.iter()
                    .filter(|m| m.user.id != main.model.me.id)
                    .filter(|m| {
                        crate::mention::matches(fragment, &m.user.username, &m.user.display_name)
                    })
                    .take(crate::mention::MAX_SUGGESTIONS)
                    .map(|m| (m.user.username.clone(), m.user.display_name.clone()))
                    .collect()
            })
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let choice_id = Id::unique(("mention-choice", id));
    let mut choice: usize = ui.data(|d| d.get_temp(choice_id)).unwrap_or(0);
    let mut picked: Option<usize> = None;
    if !people.is_empty() {
        let (down, up, accept) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::Tab)
                    || i.consume_key(Modifiers::NONE, Key::Enter),
            )
        });
        if down {
            choice = (choice + 1) % people.len();
        }
        if up {
            choice = (choice + people.len() - 1) % people.len();
        }
        choice = choice.min(people.len() - 1);
        if accept {
            picked = Some(choice);
        }
    } else {
        choice = 0;
    }
    ui.data_mut(|d| d.insert_temp(choice_id, choice));
    let command_to_send = main.behaviour.command_to_send;
    let send_key = focused
        && people.is_empty()
        && picked.is_none()
        && if command_to_send {
            ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter))
        } else {
            !ui.input(|i| i.modifiers.shift)
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
        };
    // Files dropped on the window go to the conversation open in the middle.
    let hovering =
        thread.is_none() && main.dialog.is_none() && ui.input(|i| !i.raw.hovered_files.is_empty());
    if thread.is_none() && main.dialog.is_none() {
        let dropped: Vec<std::path::PathBuf> = ui.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if !dropped.is_empty() {
            actions.push(Action::SendFiles {
                channel,
                thread,
                paths: dropped,
            });
        }
    }
    let draft = main.drafts.entry((channel, thread)).or_default();
    let mut move_cursor: Option<usize> = None;
    if let (Some(i), Some((at, _)), Some(c)) = (picked, &typed, cursor) {
        if let Some((username, _)) = people.get(i) {
            move_cursor = Some(crate::mention::complete(draft, *at, c, username));
        }
    }
    let mut send = send_key;
    let mut frame = cr::field_frame(look).inner_margin(Margin::symmetric(12, 6));
    if hovering {
        frame = frame.stroke(egui::Stroke::new(2.0, color(look.palette.border_focus)));
    }
    let hint = if hovering {
        tr("Drop the files to send them")
    } else {
        hint
    };
    // The conversation is laid out from the bottom up, where a box is placed before its height is
    // known: it takes the height it had, and the next frame corrects it when a line comes or goes.
    let height_id = id.with("height");
    let known: f32 = ui.data(|d| d.get_temp(height_id)).unwrap_or(40.0);
    let size = vec2(ui.available_width(), known);
    let quoted = main.quotes.get(&(channel, thread)).cloned();
    let mut unquote = false;
    let field = ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
        frame.show(ui, |ui| {
            if let Some(quote) = &quoted {
                unquote = quote_strip(ui, look, quote);
            }
            ui.horizontal(|ui| {
                let add = icon_button(ui, look, "new-item", tr("Add to the message"), false);
                egui::Popup::menu(&add).show(|ui| {
                    if ui.button(tr("Send files")).clicked() {
                        actions.push(Action::AttachFiles { channel, thread });
                    }
                    if ui.button(tr("Create a poll")).clicked() {
                        actions.push(Action::Dialog(Dialog::Poll(crate::poll::Draft::new(
                            channel, thread,
                        ))));
                    }
                });
                // Four buttons after the field, and the gaps between them.
                let width = ui.available_width()
                    - 3.0 * 28.0
                    - SEND_BUTTON
                    - 4.0 * ui.spacing().item_spacing.x;
                let response = ui.add(
                    TextEdit::multiline(draft)
                        .id(id)
                        .frame(egui::Frame::NONE)
                        .hint_text(hint)
                        .desired_rows(1)
                        .min_size(vec2(width, 28.0))
                        .align(egui::Align2::LEFT_CENTER)
                        .desired_width(width)
                        .lock_focus(true)
                        .return_key(Some(egui::KeyboardShortcut::new(
                            if command_to_send {
                                Modifiers::NONE
                            } else {
                                Modifiers::SHIFT
                            },
                            Key::Enter,
                        ))),
                );
                if response.changed() && !draft.trim().is_empty() {
                    actions.push(Action::Typing { channel, thread });
                }
                if let Some(at) = move_cursor {
                    set_cursor(&ctx, id, at);
                    response.request_focus();
                }
                if !people.is_empty() {
                    let mut clicked = None;
                    mention_popup(ui, look, response.rect, &people, choice, &mut clicked);
                    if let Some(i) = clicked {
                        if let (Some((at, _)), Some(c), Some((username, _))) =
                            (&typed, cursor, people.get(i))
                        {
                            let end = crate::mention::complete(draft, *at, c, username);
                            set_cursor(&ctx, id, end);
                            response.request_focus();
                        }
                    }
                }
                let wants_focus = if thread.is_some() {
                    false
                } else {
                    main.focus_composer
                };
                if wants_focus && main.dialog.is_none() {
                    response.request_focus();
                    main.focus_composer = false;
                }
                ui.with_layout(Layout::right_to_left(Align::Max), |ui| {
                    if send_button(ui, look, !draft.trim().is_empty()).clicked() {
                        send = true;
                    }
                    if !main.recorder.is_some()
                        && icon_button(ui, look, "microphone", tr("Record a voice message"), false)
                            .clicked()
                    {
                        actions.push(Action::RecordVoice { channel, thread });
                    }
                    if icon_button(ui, look, "attach", tr("Attach"), false).clicked() {
                        actions.push(Action::AttachFiles { channel, thread });
                    }
                    let smile = widgets::emoji_button(ui, look, tr("Add an emoji"), false);
                    egui::Popup::menu(&smile).show(|ui| {
                        if let Some(e) = crate::emoji::picker(ui, look) {
                            let at = crate::mention::insert(draft, cursor, &e);
                            set_cursor(&ctx, id, at);
                            ui.close();
                        }
                    });
                });
            });
        })
    });
    if unquote {
        actions.push(Action::Unquote { channel, thread });
    }
    let height = field.response.rect.height();
    if (height - known).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(height_id, height));
        ui.ctx().request_repaint();
    }
    if send {
        actions.push(Action::Send { channel, thread });
    }
}

const SEND_BUTTON: f32 = 30.0;

/// The send button: the accent while there is something to send.
fn send_button(ui: &mut Ui, look: &Look, ready: bool) -> egui::Response {
    let p = &look.palette;
    let sense = if ready {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(SEND_BUTTON, SEND_BUTTON), sense);
    let (fill, ink) = if !ready {
        (p.control_bg_hover, p.text_tertiary)
    } else if response.hovered() {
        (p.accent_hover, p.text_on_accent)
    } else {
        (p.accent_default, p.text_on_accent)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(9), color(fill));
    if let Some(i) = nodalia_theme::icons::get("send") {
        nodalia_theme::icons::paint(
            ui.painter(),
            rect.shrink(8.0),
            i,
            nodalia_theme::icons::Style::bold(color(ink)),
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ready, tr("Send")));
    response
}

/// The message being answered, above what is being written. True when it should go.
fn quote_strip(ui: &mut Ui, look: &Look, quote: &crate::app::Quote) -> bool {
    let p = &look.palette;
    let mut remove = false;
    ui.horizontal(|ui| {
        let (bar, _) = ui.allocate_exact_size(vec2(3.0, 34.0), Sense::hover());
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), color(p.accent_default));
        let room = ui.available_width() - 40.0;
        ui.allocate_ui_with_layout(vec2(room, 34.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(room);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(
                RichText::new(&quote.author)
                    .size(font_size::SMALL)
                    .strong()
                    .color(color(p.accent_text)),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(preview(&quote.body, 200))
                        .size(font_size::SMALL)
                        .color(color(p.text_secondary)),
                )
                .truncate(),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            remove = icon_button(ui, look, "close", tr("Don't quote"), false).clicked();
        });
    });
    ui.add_space(4.0);
    remove
}

/// Put the text cursor of the field `id` at character `at`.
/// Put the keyboard in a composer, `at` characters into its text.
pub fn focus_composer(
    ctx: &egui::Context,
    channel: ChannelId,
    thread: Option<MessageId>,
    at: usize,
) {
    let id = crate::voice_view::composer_id(channel, thread);
    ctx.memory_mut(|m| m.request_focus(id));
    set_cursor(ctx, id, at);
}

fn set_cursor(ctx: &egui::Context, id: Id, at: usize) {
    if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
        let cc = egui::text::CCursor::new(at);
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(cc)));
        state.store(ctx, id);
    }
}

/// The people matching an `@name`, above the composer.
fn mention_popup(
    ui: &mut Ui,
    look: &Look,
    field: Rect,
    people: &[(String, String)],
    choice: usize,
    clicked: &mut Option<usize>,
) {
    let p = &look.palette;
    egui::Area::new(Id::unique("mention-popup"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::LEFT_BOTTOM)
        .fixed_pos(pos2(field.left(), field.top() - 8.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::NONE
                .fill(color(p.surface_raised))
                .stroke(Stroke::new(1.0, color(p.border_default)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(4))
                .show(ui, |ui| {
                    ui.set_min_width(240.0);
                    for (i, (username, name)) in people.iter().enumerate() {
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(240.0, 30.0), Sense::click());
                        if i == choice || response.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(7),
                                color(p.accent_subtle),
                            );
                        }
                        ui.painter().text(
                            pos2(rect.left() + 8.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            name,
                            egui::FontId::proportional(font_size::BODY),
                            color(p.text_primary),
                        );
                        ui.painter().text(
                            pos2(rect.right() - 8.0, rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            format!("@{username}"),
                            egui::FontId::proportional(font_size::SMALL),
                            color(p.text_secondary),
                        );
                        if response.clicked() {
                            *clicked = Some(i);
                        }
                    }
                });
        });
}

// --- Right panel -------------------------------------------------------------------------------

fn context_panel(ui: &mut Ui, main: &mut Main, look: &Look, now: f64, actions: &mut Vec<Action>) {
    match main.panel {
        Panel::Thread if main.model.thread.is_some() => thread_panel(ui, main, look, now, actions),
        Panel::Search if main.results.is_some() => search_panel(ui, main, look, actions),
        Panel::Pins => pins_panel(ui, main, look, actions),
        Panel::Files => files_panel(ui, main, look, actions),
        _ => details_panel(ui, main, look, actions),
    }
}

fn thread_panel(ui: &mut Ui, main: &mut Main, look: &Look, now: f64, actions: &mut Vec<Action>) {
    panel_header(ui, look, tr("Thread"), true, actions);
    let Some(thread) = main.model.thread.clone() else {
        return;
    };
    let channel = thread.root.channel_id;
    let key = (channel, Some(thread.root.id));
    let follow = main.scroll.remove(&key).is_some_and(|memo| memo.to_latest);
    let pending: Vec<Pending> = main
        .model
        .pending
        .iter()
        .filter(|x| x.thread_root == Some(thread.root.id))
        .cloned()
        .collect();
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        ui.add_space(10.0);
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(ui.max_rect().shrink2(vec2(12.0, 0.0)))
                .layout(Layout::bottom_up(Align::Min)),
            |ui| {
                if !thread.root.deleted {
                    composer(
                        ui,
                        main,
                        look,
                        channel,
                        Some(thread.root.id),
                        tr("Reply…"),
                        actions,
                    );
                }
                typing_line(ui, look, &main.model, channel, Some(thread.root.id), now);
            },
        );
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("thread", thread.root.id.0))
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    message_item(ui, main, look, &thread.root, false, false, actions);
                    let count = thread.root.reply_count;
                    let label = if count == 0 {
                        tr("No replies yet").to_string()
                    } else if count == 1 {
                        tr("1 reply").to_string()
                    } else {
                        trf("{} replies", &[&count.to_string()])
                    };
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        ui.label(
                            RichText::new(label)
                                .size(font_size::SMALL)
                                .color(color(look.palette.text_secondary)),
                        );
                    });
                    if !thread.loaded {
                        ui.spinner();
                    }
                    let feed = Feed {
                        messages: &thread.replies,
                        notices: &[],
                        first_unread: None,
                        anchor: None,
                    };
                    message_list(ui, main, look, feed, false, actions);
                    pending_list(ui, look, &pending, actions);
                    if follow {
                        ui.scroll_to_cursor(Some(Align::BOTTOM));
                    }
                });
        });
    });
}

fn search_panel(ui: &mut Ui, main: &Main, look: &Look, actions: &mut Vec<Action>) {
    let p = &look.palette;
    panel_header(ui, look, tr("Search results"), true, actions);
    let Some((query, results)) = &main.results else {
        return;
    };
    egui::ScrollArea::vertical()
        .id_salt("panel-search")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                ui.label(RichText::new(format!("“{query}”")).color(color(p.text_secondary)));
            });
            message_rows(ui, main, look, results, tr("No results."), None, actions);
        });
}

/// The messages pinned to the open channel.
fn pins_panel(ui: &mut Ui, main: &Main, look: &Look, actions: &mut Vec<Action>) {
    panel_tabs(ui, look, 2, actions);
    let messages: Vec<Message> = main
        .model
        .channel
        .and_then(|c| main.model.pins.get(&c))
        .map(|pins| pins.iter().map(|p| p.message.clone()).collect())
        .unwrap_or_default();
    egui::ScrollArea::vertical()
        .id_salt(("panel-pins", main.model.channel.map(|c| c.0)))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(6.0);
            message_rows(
                ui,
                main,
                look,
                &messages,
                tr("Nothing is pinned here yet. Pin a message to keep it where everyone can find it."),
                Some((tr("Unpin"), &|id| Action::SetPinned(id, false))),
                actions,
            );
        });
}

/// The tabs of the details island.
fn panel_tabs(ui: &mut Ui, look: &Look, selected: usize, actions: &mut Vec<Action>) {
    ui.add_space(8.0);
    ui.scope_builder(
        UiBuilder::new().max_rect(ui.available_rect_before_wrap().shrink2(vec2(10.0, 0.0))),
        |ui| {
            let labels = [tr("Details"), tr("Files"), tr("Pinned")];
            match shell::tabs(ui, look, &labels, selected) {
                Some(0) => actions.push(Action::ClosePanel),
                Some(1) => actions.push(Action::OpenChannelFiles),
                Some(_) => actions.push(Action::OpenPins),
                None => {}
            }
        },
    );
    ui.add_space(4.0);
}

/// The files among the open conversation's newest messages.
fn files_panel(ui: &mut Ui, main: &Main, look: &Look, actions: &mut Vec<Action>) {
    panel_tabs(ui, look, 1, actions);
    egui::ScrollArea::vertical()
        .id_salt(("panel-files", main.model.channel.map(|c| c.0)))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let Some(files) = main.files.as_deref() else {
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.spinner();
                });
                return;
            };
            let shown: Vec<&Message> = files
                .iter()
                .filter(|m| Some(m.channel_id) == main.model.channel)
                .filter(|m| sections::attachment(m).is_some())
                .collect();
            if shown.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(tr("No files here yet."))
                            .color(color(look.palette.text_tertiary)),
                    );
                });
            }
            sections::file_rows(ui, main, look, &shown, false, actions);
        });
}

/// A list of messages with where each one is, shared by search, pins and saved. `remove` adds a
/// small button to each row.
pub fn message_rows(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    messages: &[Message],
    empty: &str,
    remove: Option<(&str, &dyn Fn(MessageId) -> Action)>,
    actions: &mut Vec<Action>,
) {
    let p = &look.palette;
    if messages.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            ui.add(egui::Label::new(RichText::new(empty).color(color(p.text_tertiary))).wrap());
        });
    }
    for m in messages {
        let where_ = main
            .model
            .channel_info(m.channel_id)
            .map(|c| {
                if c.kind == ChannelKind::Direct {
                    peer_name(c)
                } else {
                    format!("#{}", c.name)
                }
            })
            .unwrap_or_default();
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::click());
        if response.hovered() {
            ui.painter().rect_filled(
                rect.shrink2(vec2(6.0, 1.0)),
                CornerRadius::same(10),
                color(p.control_bg_hover),
            );
        }
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(14.0, 6.0))));
        child.label(
            RichText::new(format!(
                "{where_} · {} · {}",
                m.author.display_name,
                clock(m.created_at)
            ))
            .size(font_size::CAPTION)
            .color(color(p.text_secondary)),
        );
        child.add(
            egui::Label::new(RichText::new(preview(&m.body, 140)).color(color(p.text_primary)))
                .truncate(),
        );
        let mut removed = false;
        if let Some((label, make)) = remove {
            if response.hovered() {
                let button = Rect::from_min_size(
                    pos2(rect.right() - 86.0, rect.top() + 4.0),
                    vec2(72.0, 22.0),
                );
                let mut hover = ui.new_child(UiBuilder::new().max_rect(button));
                if hover.small_button(label).clicked() {
                    actions.push(make(m.id));
                    removed = true;
                }
            }
        }
        if response.clicked() && !removed {
            actions.push(Action::OpenResult(m.clone()));
        }
    }
}

/// A small caption above a group in a side island.
fn group_title(ui: &mut Ui, look: &Look, text: &str, extra: Option<String>) {
    let p = &look.palette;
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(text)
                .size(font_size::SMALL)
                .strong()
                .color(color(p.text_secondary)),
        );
        if let Some(extra) = extra {
            ui.label(
                RichText::new(extra)
                    .size(font_size::SMALL)
                    .color(color(p.text_tertiary)),
            );
        }
    });
    ui.add_space(4.0);
}

/// One full-width action in a side island: a bold icon, its name, and a hover fill. `danger`
/// inks it as a way out.
fn action_row(ui: &mut Ui, look: &Look, name: &str, label: &str, danger: bool) -> egui::Response {
    let p = &look.palette;
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), color(p.control_bg_hover));
    }
    let ink = if danger {
        color(p.status_danger_fg)
    } else {
        color(p.text_primary)
    };
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(8.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    icon(
        &mut child,
        name,
        18.0,
        if danger { ink } else { color(p.text_secondary) },
    );
    child.add_space(8.0);
    child.label(RichText::new(label).color(ink));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response
}

fn details_panel(ui: &mut Ui, main: &Main, look: &Look, actions: &mut Vec<Action>) {
    let p = &look.palette;
    panel_tabs(ui, look, 0, actions);
    let channel = main.model.current_channel().cloned();
    let ws = main.model.current_workspace().cloned();
    egui::ScrollArea::vertical()
        .id_salt(("panel-details", channel.as_ref().map(|c| c.id.0)))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(Margin {
                    left: 14,
                    right: 14,
                    top: 14,
                    bottom: 16,
                })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    if let Some(c) = &channel {
                        if c.kind == ChannelKind::Direct {
                            if let Some(peer) = &c.peer {
                                people::card(ui, main, look, peer);
                            }
                        } else {
                            channel_card(ui, main, look, c, ws.as_ref(), actions);
                        }
                        group_title(ui, look, tr("Actions"), None);
                        channel_actions(ui, main, look, c, ws.as_ref(), actions);
                    }
                    // A conversation with one person lists that person (above), not everyone
                    // in the workspace.
                    let direct = channel
                        .as_ref()
                        .is_some_and(|c| c.kind == ChannelKind::Direct);
                    let mut members = if direct {
                        Vec::new()
                    } else {
                        ws.as_ref()
                            .and_then(|w| main.model.members.get(&w.id).cloned())
                            .unwrap_or_default()
                    };
                    if !direct {
                        group_title(ui, look, tr("People"), Some(members.len().to_string()));
                        members.sort_by_key(|m| {
                            (
                                !main.model.online.contains(&m.user.id),
                                m.user.display_name.to_lowercase(),
                            )
                        });
                        for m in members {
                            let online = main.model.online.contains(&m.user.id);
                            let (rect, response) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 38.0),
                                Sense::click(),
                            );
                            if response.hovered() {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(10),
                                    color(p.control_bg_hover),
                                );
                            }
                            let mut child = ui.new_child(
                                UiBuilder::new()
                                    .max_rect(rect.shrink2(vec2(6.0, 0.0)))
                                    .layout(Layout::left_to_right(Align::Center)),
                            );
                            avatar(&mut child, look, &m.user, 26.0, Some(online));
                            child.add_space(8.0);
                            let words = Rect::from_min_max(
                                pos2(rect.left() + 48.0, rect.center().y - 16.0),
                                rect.max,
                            );
                            let mut words = child.new_child(
                                UiBuilder::new()
                                    .max_rect(words)
                                    .layout(Layout::top_down(Align::Min)),
                            );
                            words.scope(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.label(
                                    RichText::new(&m.user.display_name)
                                        .strong()
                                        .color(color(p.text_primary)),
                                );
                                let line = people::status_line(&m.user)
                                    .unwrap_or_else(|| format!("@{}", m.user.username));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(line)
                                            .size(font_size::CAPTION)
                                            .color(color(p.text_tertiary)),
                                    )
                                    .truncate(),
                                );
                            });
                            if response.clicked() {
                                actions.push(Action::OpenProfile(m.user.id));
                            }
                        }
                    }
                    if let Some(c) = &channel {
                        encryption(ui, main, look, c.id);
                    }
                });
        });
}

/// A small rounded label: a fact about the channel or a device, not something to click.
fn text_chip(ui: &mut Ui, look: &Look, text: &str) {
    let p = &look.palette;
    egui::Frame::NONE
        .fill(color(p.surface_raised))
        .stroke(Stroke::new(1.0, color(p.border_subtle)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .size(font_size::CAPTION)
                    .color(color(p.text_secondary)),
            );
        });
}

/// What the channel is: its name, topic and who can see it, in one island card.
fn channel_card(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    c: &Channel,
    ws: Option<&agora_protocol::Workspace>,
    actions: &mut Vec<Action>,
) {
    let p = &look.palette;
    egui::Frame::NONE
        .fill(color(p.surface_sunken))
        .stroke(Stroke::new(1.0, color(p.border_subtle)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            let can_edit = ws.is_some_and(|w| {
                agora_core::roles::can_manage_channel(
                    w.role,
                    c.kind,
                    c.joined,
                    c.created_by == Some(main.model.me.id),
                )
            });
            ui.horizontal_wrapped(|ui| {
                if c.topic.is_empty() {
                    ui.label(
                        RichText::new(tr("No topic yet"))
                            .italics()
                            .color(color(p.text_tertiary)),
                    );
                } else {
                    ui.label(RichText::new(&c.topic).color(color(p.text_secondary)));
                }
                if can_edit && icon_button(ui, look, "pencil", tr("Edit"), false).clicked() {
                    actions.push(Action::Dialog(Dialog::Topic {
                        channel: c.id,
                        topic: c.topic.clone(),
                    }));
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let who = if c.kind == ChannelKind::Private {
                    tr("Invited members only")
                } else {
                    tr("Everyone in the workspace")
                };
                text_chip(ui, look, who);
                text_chip(ui, look, &trf("Created {}", &[&date(c.created_at)]));
            });
            // On its own line: it is longer than what is left beside the others.
            text_chip(ui, look, tr("Encrypted end to end"));
            if ws.is_some_and(|w| w.role.can_invite()) {
                ui.add_space(6.0);
                if cr::primary_button(ui, look, tr("Invite"), true).clicked() {
                    actions.push(Action::Dialog(Dialog::Invite {
                        invite: None,
                        uses: 5,
                        hours: 168,
                    }));
                }
            }
        });
}

fn notify_name(level: agora_protocol::Notify) -> &'static str {
    use agora_protocol::Notify;
    match level {
        Notify::All => tr("All messages"),
        Notify::Mentions => tr("Only mentions"),
        Notify::Nothing => tr("Nothing"),
    }
}

/// How far this conversation may call for attention.
fn notify_row(ui: &mut Ui, look: &Look, c: &Channel, actions: &mut Vec<Action>) {
    use agora_protocol::Notify;
    let label = format!("{}: {}", tr("Notifications"), notify_name(c.notify));
    let row = action_row(ui, look, "bell", &label, false);
    egui::Popup::menu(&row).show(|ui| {
        // Everything in a direct conversation is for its two people.
        let levels: &[Notify] = if c.kind == ChannelKind::Direct {
            &[Notify::All, Notify::Nothing]
        } else {
            &[Notify::All, Notify::Mentions, Notify::Nothing]
        };
        for level in levels {
            if ui.radio(c.notify == *level, notify_name(*level)).clicked() {
                actions.push(Action::SetNotify(c.id, *level));
                ui.close();
            }
        }
    });
}

/// The things a person can do with the channel, one row each.
fn channel_actions(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    c: &Channel,
    ws: Option<&agora_protocol::Workspace>,
    actions: &mut Vec<Action>,
) {
    if c.joined && action_row(ui, look, "share", tr("Share earlier messages"), false).clicked() {
        actions.push(Action::Dialog(Dialog::ShareHistory {
            channel: c.id,
            count: 50,
        }));
    }
    if c.joined {
        notify_row(ui, look, c, actions);
    }
    if c.joined
        && c.kind != ChannelKind::Direct
        && action_row(ui, look, "link", tr("Integrations"), false).clicked()
    {
        actions.push(Action::OpenIntegrations(c.id));
    }
    let can_archive = ws.is_some_and(|w| {
        agora_core::roles::can_manage_channel(
            w.role,
            c.kind,
            c.joined,
            c.created_by == Some(main.model.me.id),
        )
    });
    if can_archive
        && action_row(
            ui,
            look,
            "archive",
            if c.archived {
                tr("Bring channel back")
            } else {
                tr("Archive channel")
            },
            false,
        )
        .clicked()
    {
        actions.push(Action::SetArchived(c.id, !c.archived));
    }
    if c.joined
        && c.kind != ChannelKind::Direct
        && action_row(ui, look, "log-out", tr("Leave channel"), true).clicked()
    {
        actions.push(Action::LeaveChannel(c.id));
    }
}

/// Which devices can read the open conversation, grouped by person, with the fingerprints people
/// can compare. Folded away until asked for: it is for checking, not for every day.
fn encryption(ui: &mut Ui, main: &Main, look: &Look, channel: ChannelId) {
    let p = &look.palette;
    let mine = main.secure.fingerprint().to_string();
    let names = main
        .model
        .workspace
        .and_then(|ws| main.model.members.get(&ws));
    // (person, fingerprints), in the order people first appear.
    let mut people: Vec<(String, Vec<String>)> = Vec::new();
    match main.model.devices.get(&channel) {
        Some(list) if !list.is_empty() => {
            for leaf in list {
                let print = agora_e2e::fingerprint(&leaf.public_key);
                let name = names
                    .and_then(|l| l.iter().find(|m| m.user.id == leaf.user))
                    .map_or_else(
                        || tr("Someone").to_string(),
                        |m| m.user.display_name.clone(),
                    );
                match people.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, prints)) => prints.push(print),
                    None => people.push((name, vec![print])),
                }
            }
        }
        _ => people.push((main.model.me.display_name.clone(), vec![mine.clone()])),
    }
    let devices: usize = people.iter().map(|(_, prints)| prints.len()).sum();
    group_title(ui, look, tr("Encryption"), None);
    egui::Frame::NONE
        .fill(color(p.surface_sunken))
        .stroke(Stroke::new(1.0, color(p.border_subtle)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                icon(ui, "shield-check", 18.0, color(p.accent_text));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(
                        RichText::new(tr("Encrypted end to end"))
                            .strong()
                            .color(color(p.text_primary)),
                    );
                    ui.label(
                        RichText::new(trf(
                            "{} devices can read this. The server cannot.",
                            &[&devices.to_string()],
                        ))
                        .size(font_size::SMALL)
                        .color(color(p.text_secondary)),
                    );
                    suite_lines(ui, main, look, channel);
                });
            });
            egui::CollapsingHeader::new(
                RichText::new(tr("Compare fingerprints"))
                    .size(font_size::SMALL)
                    .color(color(p.accent_text)),
            )
            .id_salt(("fingerprints", channel.0))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(tr(
                        "Compare them in person to be sure of who is on the other end.",
                    ))
                    .size(font_size::SMALL)
                    .color(color(p.text_tertiary)),
                );
                fingerprint_list(ui, look, &people, &mine);
            });
        });
}

/// Each person's device fingerprints. "This device" sits under its print: the two side by side
/// are wider than the details panel.
fn fingerprint_list(ui: &mut Ui, look: &Look, people: &[(String, Vec<String>)], mine: &str) {
    let p = &look.palette;
    for (name, prints) in people {
        ui.add_space(8.0);
        ui.label(RichText::new(name).strong().color(color(p.text_primary)));
        for print in prints {
            ui.label(
                RichText::new(print)
                    .monospace()
                    .size(font_size::CAPTION)
                    .color(color(p.text_secondary)),
            );
            if print == mine {
                text_chip(ui, look, tr("This device"));
            }
        }
    }
}

/// What the conversation's key agreement is, and a warning when it should be better than it is.
fn suite_lines(ui: &mut Ui, main: &Main, look: &Look, channel: ChannelId) {
    use agora_e2e::Suite;
    let p = &look.palette;
    let Some(security) = main.model.security.get(&channel) else {
        return;
    };
    let line = |ui: &mut Ui, text: String, tone: egui::Color32| {
        ui.label(RichText::new(text).size(font_size::SMALL).color(tone));
    };
    match security.suite {
        Some(Suite::Hybrid) => line(
            ui,
            tr("Post-quantum: keys are agreed with ML-KEM-768 and X25519.").to_owned(),
            color(p.text_secondary),
        ),
        Some(Suite::Classic) => {
            line(
                ui,
                tr("Classical key agreement (X25519): not protected against quantum computers yet.")
                    .to_owned(),
                color(p.text_secondary),
            );
            if security.upgradable {
                line(
                    ui,
                    tr("Every device here supports post-quantum encryption, but this conversation still uses the classical one.")
                        .to_owned(),
                    color(p.status_warning_fg),
                );
            }
        }
        None => {}
    }
    if security.downgraded {
        line(
            ui,
            tr("This server stopped accepting post-quantum keys it accepted before.").to_owned(),
            color(p.status_danger_fg),
        );
    }
}

// --- Toasts and time -------------------------------------------------------------------------------

pub fn toasts(ui: &mut Ui, app: &App, look: &Look) {
    ent::toasts(ui, look, app.toasts.iter().map(|t| t.text.as_str()));
}

fn local(at: Timestamp) -> Option<chrono::DateTime<chrono::Local>> {
    use chrono::TimeZone as _;
    chrono::Local.timestamp_millis_opt(at).single()
}

fn day(at: Timestamp) -> Option<chrono::NaiveDate> {
    local(at).map(|t| t.date_naive())
}

fn panel_header(ui: &mut Ui, look: &Look, title: &str, closable: bool, actions: &mut Vec<Action>) {
    if ent::panel_header(ui, look, title, closable) {
        actions.push(Action::ClosePanel);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_picture_stays_inside_the_room_its_bubble_has() {
        let narrow = super::picture_size(1600.0, 900.0, 280.0);
        assert_eq!(narrow.x, 280.0);
        assert!((narrow.y - 157.5).abs() < 0.01);
        assert_eq!(super::picture_size(1600.0, 900.0, 800.0).x, 360.0);
        assert_eq!(
            super::picture_size(100.0, 50.0, 800.0),
            egui::vec2(100.0, 50.0)
        );
        assert_eq!(super::picture_size(100.0, 50.0, -4.0), egui::Vec2::ZERO);
    }

    use super::*;

    #[test]
    fn grouped_messages_keep_the_same_text_column() {
        let ctx = egui::Context::default();
        let mut positions = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for grouped in [false, true] {
                ui.horizontal(|ui| {
                    message_gutter(ui, grouped, |ui| {
                        ui.allocate_exact_size(vec2(36.0, 36.0), egui::Sense::hover());
                    });
                    ui.add_space(10.0);
                    positions.push(ui.cursor().min.x);
                });
            }
        });
        output.textures_delta.clear();
        assert_eq!(positions.len(), 2);
        assert_eq!(positions.first(), positions.last());
    }

    #[test]
    fn a_row_too_wide_to_wrap_does_not_widen_the_rows_after_it() {
        let ctx = egui::Context::default();
        let mut widths = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_max_width(400.0);
            let room = ui.available_width();
            column_row(ui, Id::unique("wide"), |ui| {
                ui.allocate_exact_size(vec2(room + 300.0, 20.0), egui::Sense::hover());
            });
            widths = vec![room, ui.available_width()];
        });
        output.textures_delta.clear();
        assert_eq!(widths.first(), widths.last());
    }

    #[test]
    fn the_member_count_gives_way_to_the_channel_name() {
        assert!(shows_member_count(400.0, 80.0));
        assert!(!shows_member_count(200.0, 80.0));
    }

    #[test]
    fn this_devices_fingerprint_fits_a_narrow_details_panel() {
        let look = Look::new(*Mode::Light.palette());
        let ctx = egui::Context::default();
        let print = "F54E 99D0 FE4C 7818 4D99 76F3".to_string();
        let people = vec![("Ana".to_string(), vec![print.clone()])];
        let mut used = 0.0;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.scope(|ui| {
                ui.set_max_width(240.0);
                fingerprint_list(ui, &look, &people, &print);
                used = ui.min_rect().width();
            });
        });
        output.textures_delta.clear();
        assert!(used <= 240.5, "{used}");
    }

    #[test]
    fn the_shared_history_line_wraps_inside_a_narrow_bubble() {
        let look = Look::new(*Mode::Light.palette());
        let ctx = egui::Context::default();
        let mut used = 0.0;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.scope(|ui| {
                ui.set_max_width(200.0);
                history_header(ui, &look, 12, false);
                used = ui.min_rect().width();
            });
        });
        output.textures_delta.clear();
        assert!(used <= 200.5, "{used}");
    }
}
