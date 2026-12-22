//! Modal dialogs: create or join a workspace, create a channel, invite people, start a direct
//! conversation, edit a topic or a message, confirm a deletion, Preferences, About and the
//! keyboard shortcuts. Each has the NDL heading with a round close button.

use agora_core::{ChannelId, MessageId, OrganizationId, Role, UserId, WorkspaceId};
use agora_protocol::{GitHubEvent, Invite, Member, Organization, Workspace};
use egui::{vec2, Align, Id, Layout, RichText, TextEdit, Ui};
use nodalia_theme::creator::{self as cr, layout, Look};
use nodalia_theme::font_size;
use nodalia_theme::for_egui::color;

use crate::app::{Action, Main};
use crate::i18n::{self, tr, trf};
use crate::people::{self, avatar};
use crate::settings::Settings;

#[derive(Clone, Debug)]
pub struct OrganizationDialog {
    pub generation: u64,
    pub organizations: Vec<Organization>,
    pub selected: Option<OrganizationId>,
    pub workspaces: Vec<Workspace>,
    pub members: Vec<Member>,
    pub name: String,
    pub workspace_name: String,
    pub pending: bool,
    pub loaded: bool,
    pub details_loaded: bool,
}

#[derive(Clone, Debug)]
pub enum Dialog {
    GitHubEvents {
        generation: u64,
        workspace: WorkspaceId,
        events: Vec<GitHubEvent>,
        pending: bool,
        failed: bool,
    },
    CreateWorkspace {
        name: String,
    },
    JoinWorkspace {
        code: String,
    },
    CreateChannel {
        name: String,
        topic: String,
        private: bool,
    },
    /// Delete a workspace for good. The owner types its name to confirm.
    DeleteWorkspace {
        id: WorkspaceId,
        name: String,
        typed: String,
        pending: bool,
    },
    /// Rename a workspace, change roles and remove people. For owners and admins.
    Workspace {
        id: WorkspaceId,
        name: String,
        pending: bool,
        /// Someone about to be removed, waiting for the second click.
        remove: Option<UserId>,
    },
    /// Leave a workspace for good: its channels disappear from this person's sidebar.
    LeaveWorkspace {
        id: WorkspaceId,
        name: String,
        pending: bool,
    },
    /// The person's own profile, as others see it.
    Profile(Box<people::Editor>),
    /// Someone's profile.
    Person(UserId),
    /// Choose where to send what a message carries.
    Forward {
        body: String,
        author: String,
        filter: String,
    },
    Poll(crate::poll::Draft),
    Invite {
        invite: Option<Invite>,
        uses: u32,
        hours: u32,
    },
    NewDirect {
        filter: String,
    },
    Topic {
        channel: ChannelId,
        topic: String,
    },
    Edit {
        id: MessageId,
        body: String,
    },
    ConfirmDelete {
        id: MessageId,
    },
    /// Share the newest messages of a conversation again, for people who joined after them.
    ShareHistory {
        channel: ChannelId,
        count: usize,
    },
    Organizations(OrganizationDialog),
    Security(crate::security::SecurityDialog),
    Integrations(crate::integrations::IntegrationsDialog),
    Preferences,
    About,
    Shortcuts,
    Switcher {
        query: String,
        selected: usize,
    },
}

impl Dialog {
    pub fn create_channel() -> Dialog {
        Dialog::CreateChannel {
            name: String::new(),
            topic: String::new(),
            private: false,
        }
    }

    fn title(&self) -> &'static str {
        match self {
            Dialog::GitHubEvents { .. } => tr("GitHub activity"),
            Dialog::CreateWorkspace { .. } => tr("Create a workspace"),
            Dialog::JoinWorkspace { .. } => tr("Join a workspace"),
            Dialog::CreateChannel { .. } => tr("Create a channel"),
            Dialog::DeleteWorkspace { .. } => tr("Delete this workspace?"),
            Dialog::Workspace { .. } => tr("Manage this workspace"),
            Dialog::LeaveWorkspace { .. } => tr("Leave this workspace?"),
            Dialog::Profile(_) => tr("Your profile"),
            Dialog::Person(_) => tr("Profile"),
            Dialog::Forward { .. } => tr("Forward to…"),
            Dialog::Poll(_) => tr("Create a poll"),
            Dialog::Invite { .. } => tr("Invite people"),
            Dialog::NewDirect { .. } => tr("New direct message"),
            Dialog::Topic { .. } => tr("Topic"),
            Dialog::Edit { .. } => tr("Edit message"),
            Dialog::ConfirmDelete { .. } => tr("Delete this message?"),
            Dialog::ShareHistory { .. } => tr("Share earlier messages"),
            Dialog::Organizations(_) => tr("Organizations"),
            Dialog::Security(_) => tr("Security and devices"),
            Dialog::Integrations(_) => tr("Integrations"),
            Dialog::Preferences => tr("Preferences"),
            Dialog::About => tr("About Ágora"),
            Dialog::Shortcuts => tr("Keyboard shortcuts"),
            Dialog::Switcher { .. } => tr("Quick switcher"),
        }
    }
}

