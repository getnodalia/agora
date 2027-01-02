// SPDX-License-Identifier: MIT OR Apache-2.0
//! The preference panes, one per subject, shown as settings pages. Every row writes to
//! [`Settings`]; the app applies and saves them when something changed.

use egui::Ui;
use nodalia_theme::creator;
use nodalia_theme::for_egui::color;
use nodalia_theme::office::{self, Look};
use nodalia_theme::office_prefs as rows;

use crate::app::Action;
use crate::chrome;
use crate::i18n::{tr, Lang};
use crate::settings::{DateFormat, NotifyAbout, Settings, Theme, WindowControls, UI_SCALES};

/// The panes, as the settings sidebar lists them: id, name and icon.
pub fn panes() -> [(&'static str, &'static str, &'static str); 5] {
    [
        ("appearance", tr("Appearance"), "palette"),
        ("messages", tr("Messages"), "comment"),
        ("notifications", tr("Notifications"), "bell"),
        ("language", tr("Language and time"), "globe"),
        ("account", tr("Sign-in"), "lock"),
    ]
}

/// One pane's rows.
pub fn show(
    ui: &mut Ui,
    pane: &str,
    settings: &mut Settings,
    look: &creator::Look,
    actions: &mut Vec<Action>,
) {
    let before = settings.clone();
    let look = Look::new(look.palette);
    match pane {
        "messages" => messages(ui, settings, &look),
        "notifications" => notifications(ui, settings, &look),
        "language" => language(ui, settings, &look),
        "account" => account(ui, settings, &look),
        _ => appearance(ui, settings, &look),
    }
    if *settings != before {
        actions.push(Action::SettingsChanged);
    }
}

/// One of `options` from its name in the drop-down, or `current` when nothing was picked.
fn choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    look: &Look,
    label: &str,
    current: &mut T,
    options: &[(T, &str)],
) {
    let ids: Vec<String> = (0..options.len()).map(|i| i.to_string()).collect();
    let list: Vec<(&str, &str)> = ids
        .iter()
        .zip(options)
        .map(|(id, (_, name))| (id.as_str(), *name))
        .collect();
    let at = options
        .iter()
        .position(|(value, _)| value == current)
        .and_then(|i| ids.get(i))
        .map_or("", String::as_str);
    if let Some(picked) = rows::dropdown_row(ui, look, label, label, at, &list) {
        if let Some((value, _)) = picked.parse().ok().and_then(|i: usize| options.get(i)) {
            *current = *value;
        }
    }
}

fn appearance(ui: &mut Ui, settings: &mut Settings, look: &Look) {
    office::settings(ui, "appearance", |ui| {
        let current = match settings.theme {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        };
        let names = [tr("System"), tr("Light"), tr("Dark")];
        if let Some(theme) = rows::theme_row(ui, look, tr("Theme"), current, names) {
            settings.theme = match theme {
                "light" => Theme::Light,
                "dark" => Theme::Dark,
                _ => Theme::System,
            };
        }
        let sizes = UI_SCALES.map(|s| (s, format!("{s} %")));
        let sizes: Vec<(u16, &str)> = sizes.iter().map(|(s, name)| (*s, name.as_str())).collect();
        choice(
            ui,
            look,
            tr("Interface size"),
            &mut settings.ui_scale,
            &sizes,
        );
        if chrome::NDL_CONTROLS_POSSIBLE {
            choice(
                ui,
                look,
                tr("Window buttons"),
                &mut settings.window_controls,
                &[
                    (WindowControls::Nodalia, tr("Nodalia")),
                    (WindowControls::System, tr("The desktop's own")),
                ],
            );
        }
    });
    if nodalia_app_icon::installed(ui.ctx()) {
        let code = crate::i18n::current().code();
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(nodalia_app_icon::texts(code).title)
                .font(egui::FontId::new(13.5, look.regular.clone()))
                .color(color(look.palette.text_primary)),
        );
        ui.add_space(4.0);
        nodalia_app_icon::preferences(ui, code);
    }
    ui.add_space(12.0);
    rows::toggle(
        ui,
        look,
        tr("Compact layout"),
        Some(tr("Less room between messages and between rows.")),
        &mut settings.compact,
    );
    rows::toggle(
        ui,
        look,
        tr("High contrast"),
        None,
        &mut settings.high_contrast,
    );
    rows::toggle(
        ui,
        look,
        tr("Reduce motion"),
        Some(tr("Panels and lists change at once, with no animation.")),
        &mut settings.reduced_motion,
    );
}

