// SPDX-License-Identifier: MIT OR Apache-2.0
//! Settings as a page of the window: a sidebar with everything that can be set, and the chosen
//! page beside it. The forms are the same ones the dialogs drew, so what they do is unchanged.

use egui::Ui;
use nodalia_theme::creator::{self as cr, Look};
use nodalia_theme::enterprise::shell::{self, SettingsEntry};

use crate::app::{Action, Main};
use crate::dialogs::{self, Dialog};
use crate::i18n::tr;
use crate::security::SecurityAction;
use crate::settings::Settings;

/// The dialogs that are pages of the settings rather than windows over the app.
pub fn is_page(dialog: &Dialog) -> bool {
    matches!(
        dialog,
        Dialog::Preferences
            | Dialog::Profile(_)
            | Dialog::Security(_)
            | Dialog::Organizations(_)
            | Dialog::Workspace { .. }
            | Dialog::Integrations(_)
    )
}

/// Whether the settings are on screen.
pub fn open(main: &Main) -> bool {
    main.dialog.as_ref().is_some_and(is_page)
}

/// The sidebar entry that stands for a page.
fn selected_of<'a>(dialog: &Dialog, pane: &'a str) -> &'a str {
    match dialog {
        Dialog::Profile(_) => "profile",
        Dialog::Security(_) => "security",
        Dialog::Organizations(_) => "organizations",
        Dialog::Workspace { .. } => "workspace",
        Dialog::Integrations(_) => "integrations",
        _ => pane,
    }
}

/// The groups of the sidebar, then what a click on each entry does.
pub fn sidebar(ui: &mut Ui, main: &Main, look: &Look, actions: &mut Vec<Action>) {
    shell::side_title(ui, look, tr("Settings"), None);
    let entry = |id, label, icon| SettingsEntry { id, label, icon };
    let panes = crate::prefs::panes();
    let computer: Vec<SettingsEntry> = panes
        .iter()
        .filter(|(id, ..)| *id != "account")
        .map(|&(id, label, icon)| entry(id, label, icon))
        .collect();
    let mut account = vec![
        entry("profile", tr("Your profile"), "user"),
        entry("security", tr("Security and devices"), "shield"),
    ];
    account.extend(
        panes
            .iter()
            .filter(|(id, ..)| *id == "account")
            .map(|&(id, label, icon)| entry(id, label, icon)),
    );
    let ws = main.model.current_workspace();
    let channel = main
        .model
        .current_channel()
        .filter(|c| c.joined && c.kind != agora_core::ChannelKind::Direct)
        .map(|c| c.id);
    let mut workspace = Vec::new();
    if ws.is_some_and(|w| w.role.can_invite()) {
        workspace.push(entry("workspace", tr("General"), "settings"));
    }
    if channel.is_some() {
        workspace.push(entry("integrations", tr("Integrations"), "branch"));
    }
    workspace.push(entry("organizations", tr("Organizations"), "users"));
    let groups: [(&str, &[SettingsEntry]); 3] = [
        (tr("This computer"), &computer),
        (tr("Your account"), &account),
        (tr("Workspace"), &workspace),
    ];
    let clicked = egui::ScrollArea::vertical()
        .id_salt("settings-sidebar")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let on = main
                .dialog
                .as_ref()
                .map_or(main.pane, |d| selected_of(d, main.pane));
            shell::settings_nav(ui, look, &groups, on)
        })
        .inner;
    let Some(id) = clicked else {
        return;
    };
    match id {
        "profile" => actions.push(Action::EditProfile),
        "security" => actions.push(Action::Security(SecurityAction::Load)),
        "organizations" => actions.push(Action::OpenOrganizations),
        "workspace" => {
            if let Some(w) = ws {
                actions.push(Action::Dialog(Dialog::Workspace {
                    id: w.id,
                    name: w.name.clone(),
                    pending: false,
                    remove: None,
                }));
            }
        }
        "integrations" => {
            if let Some(channel) = channel {
                actions.push(Action::OpenIntegrations(channel));
            }
        }
        pane => {
            if let Some((id, ..)) = panes.iter().find(|(id, ..)| *id == pane) {
                actions.push(Action::ShowPane(id));
            }
        }
    }
}

fn subtitle_of(page: &str) -> &'static str {
    match page {
        "appearance" => tr("How Ágora looks on this computer."),
        "messages" => tr("How you write and what others see while you do."),
        "notifications" => tr("When this computer tells you about new messages."),
        "language" => tr("The language of the interface, and how times and dates are written."),
        "account" => tr("Your session on this computer."),
        "profile" => tr("How other people see you."),
        "security" => {
            tr("Your password, second factor and the devices that can read your messages.")
        }
        "integrations" => tr("What other services can post in this channel."),
        "workspace" => tr("The workspace's name and the people in it."),
        _ => "",
    }
}

/// The chosen page. It is the same column whatever it holds, so nothing moves or changes size
/// from one page to the next.
pub fn page(
    ui: &mut Ui,
    main: &mut Main,
    settings: &mut Settings,
    look: &Look,
    actions: &mut Vec<Action>,
) {
    let Some(mut dialog) = main.dialog.take() else {
        return;
    };
    let which = selected_of(&dialog, main.pane).to_string();
    let title = match &dialog {
        Dialog::Preferences => crate::prefs::panes()
            .iter()
            .find(|(id, ..)| *id == main.pane)
            .map_or(tr("Preferences"), |(_, label, _)| *label),
        other => other.title(),
    };
    let sub = subtitle_of(&which);
    let mut close = false;
    shell::page(ui, look, &which, title, sub, |ui| {
        shell::card(ui, look, |ui| {
            if matches!(dialog, Dialog::Preferences) {
                crate::prefs::show(ui, main.pane, settings, look, actions);
            } else {
                dialogs::body(ui, main, settings, look, &mut dialog, actions, &mut close);
            }
        });
    });
    if close {
        actions.push(Action::CloseDialog);
    }
    // An action may have replaced the page this frame (it is applied after drawing).
    main.dialog = Some(dialog);
}

/// "Done" in the bar: back to the conversation.
pub fn done(ui: &mut Ui, look: &Look, actions: &mut Vec<Action>) {
    if cr::primary_button(ui, look, tr("Done"), true).clicked() {
        actions.push(Action::CloseDialog);
    }
}