pub fn show(
    ctx: &egui::Context,
    main: &mut Main,
    settings: &mut Settings,
    look: &Look,
    actions: &mut Vec<Action>,
) {
    let Some(mut dialog) = main.dialog.take() else {
        return;
    };
    let p = &look.palette;
    let frame = cr::island(look)
        .inner_margin(20)
        .stroke(egui::Stroke::new(1.0, color(p.border_subtle)));
    let mut close = false;
    let response = egui::Modal::new(Id::unique("agora-dialog"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(match dialog {
                Dialog::Integrations(_) | Dialog::Workspace { .. } | Dialog::Profile(_) => 460.0,
                Dialog::Person(_) | Dialog::Poll(_) => 420.0,
                Dialog::Preferences => crate::prefs::WIDTH.min(ctx.content_rect().width() - 60.0),
                _ => 380.0,
            });
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(dialog.title())
                        .size(font_size::TITLE)
                        .strong()
                        .color(color(p.text_primary)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(layout::CLOSE, layout::CLOSE),
                        egui::Sense::hover(),
                    );
                    if cr::close_button(ui, look, rect, Id::unique("dialog-close")) {
                        close = true;
                    }
                });
            });
            ui.add_space(12.0);
            if matches!(
                dialog,
                Dialog::Preferences
                    | Dialog::Organizations(_)
                    | Dialog::Security(_)
                    | Dialog::Integrations(_)
                    | Dialog::Workspace { .. }
                    | Dialog::Profile(_)
            ) {
                let max_height = (ctx.content_rect().height() - 140.0).max(120.0);
                // The body is as tall as it needs, up to the window. egui sizes the scroller from
                // the previous frame and can come up a few points short, which clips the last
                // button, so ask for the height the content had.
                let key = Id::unique("dialog-body-height");
                let known: f32 = ctx.data(|d| d.get_temp(key)).unwrap_or(0.0);
                let out = egui::ScrollArea::vertical()
                    .id_salt("organization-dialog-body")
                    .max_height(max_height)
                    .min_scrolled_height(known.min(max_height))
                    .show(ui, |ui| {
                        // Beside the scroll bar, not under it.
                        if known > max_height {
                            ui.set_max_width(ui.available_width() - 14.0);
                        }
                        body(ui, main, settings, look, &mut dialog, actions, &mut close);
                    });
                ctx.data_mut(|d| d.insert_temp(key, out.content_size.y));
            } else {
                body(ui, main, settings, look, &mut dialog, actions, &mut close);
            }
        });
    if response.should_close() {
        close = true;
    }
    if close {
        actions.push(Action::CloseDialog);
    }
    // An action may have replaced the dialog this frame (it is applied after drawing).
    main.dialog = Some(dialog);
}

fn label(ui: &mut Ui, look: &Look, text: &str) -> egui::Response {
    ui.add_space(6.0);
    ui.label(
        RichText::new(text)
            .size(font_size::SMALL)
            .color(color(look.palette.text_secondary)),
    )
}

fn field(ui: &mut Ui, look: &Look, text: &mut String, focus: bool) -> egui::Response {
    let response = cr::field_frame(look)
        .inner_margin(egui::Margin::symmetric(8, 0))
        .show(ui, |ui| {
            ui.add(
                TextEdit::singleline(text)
                    .frame(egui::Frame::NONE)
                    .align(egui::Align2::LEFT_CENTER)
                    .desired_width(ui.available_width()),
            )
        })
        .inner;
    if focus && !response.has_focus() && ui.memory(|m| m.focused().is_none()) {
        response.request_focus();
    }
    response
}

/// A row of buttons pushed to the right. `with_layout` would hand the row all the height still
/// available and centre the buttons in it, so a dialog stretched to the window with the buttons
/// floating mid-way; the row is one button high instead.
fn button_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let height = ui.spacing().interact_size.y.max(32.0);
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), height),
        Layout::right_to_left(Align::Center),
        add,
    )
    .inner
}