/// "System" and every language, by its own name.
fn languages() -> Vec<(Option<Lang>, &'static str)> {
    std::iter::once((None, tr("System")))
        .chain(Lang::ALL.iter().map(|&l| (Some(l), l.name())))
        .collect()
}

fn language(ui: &mut Ui, settings: &mut Settings, look: &Look) {
    office::settings(ui, "language", |ui| {
        choice(
            ui,
            look,
            tr("Language"),
            &mut settings.language,
            &languages(),
        );
        choice(
            ui,
            look,
            tr("Time format"),
            &mut settings.twelve_hours,
            &[(false, "15:45"), (true, "3:45 PM")],
        );
        choice(
            ui,
            look,
            tr("Date format"),
            &mut settings.date_format,
            &[
                (DateFormat::DayFirst, "21/12/2026"),
                (DateFormat::MonthFirst, "12/21/2026"),
                (DateFormat::Iso, "2026-12-21"),
            ],
        );
    });
}

fn messages(ui: &mut Ui, settings: &mut Settings, look: &Look) {
    let command = if cfg!(target_os = "macos") {
        "⌘+Enter"
    } else {
        "Ctrl+Enter"
    };
    office::settings(ui, "messages", |ui| {
        choice(
            ui,
            look,
            tr("Send with"),
            &mut settings.command_to_send,
            &[(false, "Enter"), (true, command)],
        );
    });
    office::hint(
        ui,
        look,
        if settings.command_to_send {
            tr("Enter starts a new line.")
        } else {
            tr("Shift+Enter starts a new line.")
        },
    );
    ui.add_space(12.0);
    let mut shown = !settings.hide_typing;
    if rows::toggle(
        ui,
        look,
        tr("Show others when I am typing"),
        None,
        &mut shown,
    ) {
        settings.hide_typing = !shown;
    }
    rows::toggle(
        ui,
        look,
        tr("The details panel"),
        Some(tr("Members, files and details beside the conversation.")),
        &mut settings.context_panel,
    );
}

fn notifications(ui: &mut Ui, settings: &mut Settings, look: &Look) {
    rows::toggle(
        ui,
        look,
        tr("Notify me about new messages"),
        Some(tr("Notifications never include message text or sender.")),
        &mut settings.notifications,
    );
    ui.add_space(8.0);
    ui.add_enabled_ui(settings.notifications, |ui| {
        office::settings(ui, "notifications", |ui| {
            choice(
                ui,
                look,
                tr("Notify me about"),
                &mut settings.notify_about,
                &[
                    (NotifyAbout::Everything, tr("Every conversation")),
                    (NotifyAbout::DirectMessages, tr("Direct messages only")),
                ],
            );
        });
    });
}

fn account(ui: &mut Ui, settings: &mut Settings, look: &Look) {
    rows::toggle(
        ui,
        look,
        tr("Keep me signed in on this computer"),
        Some(tr("When it is off, the session ends when the app closes.")),
        &mut settings.remember,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use nodalia_theme::enterprise::shell;

    #[test]
    fn every_pane_takes_the_same_room() {
        let look = creator::Look::new(*nodalia_theme::Mode::Light.palette());
        let columns: Vec<(f32, f32)> = panes()
            .into_iter()
            .map(|(pane, title, _)| {
                let ctx = egui::Context::default();
                let mut settings = Settings::default();
                let mut actions = Vec::new();
                let mut column = (0.0, 0.0);
                for _ in 0..3 {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(840.0, 700.0),
                        )),
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| {
                        shell::page(ui, &look, pane, title, "", |ui| {
                            column = (ui.max_rect().left(), ui.max_rect().width());
                            shell::card(ui, &look, |ui| {
                                show(ui, pane, &mut settings, &look, &mut actions);
                            });
                            // Nothing in a pane may spill out of the column.
                            assert!(
                                ui.min_rect().width() <= column.1 + 1.0,
                                "{pane} is {} wide",
                                ui.min_rect().width()
                            );
                        });
                    });
                    output.textures_delta.clear();
                }
                column
            })
            .collect();
        for column in &columns {
            assert_eq!(Some(column), columns.first(), "{columns:?}");
        }
    }
}