fn buttons(ui: &mut Ui, look: &Look, confirm: &str, enabled: bool) -> (bool, bool) {
    ui.add_space(16.0);
    let mut out = (false, false);
    button_row(ui, |ui| {
        out.0 = cr::primary_button(ui, look, confirm, enabled).clicked();
        out.1 = cr::secondary_button(ui, look, tr("Cancel"), true).clicked();
    });
    out
}

fn members_of(main: &Main, workspace: WorkspaceId) -> usize {
    main.model.members.get(&workspace).map_or(0, Vec::len)
}

pub(crate) fn organization_role_label(role: Role) -> &'static str {
    match role {
        Role::Owner => tr("Owner"),
        Role::Admin => tr("Admin"),
        Role::Member => tr("Member"),
        Role::Guest => tr("Guest"),
    }
}

fn github_event_label(event: &str) -> &str {
    match event {
        "pull_request" => tr("Pull request"),
        "issues" => tr("Issue"),
        "issue_comment" | "pull_request_review_comment" => tr("Comment"),
        "pull_request_review" => tr("Review"),
        "workflow_run" | "check_run" | "check_suite" => tr("Build or check"),
        "release" => tr("Release"),
        "push" | "create" | "delete" => tr("Repository change"),
        "dependabot_alert" | "code_scanning_alert" | "secret_scanning_alert" => {
            tr("Security alert")
        }
        "ping" => tr("Connection test"),
        _ => event,
    }
}

fn github_action_label(action: &str) -> &str {
    match action {
        "opened" => tr("Opened"),
        "closed" => tr("Closed"),
        "reopened" => tr("Reopened"),
        "created" => tr("Created"),
        "edited" => tr("Edited"),
        "completed" => tr("Completed"),
        "published" => tr("Published"),
        "deleted" => tr("Deleted"),
        _ => action,
    }
}

/// The conversations a message can be sent on to, as a list to click.
fn forward_targets(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    body: &str,
    author: &str,
    filter: &str,
    actions: &mut Vec<Action>,
) {
    let p = &look.palette;
    let needle = filter.trim().to_lowercase();
    let (rooms, direct) = main.model.sidebar();
    let targets: Vec<_> = rooms
        .into_iter()
        .chain(direct)
        .filter(|c| !c.archived)
        .filter(|c| {
            needle.is_empty() || crate::model::peer_name(c).to_lowercase().contains(&needle)
        })
        .collect();
    if targets.is_empty() {
        ui.label(RichText::new(tr("No conversation matches.")).color(color(p.text_secondary)));
    }
    egui::ScrollArea::vertical()
        .id_salt("forward-targets")
        .max_height(300.0)
        .show(ui, |ui| {
            for c in targets {
                let name = crate::model::peer_name(c);
                let row = nodalia_theme::enterprise::Row::new(&name);
                let row = match &c.peer {
                    Some(peer) => row.avatar(people::seed_of(peer), None),
                    None if c.kind == agora_core::ChannelKind::Private => row.icon("lock"),
                    None => row.icon("hash"),
                };
                let response = row.show(ui, look);
                if let Some(peer) = &c.peer {
                    let face = egui::Rect::from_center_size(
                        egui::pos2(response.rect.left() + 18.0, response.rect.center().y),
                        vec2(20.0, 20.0),
                    );
                    people::over(ui, look, peer, face, None);
                }
                if response.clicked() {
                    actions.push(Action::Forward {
                        body: body.to_string(),
                        author: author.to_string(),
                        to: c.id,
                    });
                }
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn body(
    ui: &mut Ui,
    main: &Main,
    settings: &mut Settings,
    look: &Look,
    dialog: &mut Dialog,
    actions: &mut Vec<Action>,
    close: &mut bool,
) {
    let p = &look.palette;
    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
    match dialog {
        Dialog::GitHubEvents {
            events,
            pending,
            failed,
            ..
        } => {
            ui.label(tr("GitHub activity is visible to this workspace and the server. It is not end-to-end encrypted."));
            ui.add_space(8.0);
            if *pending {
                ui.label(tr("Working…"));
            } else if *failed {
                ui.label(tr("Could not load GitHub activity."));
            } else if events.is_empty() {
                ui.label(tr(
                    "No GitHub activity yet, or the integration is not configured.",
                ));
            } else {
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, |ui| {
                        for event in events.iter() {
                            let number = event
                                .object_number
                                .map_or_else(String::new, |n| format!(" #{n}"));
                            let action = event.action.as_deref().map(github_action_label);
                            let title = format!("{}{number}", github_event_label(&event.event));
                            let detail = action.map_or_else(String::new, |a| format!(" · {a}"));
                            ui.label(format!(
                                "{title}{detail} · {}",
                                crate::formats::date(event.received_at)
                            ));
                        }
                    });
            }
            ui.add_space(8.0);
            if ui
                .add_enabled(!*pending, egui::Button::new(tr("Refresh")))
                .clicked()
            {
                actions.push(Action::RefreshGitHubEvents);
            }
        }
        Dialog::Security(state) => crate::security::show(ui, look, state, actions),
        Dialog::Integrations(state) => crate::integrations::show(ui, look, state, actions),
        Dialog::Organizations(state) => {
            ui.label(tr("Companies contain separate workspaces. Membership alone does not grant access to every workspace."));
            if state.pending {
                ui.label(tr("Working…"));
            }
            if !state.loaded && !state.pending {
                ui.label(tr("Could not load organizations. Close and try again."));
            }
            if state.loaded {
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for organization in &state.organizations {
                            if ui
                                .add_enabled(
                                    !state.pending,
                                    egui::Button::new(&organization.name)
                                        .selected(state.selected == Some(organization.id)),
                                )
                                .clicked()
                            {
                                actions.push(Action::SelectOrganization(organization.id));
                            }
                        }
                        if state.organizations.is_empty() {
                            ui.label(tr("No organizations yet."));
                        }
                    });
                ui.add_enabled_ui(!state.pending, |ui| {
                    let name_label = label(ui, look, tr("Organization name"));
                    field(ui, look, &mut state.name, false).labelled_by(name_label.id);
                    if cr::primary_button(
                        ui,
                        look,
                        tr("Create organization"),
                        agora_core::validate::workspace_name(&state.name).is_ok(),
                    )
                    .clicked()
                    {
                        actions.push(Action::CreateOrganization(state.name.trim().to_owned()));
                    }
                });
                if let Some(org) = state
                    .organizations
                    .iter()
                    .find(|o| Some(o.id) == state.selected)
                {
                    ui.separator();
                    ui.label(RichText::new(&org.name).strong());
                    if !state.details_loaded && !state.pending {
                        ui.label(tr(
                            "Could not load organization details. Select it to retry.",
                        ));
                    }
                    if !state.details_loaded {
                        return;
                    }
                    ui.label(tr("Workspaces"));
                    egui::ScrollArea::vertical()
                        .id_salt("org-workspaces")
                        .max_height(100.0)
                        .show(ui, |ui| {
                            for workspace in &state.workspaces {
                                if ui
                                    .add_enabled(!state.pending, egui::Button::new(&workspace.name))
                                    .clicked()
                                {
                                    actions.push(Action::OpenOrganizationWorkspace(workspace.id));
                                }
                            }
                        });
                    if org.role == Role::Owner {
                        ui.add_enabled_ui(!state.pending, |ui| {
                            let name_label = label(ui, look, tr("Workspace name"));
                            field(ui, look, &mut state.workspace_name, false)
                                .labelled_by(name_label.id);
                            if cr::secondary_button(
                                ui,
                                look,
                                tr("Create workspace in organization"),
                                agora_core::validate::workspace_name(&state.workspace_name).is_ok(),
                            )
                            .clicked()
                            {
                                actions.push(Action::CreateOrganizationWorkspace(
                                    org.id,
                                    state.workspace_name.trim().to_owned(),
                                ));
                            }
                        });
                        ui.label(tr("Organization members"));
                        ui.label(tr("Only the owner can manage this organization; other organization roles have the same permissions."));
                        ui.label(tr("Changing an organization role does not change existing workspace access."));
                        egui::ScrollArea::vertical()
                            .id_salt("org-members")
                            .max_height(180.0)
                            .show(ui, |ui| {
                                for member in &state.members {
                                    ui.horizontal(|ui| {
                                        ui.label(format!(
                                            "{} (@{})",
                                            member.user.display_name, member.user.username
                                        ));
                                        if member.role == Role::Owner {
                                            ui.label(tr("Owner"));
                                        } else {
                                            let mut role = member.role;
                                            ui.add_enabled_ui(!state.pending, |ui| {
                                                egui::ComboBox::from_id_salt((
                                                    "org-role",
                                                    member.user.id.0,
                                                ))
                                                .selected_text(organization_role_label(role))
                                                .show_ui(ui, |ui| {
                                                    ui.selectable_value(
                                                        &mut role,
                                                        Role::Admin,
                                                        tr("Admin"),
                                                    );
                                                    ui.selectable_value(
                                                        &mut role,
                                                        Role::Member,
                                                        tr("Member"),
                                                    );
                                                    ui.selectable_value(
                                                        &mut role,
                                                        Role::Guest,
                                                        tr("Guest"),
                                                    );
                                                });
                                            });
                                            if role != member.role && !state.pending {
                                                actions.push(Action::SetOrganizationRole(
                                                    org.id,
                                                    member.user.id,
                                                    role,
                                                ));
                                            }
                                        }
                                    });
                                }
                            });
                    }
                }
            }
        }
        Dialog::CreateWorkspace { name } => {
            label(ui, look, tr("Workspace name"));
            field(ui, look, name, true);
            let ok = !name.trim().is_empty();
            let (confirm, cancel) = buttons(ui, look, tr("Create"), ok);
            if ok && (confirm || enter) {
                actions.push(Action::CreateWorkspace(name.trim().to_string()));
            }
            *close |= cancel;
        }
        Dialog::JoinWorkspace { code } => {
            label(ui, look, tr("Invitation code"));
            field(ui, look, code, true);
            let ok = !code.trim().is_empty();
            let (confirm, cancel) = buttons(ui, look, tr("Join"), ok);
            if ok && (confirm || enter) {
                actions.push(Action::JoinWorkspace(code.trim().to_string()));
            }
            *close |= cancel;
        }
        Dialog::CreateChannel {
            name,
            topic,
            private,
        } => {
            ui.label(
                RichText::new(tr(
                    "Channels keep a conversation about one subject in one place.",
                ))
                .color(color(p.text_secondary)),
            );
            label(ui, look, tr("Channel name"));
            field(ui, look, name, true);
            let checked = agora_core::validate::channel_name(name);
            let (hint, hint_color) = match &checked {
                Ok(clean) => (format!("#{clean}"), p.accent_text),
                Err(_) if name.trim().is_empty() => (
                    tr("Short and lower case, like design or launch-plan.").to_owned(),
                    p.text_tertiary,
                ),
                Err(_) => (
                    tr("Use letters, numbers and hyphens, up to 80 characters.").to_owned(),
                    p.status_danger_fg,
                ),
            };
            ui.label(
                RichText::new(hint)
                    .size(font_size::CAPTION)
                    .color(color(hint_color)),
            );
            label(ui, look, tr("Topic (optional)"));
            field(ui, look, topic, false);
            ui.add_space(8.0);
            ui.checkbox(private, tr("Private channel"));
            ui.label(
                RichText::new(if *private {
                    tr("Only the people you add can see it and read it.")
                } else {
                    tr("Everyone in the workspace can find it and join.")
                })
                .size(font_size::CAPTION)
                .color(color(p.text_tertiary)),
            );
            let ok = checked.is_ok();
            let (confirm, cancel) = buttons(ui, look, tr("Create"), ok);
            if ok && confirm {
                actions.push(Action::CreateChannel {
                    name: name.trim().to_string(),
                    topic: topic.trim().to_string(),
                    private: *private,
                });
            }
            *close |= cancel;
        }
        Dialog::DeleteWorkspace {
            id,
            name,
            typed,
            pending,
        } => {
            ui.label(
                RichText::new(trf(
                    "{} and everything in it will be deleted for good: every channel, message, file, task and integration, for all {} of its members. This cannot be undone.",
                    &[name, &members_of(main, *id).to_string()],
                ))
                .color(color(p.text_primary)),
            );
            label(ui, look, &trf("Type {} to confirm", &[name]));
            field(ui, look, typed, true);
            let ok = typed.trim() == name.as_str() && !*pending;
            ui.add_space(16.0);
            let mut cancel = false;
            let mut confirm = false;
            button_row(ui, |ui| {
                confirm =
                    crate::widgets::danger_button(ui, look, tr("Delete workspace"), ok).clicked();
                cancel = cr::secondary_button(ui, look, tr("Cancel"), true).clicked();
            });
            if ok && (confirm || enter) {
                actions.push(Action::DeleteWorkspace(*id, name.clone()));
            }
            *close |= cancel;
        }
        Dialog::Workspace {
            id,
            name,
            pending,
            remove,
        } => {
            let my_role = main
                .model
                .workspaces
                .iter()
                .find(|w| w.id == *id)
                .map_or(Role::Guest, |w| w.role);
            label(ui, look, tr("Workspace name"));
            field(ui, look, name, false);
            let clean = agora_core::validate::workspace_name(name);
            let current = main
                .model
                .workspaces
                .iter()
                .find(|w| w.id == *id)
                .map(|w| w.name.as_str());
            let changed = clean.as_ref().is_ok_and(|c| Some(c.as_str()) != current);
            ui.add_space(8.0);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 34.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    if cr::primary_button(ui, look, tr("Rename"), changed && !*pending).clicked() {
                        actions.push(Action::RenameWorkspace(*id, name.trim().to_owned()));
                    }
                },
            );
            ui.add_space(8.0);
            ui.separator();
            ui.label(
                RichText::new(tr("People"))
                    .size(font_size::SMALL)
                    .strong()
                    .color(color(p.text_secondary)),
            );
            ui.label(
                RichText::new(tr(
                    "Owners can change anyone's role. Admins manage members and guests.",
                ))
                .size(font_size::CAPTION)
                .color(color(p.text_tertiary)),
            );
            ui.add_space(4.0);
            let mut members = main.model.members.get(id).cloned().unwrap_or_default();
            members.sort_by_key(|m| {
                let rank = match m.role {
                    Role::Owner => 0,
                    Role::Admin => 1,
                    Role::Member => 2,
                    Role::Guest => 3,
                };
                (rank, m.user.display_name.to_lowercase())
            });
            for member in members {
                let me = member.user.id == main.model.me.id;
                ui.horizontal(|ui| {
                    avatar(
                        ui,
                        look,
                        &member.user,
                        24.0,
                        Some(main.model.online.contains(&member.user.id)),
                    );
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            RichText::new(&member.user.display_name).color(color(p.text_primary)),
                        );
                        ui.label(
                            RichText::new(format!("@{}", member.user.username))
                                .size(font_size::CAPTION)
                                .color(color(p.text_tertiary)),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let can_remove = !me
                            && !*pending
                            && agora_core::roles::can_remove_member(my_role, member.role);
                        if *remove == Some(member.user.id) {
                            if crate::widgets::danger_button(ui, look, tr("Remove"), true).clicked()
                            {
                                actions.push(Action::RemoveMember(*id, member.user.id));
                            }
                            if cr::secondary_button(ui, look, tr("Cancel"), true).clicked() {
                                *remove = None;
                            }
                        } else {
                            if can_remove
                                && cr::secondary_button(ui, look, tr("Remove…"), true).clicked()
                            {
                                *remove = Some(member.user.id);
                            }
                            let choices: Vec<Role> =
                                [Role::Owner, Role::Admin, Role::Member, Role::Guest]
                                    .into_iter()
                                    .filter(|to| {
                                        *to == member.role
                                            || (!me
                                                && agora_core::roles::can_set_role(
                                                    my_role,
                                                    member.role,
                                                    *to,
                                                ))
                                    })
                                    .collect();
                            if choices.len() > 1 && !*pending {
                                let mut role = member.role;
                                egui::ComboBox::from_id_salt(("workspace-role", member.user.id.0))
                                    .selected_text(organization_role_label(role))
                                    .width(96.0)
                                    .show_ui(ui, |ui| {
                                        for choice in &choices {
                                            ui.selectable_value(
                                                &mut role,
                                                *choice,
                                                organization_role_label(*choice),
                                            );
                                        }
                                    });
                                if role != member.role {
                                    actions.push(Action::SetMemberRole(*id, member.user.id, role));
                                }
                            } else {
                                ui.label(
                                    RichText::new(organization_role_label(member.role))
                                        .color(color(p.text_secondary)),
                                );
                            }
                        }
                    });
                });
            }
            if *pending {
                ui.label(tr("Working…"));
            }
        }
        Dialog::LeaveWorkspace { id, name, pending } => {
            ui.label(
                RichText::new(trf(
                    "You will leave {} and lose access to its channels and messages. You can come back with a new invitation.",
                    &[name],
                ))
                .color(color(p.text_primary)),
            );
            ui.add_space(16.0);
            let (mut confirm, mut cancel) = (false, false);
            button_row(ui, |ui| {
                confirm = crate::widgets::danger_button(ui, look, tr("Leave workspace"), !*pending)
                    .clicked();
                cancel = cr::secondary_button(ui, look, tr("Cancel"), true).clicked();
            });
            if confirm {
                actions.push(Action::RemoveMember(*id, main.model.me.id));
            }
            *close |= cancel;
        }
        Dialog::Profile(editor) => {
            *close |= people::edit_profile(ui, main, look, editor, actions);
        }
        Dialog::Person(id) => people::view_profile(ui, main, look, *id, actions),
        Dialog::Poll(draft) => *close |= crate::poll::edit(ui, look, draft, actions),
        Dialog::Forward {
            body,
            author,
            filter,
        } => {
            field(ui, look, filter, true);
            ui.add_space(8.0);
            forward_targets(ui, main, look, body, author, filter, actions);
        }
        Dialog::Invite {
            invite,
            uses,
            hours,
        } => match invite {
            Some(invite) => {
                ui.label(
                    RichText::new(tr(
                        "Shown once. Share it privately: whoever has it can join.",
                    ))
                    .color(color(p.text_secondary)),
                );
                ui.add_space(8.0);
                cr::field_frame(look).inner_margin(10).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(&invite.code)
                            .monospace()
                            .size(font_size::LARGE)
                            .color(color(p.text_primary)),
                    );
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "{}: {} · {}",
                        tr("Uses"),
                        invite.max_uses,
                        crate::formats::date(invite.expires_at)
                    ))
                    .size(font_size::CAPTION)
                    .color(color(p.text_tertiary)),
                );
                ui.add_space(12.0);
                button_row(ui, |ui| {
                    if cr::primary_button(ui, look, tr("Close"), true).clicked() {
                        *close = true;
                    }
                    if cr::secondary_button(ui, look, tr("Copy the code"), true).clicked() {
                        actions.push(Action::Copy(invite.code.clone()));
                    }
                });
            }
            None => {
                ui.label(
                    RichText::new(tr("Make a code that lets people join this workspace. Each use lets one person in, until the code runs out or expires."))
                        .color(color(p.text_secondary)),
                );
                label(ui, look, tr("Uses"));
                ui.horizontal(|ui| {
                    for n in [1, 5, 10, 25, 100] {
                        ui.selectable_value(uses, n, n.to_string());
                    }
                });
                label(ui, look, tr("Expires after"));
                ui.horizontal(|ui| {
                    for (h, text) in [(24, "24 h"), (168, "7 d"), (720, "30 d")] {
                        ui.selectable_value(hours, h, text);
                    }
                });
                let (confirm, cancel) = buttons(ui, look, tr("Create"), true);
                if confirm {
                    actions.push(Action::CreateInvite {
                        max_uses: *uses,
                        hours: *hours,
                    });
                }
                *close |= cancel;
            }
        },
        Dialog::NewDirect { filter } => {
            field(ui, look, filter, true);
            ui.add_space(8.0);
            let needle = filter.trim().to_lowercase();
            let members = main
                .model
                .workspace
                .and_then(|w| main.model.members.get(&w))
                .cloned()
                .unwrap_or_default();
            let others: Vec<_> = members
                .into_iter()
                .filter(|m| m.user.id != main.model.me.id)
                .filter(|m| {
                    needle.is_empty()
                        || m.user.username.contains(&needle)
                        || m.user.display_name.to_lowercase().contains(&needle)
                })
                .collect();
            if others.is_empty() {
                ui.label(
                    RichText::new(tr("Nobody else is here yet. Invite someone first."))
                        .color(color(p.text_secondary)),
                );
            }
            egui::ScrollArea::vertical()
                .max_height(300.0)
                .show(ui, |ui| {
                    for m in others {
                        ui.horizontal(|ui| {
                            avatar(
                                ui,
                                look,
                                &m.user,
                                24.0,
                                Some(main.model.online.contains(&m.user.id)),
                            );
                            if ui
                                .selectable_label(
                                    false,
                                    format!("{}  @{}", m.user.display_name, m.user.username),
                                )
                                .clicked()
                            {
                                actions.push(Action::OpenDirect(m.user.id));
                            }
                        });
                    }
                });
        }
        Dialog::Topic { channel, topic } => {
            field(ui, look, topic, true);
            let (confirm, cancel) = buttons(ui, look, tr("Save"), true);
            if confirm || enter {
                actions.push(Action::UpdateTopic(*channel, topic.trim().to_string()));
            }
            *close |= cancel;
        }
        Dialog::Edit { id, body } => {
            cr::field_frame(look).inner_margin(8).show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(body)
                        .frame(egui::Frame::NONE)
                        .desired_rows(4)
                        .desired_width(ui.available_width()),
                );
            });
            let ok = !body.trim().is_empty();
            let (confirm, cancel) = buttons(ui, look, tr("Save"), ok);
            if ok && confirm {
                actions.push(Action::SaveEdit(*id, body.trim_end().to_string()));
            }
            *close |= cancel;
        }
        Dialog::ConfirmDelete { id } => {
            ui.label(
                RichText::new(tr("It disappears for everyone in the conversation, and replies to it keep their place. This cannot be undone."))
                    .color(color(p.text_secondary)),
            );
            ui.add_space(16.0);
            let (mut confirm, mut cancel) = (false, false);
            button_row(ui, |ui| {
                confirm = crate::widgets::danger_button(ui, look, tr("Delete"), true).clicked();
                cancel = cr::secondary_button(ui, look, tr("Cancel"), true).clicked();
            });
            if confirm {
                actions.push(Action::Delete(*id));
            }
            *close |= cancel;
        }
        Dialog::ShareHistory { channel, count } => {
            ui.label(
                RichText::new(tr("Messages are encrypted for the people in a conversation when they are sent, so someone who joins later cannot read what came before. This sends a copy of the newest messages to everyone in it now."))
                    .color(color(p.text_secondary)),
            );
            label(ui, look, tr("How many messages"));
            ui.horizontal(|ui| {
                for n in [25, 50, 100] {
                    ui.selectable_value(count, n, n.to_string());
                }
            });
            let (confirm, cancel) = buttons(ui, look, tr("Share"), true);
            if confirm {
                actions.push(Action::ShareHistory(*channel, *count));
            }
            *close |= cancel || confirm;
        }
        Dialog::Preferences => crate::prefs::show(ui, settings, look, actions),
        Dialog::About => about(ui, look),
        Dialog::Shortcuts => shortcuts(ui, look, settings.command_to_send),
        Dialog::Switcher { query, selected } => {
            crate::switcher::show(ui, main, look, query, selected, actions, close)
        }
    }
}

fn about(ui: &mut Ui, look: &Look) {
    use nodalia_theme::about::{self as ndl_about, Info, Link};
    let p = &look.palette;
    let version = trf("Version {}", &[env!("CARGO_PKG_VERSION")]);
    let links = [
        Link {
            label: tr("Website"),
            url: "https://getnodalia.com/agora",
        },
        Link {
            label: "GitHub",
            url: "https://github.com/getnodalia/agora",
        },
        Link {
            label: tr("Report an issue"),
            url: "https://github.com/getnodalia/agora/issues",
        },
    ];
    let info = Info {
        name: "Ágora",
        version: &version,
        tagline: tr("Open source, self-hosted team chat."),
        suite: tr("Part of Nodalia · Enterprise"),
        links: &links,
        footer: "MIT OR Apache-2.0 · © Nodalia",
    };
    let texture = crate::icon::texture(ui.ctx());
    let page = ndl_about::page(ui, look, &info, |ui, rect| {
        egui::Image::new(&texture)
            .fit_to_exact_size(rect.size())
            .corner_radius(egui::CornerRadius::same((rect.width() * 0.22) as u8))
            .paint_at(ui, rect);
    });
    if let Some(link) = page.picked.and_then(|i| links.get(i)) {
        ui.ctx().open_url(egui::OpenUrl::new_tab(link.url));
    }
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(tr("Messages are end-to-end encrypted with MLS: the server stores only ciphertext. Use TLS (https) for any server outside your computer."))
                .size(font_size::SMALL)
                .color(color(p.status_warning_fg)),
        );
        ui.add_space(6.0);
        ui.label(RichText::new(crate::icon::CREDIT).size(font_size::CAPTION).color(color(p.text_tertiary)));
    });
    let _ = i18n::current();
}

fn shortcuts(ui: &mut Ui, look: &Look, command_to_send: bool) {
    let p = &look.palette;
    let command = if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl"
    };
    let (send, new_line) = if command_to_send {
        (format!("{command}+Enter"), "Enter".to_string())
    } else {
        ("Enter".to_string(), "Shift+Enter".to_string())
    };
    let rows = [
        (tr("Send"), send),
        (tr("New line"), new_line),
        (tr("Quick switcher"), format!("{command}+K")),
        (tr("Search messages"), format!("{command}+F")),
        (tr("Complete a mention"), "Tab".to_string()),
        (tr("Move between channels"), "Alt+↑ / Alt+↓".to_string()),
        (tr("Close the thread"), "Esc".to_string()),
        (tr("Preferences"), format!("{command}+,")),
    ];
    egui::Grid::new("shortcuts")
        .num_columns(2)
        .spacing(vec2(24.0, 8.0))
        .show(ui, |ui| {
            for (what, keys) in rows {
                ui.label(RichText::new(what).color(color(p.text_primary)));
                ui.label(
                    RichText::new(keys)
                        .monospace()
                        .color(color(p.text_secondary)),
                );
                ui.end_row();
            }
        });
}
