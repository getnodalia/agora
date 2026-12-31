//! The app: which screen is showing, the replies coming back from the network, and the actions
//! the screens ask for. Drawing lives in `signin.rs`, `view.rs` and `dialogs.rs`; they read the
//! state and return [`Action`]s, which this file carries out after the frame is drawn.

use std::collections::HashMap;
use std::path::PathBuf;

use agora_client::{Client, ClientError, Realtime, RealtimeEvent, Secure};
use agora_core::{ChannelId, ChannelKind, MessageId, OrganizationId, Role, UserId, WorkspaceId};
use agora_protocol::{
    CallLeftReason, ClientFrame, CreateChannelRequest, CreateInviteRequest, Invite, Message,
    RegisterRequest, ServerEvent, ServerInfo, SessionResponse,
};
use nodalia_theme::creator::Look;
use nodalia_theme::for_egui::{self, Appearance};
use nodalia_theme::{Accent, Mode};

use crate::i18n::{self, tr, trf};
use crate::model::{Connection, Effect, Model, Outgoing, Pending};
use crate::net::{self, Net, Reply};
use crate::settings::{self, SavedSession, Settings, Theme, WindowControls};
use crate::{chrome, dialogs, signin, view};

/// Seconds between two typing notices for the same draft.
const TYPING_EVERY: f64 = 3.0;
const TOAST_SECONDS: f64 = 6.0;

pub struct App {
    pub net: Net,
    pub dir: Option<PathBuf>,
    pub settings: Settings,
    pub screen: Screen,
    pub toasts: Vec<Toast>,
    applied: Option<(Theme, bool, bool, bool, u16)>,
    decorated: Option<bool>,
    was_focused: bool,
    updates: crate::updates::Runtime,
    /// The menus in the desktop's top bar, where it has one.
    #[cfg(target_os = "linux")]
    global_menu: Option<crate::linux_menu::GlobalMenu>,
}

#[allow(clippy::large_enum_variant)]
pub enum Screen {
    SignIn(signin::Form),
    /// Checking a saved session.
    Restoring,
    Main(Box<Main>),
}

pub struct Toast {
    pub text: String,
    pub until: f64,
}

/// The signed-in state.
pub struct Main {
    pub client: Client,
    /// This device's end-to-end encryption: every message is sent and read through it.
    pub secure: Secure,
    pub model: Model,
    pub realtime: Option<Realtime>,
    /// The call this device is in, if any.
    pub call: Option<crate::call::Call>,
    /// The channel whose call key is being fetched to join its call.
    joining: Option<ChannelId>,
    last_key_request: f64,
    /// Unsent text, per channel and thread.
    pub drafts: HashMap<(ChannelId, Option<MessageId>), String>,
    /// The message each unsent text answers.
    pub quotes: HashMap<(ChannelId, Option<MessageId>), Quote>,
    pub dialog: Option<dialogs::Dialog>,
    organization_generation: u64,
    pub search: String,
    pub results: Option<(String, Vec<Message>)>,
    pub panel: Panel,
    /// The rail's section on screen.
    pub section: crate::sections::Section,
    /// The chat section shows everything unread instead of a conversation.
    pub inbox: bool,
    /// The conversation a section is narrowed to.
    pub filter: Option<ChannelId>,
    /// The preference pane last shown.
    pub pane: &'static str,
    /// Messages that name this person; `None` while they are looked for.
    pub mentions: Option<Vec<Message>>,
    /// Messages that carry a file; `None` while they are looked for.
    pub files: Option<Vec<Message>>,
    /// The message under the pointer, and whether it is in the main list (not the thread panel).
    pub hovered: Option<(MessageId, bool)>,
    pub last_typing: f64,
    /// What Preferences says about the conversation screens.
    pub behaviour: settings::Behaviour,
    last_notification: Option<f64>,
    pub focus_composer: bool,
    pub focus_search: bool,
    /// What each open conversation's (or thread's) scroll view remembers between frames.
    pub scroll: HashMap<(ChannelId, Option<MessageId>), crate::scroll::Memo>,
    /// Things to tell the person, shown as toasts.
    pub notices: Vec<String>,
    /// The account was just deleted: the app signs out and forgets this computer.
    pub account_deleted: bool,
    /// The voice message being recorded.
    pub recorder: Option<crate::voice::Recorder>,
    /// The voice message being listened to.
    pub player: Option<crate::voice::Player>,
    /// The voice message being fetched, by its file's id, and where to start it.
    pub voice_loading: Option<(i64, f32)>,
    pub voice_speed: f32,
    /// The call fills the whole window (and the screen), with nothing else around it.
    pub call_fullscreen: bool,
    /// Whether the window was last told to be full screen, so the command goes out on change only.
    pub window_fullscreen: bool,
}

/// A message being answered.
#[derive(Clone, Debug)]
pub struct Quote {
    pub author: String,
    pub body: String,
}

/// What the right-hand panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Details,
    Thread,
    Search,
    /// The open channel's pinned messages.
    Pins,
    /// The files of the open conversation.
    Files,
}

/// Something a screen asked for.
#[derive(Clone, Debug)]
pub enum Action {
    /// "Check for updates…" in the main menu.
    CheckForUpdates,
    OpenGitHubEvents,
    RefreshGitHubEvents,
    OpenOrganizations,
    /// Open the security dialog (with `Load`) or act inside it.
    Security(crate::security::SecurityAction),
    /// Open the integrations of a channel.
    OpenIntegrations(ChannelId),
    /// Act inside the integrations dialog.
    Integrations(crate::integrations::IntegrationsAction),
    SelectOrganization(OrganizationId),
    CreateOrganization(String),
    CreateOrganizationWorkspace(OrganizationId, String),
    SetOrganizationRole(OrganizationId, UserId, Role),
    OpenOrganizationWorkspace(WorkspaceId),
    SelectWorkspace(WorkspaceId),
    SelectChannel(ChannelId),
    JoinChannel(ChannelId),
    LeaveChannel(ChannelId),
    LoadOlder(ChannelId),
    Send {
        channel: ChannelId,
        thread: Option<MessageId>,
    },
    /// Ask which files to send to a conversation, then send them.
    AttachFiles {
        channel: ChannelId,
        thread: Option<MessageId>,
    },
    /// Send files from this computer, one message each.
    SendFiles {
        channel: ChannelId,
        thread: Option<MessageId>,
        paths: Vec<std::path::PathBuf>,
    },
    /// Send a copy of a conversation's newest messages, for people who joined after them.
    ShareHistory(ChannelId, usize),
    /// Ask where to save a file a message carries, then download and decrypt it there.
    SaveFile(agora_core::content::Attachment),
    /// Fetch an image attachment and draw it in the message.
    LoadPreview(agora_core::content::Attachment),
    Retry(String),
    Discard(String),
    OpenThread(MessageId),
    ClosePanel,
    React(MessageId, String),
    /// Pin a message to its channel, or take its pin off.
    SetPinned(MessageId, bool),
    /// Save a message for later, or take it off the saved list.
    SetSaved(MessageId, bool),
    OpenPins,
    /// Go to one of the rail's sections.
    ShowSection(crate::sections::Section),
    /// Show everything unread.
    ShowInbox,
    /// Narrow the section on screen to one conversation.
    Filter(Option<ChannelId>),
    /// Show one of the preference panes.
    ShowPane(&'static str),
    /// The files of the open conversation, in the details island.
    OpenChannelFiles,
    SaveEdit(MessageId, String),
    Delete(MessageId),
    OpenDirect(UserId),
    Dialog(dialogs::Dialog),
    CloseDialog,
    CreateWorkspace(String),
    JoinWorkspace(String),
    /// Delete a workspace (id, its exact name typed as the confirmation).
    DeleteWorkspace(WorkspaceId, String),
    CreateChannel {
        name: String,
        topic: String,
        private: bool,
    },
    CreateInvite {
        max_uses: u32,
        hours: u32,
    },
    UpdateTopic(ChannelId, String),
    /// Archive a channel (read-only, kept) or bring it back.
    SetArchived(ChannelId, bool),
    RenameWorkspace(WorkspaceId, String),
    SetMemberRole(WorkspaceId, UserId, Role),
    /// Remove a member from a workspace; removing yourself is leaving it.
    RemoveMember(WorkspaceId, UserId),
    /// Someone's profile, in a dialog.
    OpenProfile(UserId),
    /// This person's own, to change.
    EditProfile,
    UpdateProfile(
        agora_protocol::UpdateProfileRequest,
        Option<agora_protocol::UserStatus>,
    ),
    /// Do not disturb, on or off, keeping the rest of the status.
    SetBusy(bool),
    /// Ask for an image file and make it the profile picture or the banner.
    PickPicture(agora_protocol::Picture),
    RemovePicture(agora_protocol::Picture),
    SetNotify(ChannelId, agora_protocol::Notify),
    /// Start a voice message.
    RecordVoice {
        channel: ChannelId,
        thread: Option<MessageId>,
    },
    /// Pause the recording, or go on with it.
    PauseRecording,
    DiscardRecording,
    SendRecording,
    /// Play or pause a voice message; with a place (0 to 1), play from there.
    PlayVoice(agora_core::content::Attachment, Option<f32>),
    /// The next playing speed.
    VoiceSpeed,
    SendPoll {
        channel: ChannelId,
        thread: Option<MessageId>,
        text: String,
    },
    /// Choose an answer of a poll, or take the choice back.
    Vote(MessageId, usize),
    /// Answer a message quoting it: in the conversation, or in the thread that is open.
    Quote {
        message: MessageId,
        thread: Option<MessageId>,
    },
    Unquote {
        channel: ChannelId,
        thread: Option<MessageId>,
    },
    /// Send what a message carries to another conversation.
    Forward {
        body: String,
        author: String,
        to: ChannelId,
    },
    /// Show the call over the whole screen, or go back to the conversation.
    ToggleCallFullscreen,
    Search,
    OpenResult(Message),
    TogglePanel,
    Typing {
        channel: ChannelId,
        thread: Option<MessageId>,
    },
    /// Join the call in a channel, starting it if nobody is in it.
    JoinCall(ChannelId),
    LeaveCall,
    ToggleMute,
    ToggleCamera,
    Logout,
    /// Log out and remove this computer's device: keys, decrypted text and its place in
    /// conversations. For a shared or lost computer.
    LogoutForget,
    SettingsChanged,
    /// Put text on the clipboard and say so.
    Copy(String),
    /// From the global menu, which only Linux has.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    FocusSearch,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Quit,
    // Sign-in screen.
    CheckServer,
    SignIn,
    ResetPassword,
}

/// The interface's fonts: Nodalia Arco (Arco Mono for code), with egui's own behind them for the
/// signs they lack.
pub(crate) fn fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    nodalia_arco::install!(egui, fonts, UI);
    fonts
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> std::io::Result<App> {
        cc.egui_ctx.set_fonts(fonts());
        let dir = settings::dir();
        let settings = Settings::load(dir.as_deref());
        i18n::set(settings.language.unwrap_or_else(i18n::Lang::system));
        crate::formats::set(settings.twelve_hours, settings.date_format);
        let net = Net::new(cc.egui_ctx.clone())?;
        let mut app = App {
            net,
            dir,
            screen: Screen::SignIn(signin::Form::new(&settings)),
            settings,
            toasts: Vec::new(),
            applied: None,
            decorated: None,
            was_focused: true,
            updates: crate::updates::Runtime::default(),
            #[cfg(target_os = "linux")]
            global_menu: None,
        };
        app.updates.start(false);
        #[cfg(target_os = "linux")]
        {
            app.global_menu = crate::linux_menu::install(&cc.egui_ctx, &app.menu_items());
        }
        app.apply_appearance(&cc.egui_ctx);
        cc.egui_ctx.on_end_pass(
            "pressables-show-a-hand",
            std::sync::Arc::new(|ui| pressables_show_a_hand(ui.ctx())),
        );
        if let Some(saved) = settings::load_session(app.dir.as_deref()) {
            app.restore(saved);
        } else {
            app.check_server();
        }
        Ok(app)
    }

    /// The commands of the global menu, in the person's language and enabled where they apply.
    #[cfg(target_os = "linux")]
    pub fn menu_items(&self) -> Vec<crate::linux_menu::Item> {
        let main = match &self.screen {
            Screen::Main(main) => Some(main),
            _ => None,
        };
        let workspace = main.and_then(|m| m.model.current_workspace());
        let channel = main.and_then(|m| m.model.channel);
        let signed_in = main.is_some();
        let free = main.is_some_and(|m| m.dialog.is_none());
        let app = "Ágora".to_string();
        let ws = tr("Workspace").to_string();
        let conversation = tr("Conversation").to_string();
        let view = tr("View").to_string();
        let item =
            |id: &'static str, menu: &String, label: &str, enabled: bool| crate::linux_menu::Item {
                id,
                menu: menu.clone(),
                label: label.to_string(),
                enabled,
            };
        vec![
            item("app.about", &app, tr("About Ágora"), free),
            item(
                "app.preferences",
                &app,
                tr("Preferences"),
                free || !signed_in,
            ),
            item("app.shortcuts", &app, tr("Keyboard shortcuts"), free),
            item("app.updates", &app, tr("Check for updates…"), true),
            item("", &app, "", true),
            item("app.security", &app, tr("Security and devices"), free),
            item("app.logout", &app, tr("Log out"), signed_in),
            item(
                "app.logout_forget",
                &app,
                tr("Log out and forget this computer"),
                signed_in,
            ),
            item("", &app, "", true),
            item("app.quit", &app, tr("Quit"), true),
            item("workspace.create", &ws, tr("Create a workspace"), free),
            item("workspace.join", &ws, tr("Join a workspace"), free),
            item(
                "workspace.invite",
                &ws,
                tr("Invite people"),
                free && workspace.is_some_and(|w| w.role.can_invite()),
            ),
            item(
                "workspace.channel",
                &ws,
                tr("Create a channel"),
                free && workspace.is_some_and(|w| w.role.can_create_channel()),
            ),
            item(
                "workspace.direct",
                &ws,
                tr("New direct message"),
                free && workspace.is_some(),
            ),
            item(
                "conversation.files",
                &conversation,
                tr("Send files"),
                free && channel.is_some(),
            ),
            item(
                "conversation.share",
                &conversation,
                tr("Share earlier messages"),
                free && channel.is_some(),
            ),
            item(
                "conversation.integrations",
                &conversation,
                tr("Integrations"),
                free && channel.is_some(),
            ),
            item("view.search", &view, tr("Search messages"), signed_in),
            item(
                "view.panel",
                &view,
                tr("Show or hide the side panel"),
                signed_in,
            ),
        ]
    }

    /// Keep the global menu in step with the app, and turn what was chosen in it into actions.
    #[cfg(target_os = "linux")]
    fn global_menu_commands(&mut self) -> Vec<Action> {
        let items = self.menu_items();
        let Some(menu) = &self.global_menu else {
            return Vec::new();
        };
        menu.update(&items);
        let chosen = menu.commands();
        chosen
            .into_iter()
            .filter_map(|id| self.menu_action(&id))
            .collect()
    }

    /// What a global menu command does: the same action as its button in the window.
    #[cfg(target_os = "linux")]
    fn menu_action(&self, id: &str) -> Option<Action> {
        let channel = match &self.screen {
            Screen::Main(main) => main.model.channel,
            _ => None,
        };
        Some(match id {
            "app.about" => Action::Dialog(dialogs::Dialog::About),
            "app.preferences" => Action::Dialog(dialogs::Dialog::Preferences),
            "app.shortcuts" => Action::Dialog(dialogs::Dialog::Shortcuts),
            "app.updates" => Action::CheckForUpdates,
            "app.security" => Action::Security(crate::security::SecurityAction::Load),
            "app.logout" => Action::Logout,
            "app.logout_forget" => Action::LogoutForget,
            "app.quit" => Action::Quit,
            "workspace.create" => Action::Dialog(dialogs::Dialog::CreateWorkspace {
                name: String::new(),
            }),
            "workspace.join" => Action::Dialog(dialogs::Dialog::JoinWorkspace {
                code: String::new(),
            }),
            "workspace.invite" => Action::Dialog(dialogs::Dialog::Invite {
                invite: None,
                uses: 5,
                hours: 168,
            }),
            "workspace.channel" => Action::Dialog(dialogs::Dialog::create_channel()),
            "workspace.direct" => Action::Dialog(dialogs::Dialog::NewDirect {
                filter: String::new(),
            }),
            "conversation.files" => Action::AttachFiles {
                channel: channel?,
                thread: None,
            },
            "conversation.share" => Action::Dialog(dialogs::Dialog::ShareHistory {
                channel: channel?,
                count: 50,
            }),
            "conversation.integrations" => Action::OpenIntegrations(channel?),
            "view.search" => Action::FocusSearch,
            "view.panel" => Action::TogglePanel,
            _ => return None,
        })
    }

    pub fn ndl_controls(&self) -> bool {
        chrome::draws_frame(self.settings.window_controls == WindowControls::Nodalia)
    }

    /// The colours to draw with, following the system theme when asked to.
    pub fn look(&self, ctx: &egui::Context) -> (Look, Mode) {
        let mode = mode_for(
            ctx.theme() == egui::Theme::Dark,
            self.settings.high_contrast,
        );
        (Look::new(mode.palette_with(Accent::Agora)), mode)
    }

    fn apply_appearance(&mut self, ctx: &egui::Context) {
        let key = (
            self.settings.theme,
            self.settings.high_contrast,
            self.settings.reduced_motion,
            self.settings.compact,
            self.settings.ui_scale,
        );
        if self.applied == Some(key) {
            return;
        }
        self.applied = Some(key);
        ctx.set_zoom_factor(self.settings.zoom());
        let appearance = |dark: bool| Appearance {
            mode: mode_for(dark, self.settings.high_contrast),
            accent: Accent::Agora,
            reduced_motion: self.settings.reduced_motion,
            density: if self.settings.compact {
                nodalia_theme::Density::COMPACT
            } else {
                nodalia_theme::Density::REGULAR
            },
        };
        match self.settings.theme {
            Theme::System => for_egui::apply_system(ctx, &appearance(false)),
            Theme::Light => for_egui::apply(ctx, &appearance(false)),
            Theme::Dark => for_egui::apply(ctx, &appearance(true)),
        }
        // Interface text is not selectable: over a label inside a button or a row egui shows the
        // text cursor and a drag selects the words instead of pressing. Only the text a person
        // may want to copy (messages, code, details) opts back in with `selectable(true)`.
        ctx.all_styles_mut(|style| {
            style.interaction.selectable_labels = false;
            // Anything that can be pressed shows the pointing hand (text fields keep their own
            // cursor), so a button, a row and a link all answer a hover the same way.
            style.visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        });
    }

    pub fn toast(&mut self, text: impl Into<String>, now: f64) {
        self.toasts.push(Toast {
            text: text.into(),
            until: now + TOAST_SECONDS,
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    fn save_settings(&mut self, now: f64) {
        if let Err(e) = self.settings.save(self.dir.as_deref()) {
            tracing::warn!(error = %e, "could not save the settings");
            self.toast(e.to_string(), now);
        }
    }

    // --- Sign-in -------------------------------------------------------------------------------

    fn restore(&mut self, saved: SavedSession) {
        let client = match agora_client::parse_server_url(&saved.server).and_then(Client::new) {
            Ok(c) => c.with_token(saved.token),
            Err(_) => {
                settings::forget_session(self.dir.as_deref());
                return;
            }
        };
        self.screen = Screen::Restoring;
        let dir = self.dir.clone();
        self.net.run(async move {
            let result = async {
                let user = client.me().await?;
                let path = settings::device_path(dir.as_deref(), client.base().as_str(), user.id);
                let secure = Secure::open(&client, user.id, path).await?;
                Ok((client, user, secure))
            }
            .await;
            Reply::Restored(result)
        });
    }

    fn check_server(&mut self) {
        let Screen::SignIn(form) = &mut self.screen else {
            return;
        };
        let address = form.server.trim().to_string();
        if address.is_empty() || form.info_for == address {
            return;
        }
        form.info_for = address.clone();
        form.info = None;
        let Ok(client) = agora_client::parse_server_url(&address).and_then(Client::new) else {
            return;
        };
        self.net
            .run(async move { Reply::ServerInfo(address, client.server_info().await) });
    }

    fn sign_in(&mut self) {
        let Screen::SignIn(form) = &mut self.screen else {
            return;
        };
        if form.busy {
            return;
        }
        let client = match agora_client::parse_server_url(&form.server).and_then(Client::new) {
            Ok(c) => c,
            Err(e) => {
                form.error = Some(crate::i18n::explain(&e));
                return;
            }
        };
        form.busy = true;
        form.error = None;
        let username = form.username.trim().to_lowercase();
        let password = form.password.clone();
        let code = form.code.trim().to_string();
        let (totp, recovery_code) = match (form.mfa, form.use_recovery) {
            (false, _) => (None, None),
            (true, false) => (Some(code), None),
            (true, true) => (None, Some(code)),
        };
        // The device stays on this computer whether or not the session does: signing in again
        // is then the same device, with what it already read. "Forget this computer" removes it.
        let dir = self.dir.clone();
        let secured = move |client: Client, session: SessionResponse| async move {
            let path =
                settings::device_path(dir.as_deref(), client.base().as_str(), session.user.id);
            let secure = Secure::open(&client, session.user.id, path).await?;
            Ok((client, session, secure))
        };
        if form.register {
            let for_key = password.clone();
            let request = RegisterRequest {
                username,
                display_name: form.display_name.trim().to_string(),
                password,
                invite_code: Some(form.invite.trim().to_string()).filter(|c| !c.is_empty()),
            };
            self.net.run(async move {
                let result = match client.register(&request).await {
                    Ok((client, session)) => {
                        // A new account gets a recovery key to save right away.
                        let key = client.new_recovery_key(&for_key).await.ok();
                        secured(client, session)
                            .await
                            .map(|signed| (signed, key.map(|k| k.recovery_key)))
                    }
                    Err(e) => Err(e),
                };
                match result {
                    Ok(((client, session, secure), key)) => {
                        Reply::SignedIn(Ok((client, session, secure)), key)
                    }
                    Err(e) => Reply::SignedIn(Err(e), None),
                }
            });
        } else {
            self.net.run(async move {
                let request = agora_protocol::LoginRequest {
                    username,
                    password,
                    totp,
                    recovery_code,
                };
                let result = match client.login_with(&request).await {
                    Ok((client, session)) => secured(client, session).await,
                    Err(e) => Err(e),
                };
                Reply::SignedIn(result, None)
            });
        }
    }

    /// Choose a new password with the recovery key (or the administrator's code), and sign in.
    fn reset_password(&mut self) {
        let Screen::SignIn(form) = &mut self.screen else {
            return;
        };
        if form.busy {
            return;
        }
        let client = match agora_client::parse_server_url(&form.server).and_then(Client::new) {
            Ok(c) => c,
            Err(e) => {
                form.error = Some(crate::i18n::explain(&e));
                return;
            }
        };
        form.busy = true;
        form.error = None;
        let code = form.code.trim().to_string();
        let (totp, recovery_code) = match (form.mfa, form.use_recovery) {
            (false, _) => (None, None),
            (true, false) => (Some(code), None),
            (true, true) => (None, Some(code)),
        };
        let request = agora_protocol::ResetPasswordRequest {
            username: form.username.trim().to_lowercase(),
            code: form.reset_code.trim().to_string(),
            new_password: form.password.clone(),
            totp,
            recovery_code,
        };
        let dir = self.dir.clone();
        self.net.run(async move {
            let result = async {
                let (client, session, key) = client.reset_password(&request).await?;
                let path =
                    settings::device_path(dir.as_deref(), client.base().as_str(), session.user.id);
                let secure = Secure::open(&client, session.user.id, path).await?;
                Ok(((client, session, secure), key))
            }
            .await;
            match result {
                Ok((signed, key)) => Reply::SignedIn(Ok(signed), Some(key)),
                Err(e) => Reply::SignedIn(Err(e), None),
            }
        });
    }

    fn enter(
        &mut self,
        client: Client,
        secure: Secure,
        me: agora_protocol::User,
        remember_token: Option<String>,
        now: f64,
    ) {
        if let Some(token) = remember_token {
            let saved = SavedSession {
                server: client.base().to_string(),
                token,
            };
            if self.settings.remember {
                if let Err(e) = settings::save_session(self.dir.as_deref(), &saved) {
                    self.toast(e.to_string(), now);
                }
            } else {
                settings::forget_session(self.dir.as_deref());
            }
        }
        let realtime = self.net.realtime(&client, &secure);
        let fetch = client.clone();
        self.net
            .run(async move { Reply::Workspaces(fetch.workspaces().await) });
        crate::people::forget(self.net.ctx());
        self.screen = Screen::Main(Box::new(Main {
            client,
            secure,
            model: Model::new(me),
            realtime: Some(realtime),
            call: None,
            joining: None,
            last_key_request: f64::MIN,
            drafts: HashMap::new(),
            quotes: HashMap::new(),
            dialog: None,
            organization_generation: 0,
            search: String::new(),
            results: None,
            account_deleted: false,
            recorder: None,
            player: None,
            voice_loading: None,
            voice_speed: 1.0,
            call_fullscreen: false,
            window_fullscreen: false,
            panel: Panel::Details,
            section: crate::sections::Section::Chat,
            inbox: false,
            filter: None,
            pane: "appearance",
            mentions: None,
            files: None,
            hovered: None,
            last_typing: 0.0,
            last_notification: None,
            focus_composer: true,
            behaviour: self.settings.behaviour(),
            scroll: HashMap::new(),
            focus_search: false,
            notices: Vec::new(),
        }));
    }

    /// End the session. The device stays on this computer unless `forget`: signing in again is
    /// then the same device, still in every conversation, with what it already read.
    fn log_out(&mut self, forget: bool) {
        if let Screen::Main(main) = &mut self.screen {
            if let Some(rt) = main.realtime.take() {
                rt.close();
            }
            let client = main.client.clone();
            let key = main.secure.public_key_base64();
            if forget {
                if let Some(path) = settings::device_path(
                    self.dir.as_deref(),
                    client.base().as_str(),
                    main.model.me.id,
                ) {
                    Secure::wipe(&path);
                }
            }
            self.net.run(async move {
                // Removing the device also ends its session.
                if !forget || client.remove_device(&key).await.is_err() {
                    let _ = client.logout().await;
                }
                Reply::LoggedOut
            });
        }
        self.sign_out(None);
    }

    fn sign_out(&mut self, notice: Option<&str>) {
        settings::forget_session(self.dir.as_deref());
        let mut form = signin::Form::new(&self.settings);
        form.notice = notice.map(str::to_string);
        self.screen = Screen::SignIn(form);
        self.check_server();
    }

    // --- Replies -------------------------------------------------------------------------------

    pub fn handle_replies(&mut self, now: f64) {
        for reply in self.net.poll() {
            self.handle(reply, now);
        }
    }

    fn handle(&mut self, reply: Reply, now: f64) {
        match reply {
            Reply::ServerInfo(address, result) => {
                if let Screen::SignIn(form) = &mut self.screen {
                    if form.info_for == address {
                        form.info = Some(result.map_err(|e| crate::i18n::explain(&e)));
                    }
                }
            }
            Reply::SignedIn(result, key) => match result {
                Ok((client, session, secure)) => {
                    if let Screen::SignIn(form) = &self.screen {
                        self.settings.server = form.server.trim().to_string();
                        self.settings.username = session.user.username.clone();
                        self.save_settings(now);
                    }
                    self.enter(client, secure, session.user, Some(session.token), now);
                    if let (Some(key), Screen::Main(main)) = (key, &mut self.screen) {
                        // Shown once, right after the account is made or the password reset.
                        let mut dialog = crate::security::SecurityDialog {
                            stage: crate::security::Stage::Key(key),
                            ..Default::default()
                        };
                        dialog.act(
                            &self.net,
                            &main.client,
                            crate::security::SecurityAction::Load,
                        );
                        main.dialog = Some(dialogs::Dialog::Security(dialog));
                    }
                }
                Err(e) => {
                    if let Screen::SignIn(form) = &mut self.screen {
                        form.busy = false;
                        if e.code() == Some(agora_protocol::ErrorCode::MfaRequired) {
                            // The password was right: keep it and ask for the second factor.
                            form.error = form
                                .mfa
                                .then(|| tr("That code is not valid. Check the time on this computer and try again.").to_string());
                            form.mfa = true;
                            form.code.clear();
                        } else {
                            form.error = Some(crate::i18n::explain(&e));
                            if !form.recover {
                                form.password.clear();
                            }
                        }
                    }
                }
            },
            Reply::Restored(result) => match result {
                Ok((client, user, secure)) => self.enter(client, secure, user, None, now),
                Err(e) if e.is_unauthenticated() => {
                    self.sign_out(Some(tr("Signed out. Sign in again.")))
                }
                Err(e) => {
                    let mut form = signin::Form::new(&self.settings);
                    form.error = Some(crate::i18n::explain(&e));
                    self.screen = Screen::SignIn(form);
                }
            },
            Reply::LoggedOut => {}
            other => {
                let Screen::Main(main) = &mut self.screen else {
                    return;
                };
                let result = main.handle(&self.net, other, now, self.settings.notifications);
                let notices = std::mem::take(&mut main.notices);
                let deleted = std::mem::take(&mut main.account_deleted);
                for text in notices {
                    self.toast(text, now);
                }
                if deleted {
                    self.log_out(true);
                    self.toast(tr("Your account was deleted."), now);
                    return;
                }
                if let Err(e) = result {
                    if e.is_unauthenticated() {
                        self.sign_out(Some(tr("Signed out. Sign in again.")));
                    } else {
                        self.toast(crate::i18n::explain(&e), now);
                    }
                }
            }
        }
    }

    // --- Actions -------------------------------------------------------------------------------

    pub fn act(&mut self, ctx: &egui::Context, actions: Vec<Action>, now: f64) {
        for action in actions {
            match action {
                Action::CheckServer => self.check_server(),
                Action::SignIn => self.sign_in(),
                Action::ResetPassword => self.reset_password(),
                Action::Copy(text) => {
                    ctx.copy_text(text);
                    self.toast(tr("Copied."), now);
                }
                Action::SettingsChanged => {
                    i18n::set(self.settings.language.unwrap_or_else(i18n::Lang::system));
                    crate::formats::set(self.settings.twelve_hours, self.settings.date_format);
                    if let Screen::Main(main) = &mut self.screen {
                        main.behaviour = self.settings.behaviour();
                    }
                    self.apply_appearance(ctx);
                    if !self.settings.remember {
                        settings::forget_session(self.dir.as_deref());
                    } else if let Screen::Main(main) = &self.screen {
                        if let Some(token) = main.client.token() {
                            let saved = SavedSession {
                                server: main.client.base().to_string(),
                                token: token.to_string(),
                            };
                            let _ = settings::save_session(self.dir.as_deref(), &saved);
                        }
                    }
                    self.save_settings(now);
                }
                Action::CheckForUpdates => self.updates.start(true),
                Action::Logout => self.log_out(false),
                Action::LogoutForget => self.log_out(true),
                Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Action::FocusSearch => {
                    if let Screen::Main(main) = &mut self.screen {
                        main.focus_search = true;
                    }
                }
                Action::TogglePanel => {
                    self.settings.context_panel = !self.settings.context_panel;
                    self.save_settings(now);
                }
                other => {
                    if let Screen::Main(main) = &mut self.screen {
                        main.act(&self.net, other, now);
                    }
                }
            }
        }
    }
}

fn mode_for(dark: bool, high_contrast: bool) -> Mode {
    match (dark, high_contrast) {
        (false, false) => Mode::Light,
        (true, false) => Mode::Dark,
        (false, true) => Mode::LightHc,
        (true, true) => Mode::DarkHc,
    }
}

impl Main {
    fn handle(
        &mut self,
        net: &Net,
        reply: Reply,
        now: f64,
        notifications: bool,
    ) -> Result<(), ClientError> {
        match reply {
            Reply::GitHubEvents(generation, workspace, result) => {
                if let Some(dialogs::Dialog::GitHubEvents {
                    generation: active,
                    workspace: selected,
                    events,
                    pending,
                    failed,
                }) = &mut self.dialog
                {
                    if *active == generation && *selected == workspace {
                        *pending = false;
                        match result {
                            Ok(received) => {
                                *events = received;
                                *failed = false;
                            }
                            Err(_) => {
                                *failed = true;
                            }
                        }
                    }
                }
            }
            Reply::Workspaces(result) => {
                self.model.set_workspaces(result?);
                for ws in self
                    .model
                    .workspaces
                    .iter()
                    .map(|w| w.id)
                    .collect::<Vec<_>>()
                {
                    self.load_channels(net, ws);
                }
                if let Some(ws) = self.model.workspace {
                    self.load_members(net, ws);
                }
            }
            Reply::WorkspaceOpened(result) => {
                let ws = result?;
                let id = ws.id;
                self.dialog = None;
                if !self.model.workspaces.iter().any(|w| w.id == id) {
                    self.model.workspaces.push(ws);
                }
                self.select_workspace(net, id);
            }
            Reply::Administered(workspace, left, result) => {
                self.workspace_pending(false);
                result?;
                let Some(id) = workspace else {
                    // A channel was archived or brought back: the server tells everyone, and
                    // this refetch makes it show here too.
                    if let Some(ws) = self.model.workspace {
                        self.load_channels(net, ws);
                    }
                    return Ok(());
                };
                if left {
                    self.dialog = None;
                    self.model.remove_workspace(id);
                }
                let client = self.client.clone();
                net.run(async move { Reply::Workspaces(client.workspaces().await) });
                if !left {
                    self.load_members(net, id);
                }
            }
            Reply::ProfileUpdated(result) => {
                if let Some(dialogs::Dialog::Profile(editor)) = &mut self.dialog {
                    editor.pending = false;
                }
                let me = result?;
                if matches!(self.dialog, Some(dialogs::Dialog::Profile(_))) {
                    self.dialog = None;
                }
                self.model.refresh_person(&me);
                self.load_profile(net, me.id);
            }
            Reply::MeChanged(result) => {
                if let Some(me) = result? {
                    self.model.refresh_person(&me);
                }
            }
            Reply::Profile(result) => {
                let profile = result?;
                self.model.refresh_person(&profile.user);
                if profile.user.id == self.model.me.id {
                    if let Some(dialogs::Dialog::Profile(editor)) = &mut self.dialog {
                        editor.fill(&profile);
                    }
                }
                self.model.profiles.insert(profile.user.id, profile);
            }
            Reply::PictureReady(user, which, version, result) => {
                crate::people::arrived(net.ctx(), user, which, version, result);
            }
            Reply::NotifySet(result) => {
                let channel = result?;
                if let Some(c) = self.model.channel_info_mut(channel.id) {
                    c.notify = channel.notify;
                }
            }
            Reply::VoiceReady(file, result) => {
                // Another one was asked for meanwhile, or this one no longer is.
                let Some((_, from)) = self.voice_loading.filter(|(f, _)| *f == file) else {
                    return Ok(());
                };
                self.voice_loading = None;
                match result {
                    Ok(samples) => {
                        self.player = Some(crate::voice::Player::start(
                            file,
                            samples,
                            self.voice_speed,
                            from,
                            net.ctx(),
                        ));
                    }
                    Err(e) => {
                        tracing::debug!("voice message {file}: {e}");
                        self.notices
                            .push(tr("This voice message cannot be played.").to_string());
                    }
                }
            }
            Reply::WorkspaceDeleted(id, result) => {
                if let Err(e) = result {
                    if let Some(dialogs::Dialog::DeleteWorkspace { pending, .. }) = &mut self.dialog
                    {
                        *pending = false;
                    }
                    return Err(e);
                }
                if matches!(&self.dialog, Some(dialogs::Dialog::DeleteWorkspace { id: open, .. }) if *open == id)
                {
                    self.dialog = None;
                }
                self.model.remove_workspace(id);
                let client = self.client.clone();
                net.run(async move { Reply::Workspaces(client.workspaces().await) });
            }
            Reply::Channels(ws, result) => {
                self.model.set_channels(ws, result?);
                if self.model.workspace == Some(ws) && self.model.channel.is_none() {
                    let (rooms, _) = self.model.sidebar();
                    let first = rooms
                        .iter()
                        .find(|c| c.name == "general")
                        .or(rooms.first())
                        .map(|c| c.id);
                    if let Some(id) = first {
                        self.select_channel(net, id);
                    }
                }
            }
            Reply::ChannelOpened(result) => {
                let channel = result?;
                let id = channel.id;
                self.dialog = None;
                self.model.put_channel(channel);
                self.select_channel(net, id);
            }
            Reply::ChannelLeft(id, result) => {
                result?;
                if self.model.channel == Some(id) {
                    self.model.channel = None;
                    self.model.thread = None;
                }
                if let Some(ws) = self.model.workspace {
                    self.load_channels(net, ws);
                }
            }
            Reply::Members(ws, result) => self.model.set_members(ws, result?),
            Reply::Receipts(channel, result) => self.model.set_receipts(channel, result?),
            Reply::Notices(channel, result) => self.model.set_notices(channel, result?),
            Reply::CallKey(channel, joining, result) => self.call_key(channel, joining, result),
            Reply::Integrations(reply) => {
                if let Some(dialogs::Dialog::Integrations(d)) = &mut self.dialog {
                    if d.answer(reply) {
                        d.act(
                            net,
                            &self.client,
                            crate::integrations::IntegrationsAction::Load,
                        );
                    }
                }
            }
            Reply::Security(reply) => {
                if let Some(dialogs::Dialog::Security(d)) = &mut self.dialog {
                    if d.answer(reply) {
                        d.act(net, &self.client, crate::security::SecurityAction::Load);
                    }
                    self.account_deleted |= d.deleted;
                }
            }
            Reply::Organizations(generation, result) => {
                if let Some(dialogs::Dialog::Organizations(d)) = &mut self.dialog {
                    if d.generation == generation {
                        d.pending = false;
                        d.organizations = result?;
                        d.loaded = true;
                    }
                }
            }
            Reply::OrganizationDetails(generation, org, result) => {
                if let Some(dialogs::Dialog::Organizations(d)) = &mut self.dialog {
                    if d.generation == generation && d.selected == Some(org) {
                        d.pending = false;
                        let (workspaces, members) = result?;
                        d.workspaces = workspaces;
                        d.members = members;
                        d.details_loaded = true;
                    }
                }
            }
            Reply::OrganizationCreated(generation, result) => {
                if let Some(dialogs::Dialog::Organizations(d)) = &mut self.dialog {
                    if d.generation == generation {
                        d.pending = false;
                        let org = result?;
                        let id = org.id;
                        d.name.clear();
                        d.organizations.push(org);
                        self.act(net, Action::SelectOrganization(id), now);
                    }
                }
            }
            Reply::OrganizationWorkspaceCreated(generation, org, result) => {
                let active = matches!(&self.dialog, Some(dialogs::Dialog::Organizations(d)) if d.generation == generation && d.selected == Some(org));
                if active {
                    if let Some(dialogs::Dialog::Organizations(d)) = &mut self.dialog {
                        d.pending = false;
                    }
                }
                let ws = result?;
                if active {
                    let id = ws.id;
                    if !self.model.workspaces.iter().any(|w| w.id == id) {
                        self.model.workspaces.push(ws);
                    }
                    self.dialog = None;
                    self.select_workspace(net, id);
                } else {
                    let client = self.client.clone();
                    net.run(async move { Reply::Workspaces(client.workspaces().await) });
                }
            }
            Reply::OrganizationMemberChanged(generation, org, result) => {
                if let Some(dialogs::Dialog::Organizations(d)) = &mut self.dialog {
                    if d.generation == generation && d.selected == Some(org) {
                        d.pending = false;
                        result?;
                        self.act(net, Action::SelectOrganization(org), now);
                    }
                }
            }

            Reply::History {
                channel,
                before,
                after,
                result,
            } => {
                if let Some(conv) = self.model.conversations.get_mut(&channel) {
                    conv.loading = false;
                }
                self.model.apply_history(channel, before, after, result?);
                let newest = self
                    .model
                    .conversations
                    .get(&channel)
                    .and_then(|c| c.messages.iter().map(|m| m.id).max());
                if let Some(effect) = newest.and_then(|id| self.model.deliver(channel, id)) {
                    self.run_effects(net, vec![effect]);
                }
                if self
                    .model
                    .conversations
                    .get(&channel)
                    .is_some_and(|c| !c.loaded)
                {
                    self.load_history(net, channel, None);
                }
            }
            Reply::Posted {
                channel,
                nonce,
                result,
            } => match result {
                Ok(message) => {
                    // The message may be taller than the line that stood for it: a poll, a voice.
                    self.follow(channel, message.thread_root_id);
                    let effects = self
                        .model
                        .apply(ServerEvent::MessageCreated { message }, now);
                    self.run_effects(net, effects);
                }
                Err(e) => {
                    if let Some(p) = self
                        .model
                        .pending
                        .iter_mut()
                        .find(|p| p.nonce == nonce && p.channel == channel)
                    {
                        p.failed = true;
                    }
                    return Err(e);
                }
            },
            Reply::FilesPicked {
                channel,
                thread,
                paths,
            } => self.send_files(net, channel, thread, paths),
            Reply::FileSaved(name, result) => {
                if result? {
                    self.notices.push(trf("Saved {}.", &[&name]));
                }
            }
            Reply::PreviewReady(file, result) => {
                let state = match result {
                    Ok(thumbnail) => {
                        let texture = net.ctx().load_texture(
                            format!("agora-preview-{file}"),
                            thumbnail.color_image(),
                            egui::TextureOptions::LINEAR,
                        );
                        crate::preview::Preview::Ready(texture, [thumbnail.width, thumbnail.height])
                    }
                    Err(e) => {
                        tracing::debug!("no preview for file {file}: {e}");
                        crate::preview::Preview::Failed
                    }
                };
                net.ctx()
                    .data_mut(|d| d.insert_temp(crate::preview::id(file), state));
            }
            Reply::Thread(result) => self.model.set_thread(result?),
            Reply::Reacted(id, result) => self.model.set_reactions(id, result?),
            Reply::Pins(channel, result) => {
                self.model.pins.insert(channel, result?);
            }
            Reply::Mentions(ws, result) => {
                if self.model.workspace == Some(ws) {
                    // A failed search shows as an empty list, with the error beside it.
                    self.mentions = Some(Vec::new());
                    self.mentions = Some(result?);
                }
            }
            Reply::Files(ws, result) => {
                if self.model.workspace == Some(ws) {
                    self.files = Some(Vec::new());
                    self.files = Some(result?);
                }
            }
            Reply::Saved(ws, result) => {
                if self.model.workspace == Some(ws) {
                    self.model.saved = result?;
                }
            }
            Reply::Edited(result) => self.model.replace_message(result?),
            Reply::Invite(result) => {
                let invite = result?;
                if let Some(dialogs::Dialog::Invite { invite: slot, .. }) = &mut self.dialog {
                    *slot = Some(invite);
                }
            }
            Reply::Search(query, result) => {
                let found = result?;
                if self.search.trim() == query {
                    self.results = Some((query, found.messages));
                    self.panel = Panel::Search;
                }
            }
            Reply::Done(result) => result?,
            Reply::Devices {
                channel,
                members,
                joined,
                security,
            } => {
                self.note_downgrade(security.downgraded);
                self.model.security.insert(channel, security);
                self.devices_changed(channel, members, joined);
            }
            Reply::Realtime(event) => self.realtime(net, event, now, notifications),
            Reply::NotificationUnavailable => self
                .notices
                .push(tr("The system notification service is unavailable.").to_owned()),
            Reply::ServerInfo(..) | Reply::SignedIn(..) | Reply::Restored(_) | Reply::LoggedOut => {
            }
        }
        Ok(())
    }

    fn realtime(&mut self, net: &Net, event: RealtimeEvent, now: f64, notifications: bool) {
        match event {
            RealtimeEvent::Connecting { .. } => {
                if self.model.connection != Connection::Connected {
                    self.model.connection = Connection::Connecting;
                }
            }
            RealtimeEvent::Connected { reconnected, .. } => {
                self.model.connection = Connection::Connected;
                if reconnected {
                    self.catch_up(net);
                    // The server forgot our seat with the old connection.
                    if let (Some(call), Some(rt)) = (&self.call, &self.realtime) {
                        rt.send(ClientFrame::CallJoin {
                            channel_id: call.channel,
                            audio: !call.muted(),
                            video: call.camera_on,
                        });
                    }
                }
            }
            RealtimeEvent::Event(event) => {
                self.call_event(net, &event, now);
                if let ServerEvent::PinsChanged { channel_id } = &event {
                    if self.model.channel == Some(*channel_id) {
                        self.load_pins(net, *channel_id);
                    } else {
                        self.model.pins.remove(channel_id);
                    }
                }
                if notifications
                    && matches!(&event, ServerEvent::MessageCreated { message } if self.model.should_notify(message, self.behaviour.notify_about))
                    && self.last_notification.is_none_or(|last| now - last >= 10.0)
                {
                    self.last_notification = Some(now);
                    net.notify(tr("You have a new message."));
                }
                let effects = self.model.apply(event, now);
                self.run_effects(net, effects);
            }
            RealtimeEvent::Media(bytes) => {
                let need_key = self
                    .call
                    .as_mut()
                    .is_some_and(|c| c.arrived(&bytes) == crate::call::Arrived::NeedKey);
                if need_key {
                    self.refresh_call_key(net, now);
                }
            }
            RealtimeEvent::Disconnected { retry_in, .. } => {
                self.model.connection = Connection::Retrying(retry_in.as_secs().max(1));
            }
            RealtimeEvent::AuthRejected => {
                // The session is gone; the next request reports it and returns to sign-in.
                let client = self.client.clone();
                net.run(async move { Reply::Done(client.me().await.map(|_| ())) });
            }
        }
    }

    /// Tell the server and the others whether the microphone and camera are on.
    fn announce_call_state(&self) {
        if let (Some(call), Some(rt)) = (&self.call, &self.realtime) {
            rt.send(ClientFrame::CallUpdate {
                channel_id: call.channel,
                audio: !call.muted(),
                video: call.camera_on,
            });
        }
    }

    /// Fetch the call's current key, at most every two seconds.
    fn refresh_call_key(&mut self, net: &Net, now: f64) {
        let Some(channel) = self.call.as_ref().map(|c| c.channel) else {
            return;
        };
        if now - self.last_key_request < 2.0 {
            return;
        }
        self.last_key_request = now;
        let secure = self.secure.clone();
        net.run(async move { Reply::CallKey(channel, false, secure.call_key(channel).await) });
    }

    /// What a server event means for the call this device is in.
    fn call_event(&mut self, net: &Net, event: &ServerEvent, now: f64) {
        match event {
            ServerEvent::CallChanged {
                channel_id,
                participants,
            } => {
                if let Some(call) = self.call.as_mut().filter(|c| c.channel == *channel_id) {
                    for gone in self.model.calls.get(channel_id).into_iter().flatten() {
                        if !participants.iter().any(|p| p.user_id == gone.user_id) {
                            call.forget(gone.user_id);
                        }
                    }
                }
            }
            ServerEvent::CallLeft { channel_id, reason } => {
                if self.joining == Some(*channel_id) {
                    self.joining = None;
                }
                if self.call.as_ref().is_some_and(|c| c.channel == *channel_id) {
                    self.call = None;
                }
                self.notices.push(
                    match reason {
                        CallLeftReason::OtherDevice => {
                            tr("You joined this call from another device.")
                        }
                        CallLeftReason::Full => tr("This call is full."),
                        CallLeftReason::NoAccess => tr("You can't join this call."),
                    }
                    .to_owned(),
                );
            }
            // The conversation's devices changed: so did its keys.
            ServerEvent::MlsChanged { channel_id }
                if self.call.as_ref().is_some_and(|c| c.channel == *channel_id) =>
            {
                self.refresh_call_key(net, now);
            }
            _ => {}
        }
    }

    /// The key for a call arrived: start the call, or use it in the one going on.
    fn call_key(
        &mut self,
        channel: ChannelId,
        joining: bool,
        key: Result<agora_e2e::call::CallKey, ClientError>,
    ) {
        let key = match key {
            Ok(key) => key,
            Err(e) => {
                if joining && self.joining == Some(channel) {
                    self.joining = None;
                    self.notices.push(crate::i18n::explain(&e));
                }
                return;
            }
        };
        if let Some(call) = self.call.as_mut().filter(|c| c.channel == channel) {
            call.add_key(key);
            return;
        }
        if !joining || self.joining != Some(channel) {
            return;
        }
        self.joining = None;
        let Some(rt) = &self.realtime else {
            return;
        };
        self.call = Some(crate::call::Call::start(
            channel,
            self.model.me.id,
            key,
            rt.media_sender(),
        ));
        rt.send(ClientFrame::CallJoin {
            channel_id: channel,
            audio: true,
            video: false,
        });
    }

    /// After a reconnection: refetch lists and whatever arrived while the socket was down.
    fn catch_up(&mut self, net: &Net) {
        let client = self.client.clone();
        net.run(async move { Reply::Workspaces(client.workspaces().await) });
        let loaded: Vec<(ChannelId, Option<MessageId>)> = self
            .model
            .conversations
            .iter()
            .filter(|(_, c)| c.loaded)
            .map(|(id, c)| (*id, c.last_id()))
            .collect();
        for (channel, last) in loaded {
            match last {
                Some(after) => {
                    let secure = self.secure.clone();
                    net.run(async move {
                        let result = net::history(&secure, channel, None, Some(after), 200).await;
                        Reply::History {
                            channel,
                            before: None,
                            after: Some(after),
                            result,
                        }
                    });
                }
                None => self.load_history(net, channel, None),
            }
        }
        if let Some(thread) = &self.model.thread {
            self.load_thread(net, thread.root.id);
        }
    }

    fn run_effects(&mut self, net: &Net, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::RefreshWorkspaces => {
                    let client = self.client.clone();
                    net.run(async move { Reply::Workspaces(client.workspaces().await) });
                }
                Effect::RefreshChannels(ws) => self.load_channels(net, ws),
                Effect::RefreshMembers(ws) => self.load_members(net, ws),
                Effect::LoadProfile(user) => self.load_profile(net, user),
                Effect::MarkRead(channel, message) => {
                    let client = self.client.clone();
                    net.run(async move { Reply::Done(client.mark_read(channel, message).await) });
                }
                Effect::MarkDelivered(channel, message) => {
                    let client = self.client.clone();
                    net.run(
                        async move { Reply::Done(client.mark_delivered(channel, message).await) },
                    );
                }
            }
        }
    }

    fn load_channels(&self, net: &Net, ws: WorkspaceId) {
        let client = self.client.clone();
        net.run(async move { Reply::Channels(ws, client.channels(ws).await) });
    }

    /// Grey out the workspace dialog while a change is on its way.
    fn workspace_pending(&mut self, on: bool) {
        match &mut self.dialog {
            Some(dialogs::Dialog::Workspace {
                pending, remove, ..
            }) => {
                *pending = on;
                *remove = None;
            }
            Some(dialogs::Dialog::LeaveWorkspace { pending, .. }) => *pending = on,
            _ => {}
        }
    }

    fn load_profile(&self, net: &Net, user: UserId) {
        let client = self.client.clone();
        net.run(async move { Reply::Profile(client.profile(user).await) });
    }

    /// Fetch the pictures the last frame drew and does not have.
    fn load_pictures(&self, net: &Net) {
        use agora_protocol::Picture;
        for (user, which, version) in crate::people::take_wanted(net.ctx()) {
            let client = self.client.clone();
            net.run(async move {
                let side = match which {
                    Picture::Avatar => crate::people::AVATAR_SIDE,
                    Picture::Banner => crate::people::BANNER_SIDE,
                };
                let result = match client.picture(user, which).await {
                    Ok(bytes) => {
                        tokio::task::spawn_blocking(move || crate::preview::thumbnail(&bytes, side))
                            .await
                            .map_err(|e| e.to_string())
                            .and_then(|r| r)
                    }
                    Err(e) => Err(e.to_string()),
                };
                Reply::PictureReady(user, which, version, result)
            });
        }
    }

    /// Keep the recorder and the player going between frames.
    fn tend_voice(&mut self, ctx: &egui::Context) {
        if let Some(recorder) = &self.recorder {
            if let Some(problem) = recorder.take_problem() {
                self.notices.push(crate::view::device_problem(&problem));
                self.recorder = None;
            } else if !recorder.paused() {
                // Nobody is recorded for a conversation they have left.
                let away = self.model.channel != Some(recorder.channel);
                if recorder.full() {
                    self.notices
                        .push(tr("A voice message lasts ten minutes at most.").to_string());
                }
                if away || recorder.full() {
                    recorder.set_paused(true);
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
        if let Some(player) = &mut self.player {
            if let Some(problem) = player.take_problem() {
                self.notices.push(crate::view::device_problem(&problem));
                self.player = None;
            } else if player.playing() {
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
            } else {
                player.rest();
            }
        }
    }

    /// Send something that is not typed text and has no file: a poll, or a forwarded message.
    fn post_body(
        &mut self,
        net: &Net,
        channel: ChannelId,
        thread: Option<MessageId>,
        body: String,
        file: Option<Outgoing>,
    ) {
        let pending = Pending {
            channel,
            thread_root: thread,
            nonce: agora_client::new_nonce(),
            body,
            failed: false,
            file,
        };
        self.post(net, pending);
    }

    fn load_members(&self, net: &Net, ws: WorkspaceId) {
        let client = self.client.clone();
        net.run(async move { Reply::Members(ws, client.members(ws).await) });
    }

    fn load_history(&mut self, net: &Net, channel: ChannelId, before: Option<MessageId>) {
        let conv = self.model.conversations.entry(channel).or_default();
        if conv.loading {
            return;
        }
        conv.loading = true;
        let secure = self.secure.clone();
        net.run(async move {
            let result = net::history(&secure, channel, before, None, 50).await;
            Reply::History {
                channel,
                before,
                after: None,
                result,
            }
        });
    }

    fn load_pins(&self, net: &Net, channel: ChannelId) {
        let secure = self.secure.clone();
        net.run(async move { net::pins(&secure, channel).await });
    }

    fn load_saved(&self, net: &Net, ws: WorkspaceId) {
        let secure = self.secure.clone();
        net.run(async move { net::saved(&secure, ws).await });
    }

    fn load_thread(&self, net: &Net, root: MessageId) {
        let secure = self.secure.clone();
        net.run(async move { Reply::Thread(net::thread(&secure, root).await) });
    }

    pub fn select_workspace(&mut self, net: &Net, ws: WorkspaceId) {
        if self.model.workspace == Some(ws) {
            return;
        }
        self.model.workspace = Some(ws);
        self.model.channel = None;
        self.model.thread = None;
        self.model.saved.clear();
        self.results = None;
        self.filter = None;
        self.mentions = None;
        self.files = None;
        if self.panel != Panel::Details {
            self.panel = Panel::Details;
        }
        self.load_channels(net, ws);
        self.load_members(net, ws);
        self.load_saved(net, ws);
        if self.section != crate::sections::Section::Chat {
            self.show_section(net, self.section);
        }
    }

    /// Show one of the rail's sections, loading what it lists.
    pub fn show_section(&mut self, net: &Net, section: crate::sections::Section) {
        use crate::sections::Section;
        if self.section != section {
            self.filter = None;
        }
        self.section = section;
        self.inbox = false;
        self.dialog = None;
        let Some(ws) = self.model.workspace else {
            return;
        };
        match section {
            Section::Mentions => {
                self.mentions = None;
                let secure = self.secure.clone();
                let me = self.model.me.clone();
                net.run(async move {
                    let result = secure
                        .search(ws, &format!("@{}", me.username))
                        .await
                        .map(|r| {
                            r.messages
                                .into_iter()
                                .filter(|m| {
                                    m.author.id != me.id
                                        && !m.deleted
                                        && crate::mention::names(&m.body, &me.username)
                                })
                                .collect()
                        });
                    Reply::Mentions(ws, result)
                });
            }
            Section::Saved => self.load_saved(net, ws),
            Section::Files => self.load_files(net),
            Section::Chat | Section::Calls => {}
        }
    }

    fn load_files(&mut self, net: &Net) {
        let Some(ws) = self.model.workspace else {
            return;
        };
        self.files = None;
        let secure = self.secure.clone();
        net.run(async move {
            let result = secure
                .search(ws, agora_core::content::FILE_PREFIX)
                .await
                .map(|r| r.messages);
            Reply::Files(ws, result)
        });
    }

    pub fn select_channel(&mut self, net: &Net, id: ChannelId) {
        let changed = self.model.channel != Some(id);
        if let Some(effect) = self.model.open_channel(id) {
            self.run_effects(net, vec![effect]);
        }
        if changed && self.panel == Panel::Thread {
            self.panel = Panel::Details;
        }
        let needs = self
            .model
            .conversations
            .get(&id)
            .is_none_or(|c| !c.loaded && !c.loading);
        if needs {
            self.load_history(net, id, None);
        }
        if changed {
            let secure = self.secure.clone();
            net.run(async move { net::devices(&secure, id).await });
            let client = self.client.clone();
            net.run(async move { Reply::Receipts(id, client.receipts(id).await) });
            let client = self.client.clone();
            net.run(async move { Reply::Notices(id, client.notices(id).await) });
            self.load_pins(net, id);
            let peer = self
                .model
                .channel_info(id)
                .and_then(|c| c.peer.as_ref())
                .map(|u| u.id);
            if let Some(peer) = peer {
                self.load_profile(net, peer);
            }
        }
        if let Some(ws) = self.model.workspace {
            if !self.model.members.contains_key(&ws) {
                self.load_members(net, ws);
            }
        }
        self.focus_composer = true;
    }

    /// Called when the window gains focus: what arrived meanwhile in the open channel is read.
    pub fn refocused(&mut self, net: &Net) {
        if let Some(id) = self.model.channel {
            if self.model.channel_info(id).is_some_and(|c| c.unread > 0) {
                if let Some(effect) = self.model.open_channel(id) {
                    self.run_effects(net, vec![effect]);
                }
            }
        }
    }

    /// Send each file as its own message, shown as pending until the server has it.
    fn send_files(
        &mut self,
        net: &Net,
        channel: ChannelId,
        thread: Option<MessageId>,
        paths: Vec<std::path::PathBuf>,
    ) {
        for path in paths
            .into_iter()
            .filter(|p| p.is_file())
            .take(FILES_AT_ONCE)
        {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let pending = Pending {
                channel,
                thread_root: thread,
                nonce: agora_client::new_nonce(),
                body: format!("📎 {}", agora_core::content::safe_file_name(&name)),
                failed: false,
                file: Some(Outgoing::Path(path)),
            };
            self.post(net, pending);
        }
    }

    /// Post the newest readable messages of a conversation again as one encrypted message, so
    /// everyone in it now can read them. Earlier shares are not shared again.
    fn share_history(&mut self, net: &Net, channel: ChannelId, count: usize) {
        use agora_core::content::{history_message, parse, Content, SharedMessage};
        let Some(conversation) = self.model.conversations.get(&channel) else {
            return;
        };
        let readable: Vec<SharedMessage> = conversation
            .messages
            .iter()
            .filter(|m| !m.deleted && !m.body.is_empty())
            .filter(|m| !matches!(parse(&m.body), Content::History(_)))
            .map(|m| SharedMessage {
                author: m.author.display_name.clone(),
                at: m.created_at,
                body: m.body.clone(),
            })
            .collect();
        let newest = readable
            .get(readable.len().saturating_sub(count)..)
            .unwrap_or_default();
        if newest.is_empty() {
            self.notices
                .push(tr("There are no messages to share yet.").to_string());
            return;
        }
        let pending = Pending {
            channel,
            thread_root: None,
            nonce: agora_client::new_nonce(),
            body: history_message(newest),
            failed: false,
            file: None,
        };
        self.post(net, pending);
    }

    /// Keep the view of a conversation on its newest message from the next frame: what this
    /// person sends is what they want to see.
    fn follow(&mut self, channel: ChannelId, thread: Option<MessageId>) {
        self.scroll.entry((channel, thread)).or_default().to_latest = true;
    }

    fn post(&mut self, net: &Net, pending: Pending) {
        let channel = pending.channel;
        let nonce = pending.nonce.clone();
        let body = pending.body.clone();
        let thread = pending.thread_root;
        self.follow(channel, thread);
        let file = pending.file.clone();
        // Only typed text mentions anyone: a shared history quotes old mentions.
        let typed = matches!(
            agora_core::content::parse(&body),
            agora_core::content::Content::Text(_)
        );
        let mentions = if file.is_some() || !typed {
            Vec::new()
        } else {
            self.mentioned(&body)
        };
        if let Some(p) = self.model.pending.iter_mut().find(|p| p.nonce == nonce) {
            p.failed = false;
        } else {
            self.model.pending.push(pending);
        }
        let secure = self.secure.clone();
        net.run(async move {
            let result = match file {
                Some(file) => send_file(&secure, channel, file, &nonce, thread).await,
                None => secure.post(channel, &body, &nonce, thread, mentions).await,
            };
            Reply::Posted {
                channel,
                nonce,
                result,
            }
        });
    }

    /// The people a message mentions, by id: the server only keeps those who can read it, and
    /// cannot find them itself because it never sees the text.
    fn mentioned(&self, body: &str) -> Vec<UserId> {
        let Some(members) = self
            .model
            .workspace
            .and_then(|ws| self.model.members.get(&ws))
        else {
            return Vec::new();
        };
        let mut ids: Vec<UserId> = agora_core::format::mentions(body)
            .iter()
            .filter_map(|name| {
                members
                    .iter()
                    .find(|m| m.user.username.eq_ignore_ascii_case(name))
                    .map(|m| m.user.id)
            })
            .collect();
        ids.sort_by_key(|id| id.0);
        ids.dedup();
        ids
    }

    /// Tell the person once per session that the server stopped accepting post-quantum keys it
    /// used to accept: new conversations would silently be classical otherwise.
    fn note_downgrade(&mut self, downgraded: bool) {
        if downgraded && !self.model.downgrade_noted {
            self.model.downgrade_noted = true;
            self.notices.push(
                tr("This server stopped accepting post-quantum keys it accepted before. New conversations will not be protected until it is fixed.")
                    .to_owned(),
            );
        }
    }

    /// A conversation's devices changed. A device of someone else's that joins the conversation
    /// open on screen is announced: a device nobody expected is how a server would listen in.
    fn devices_changed(
        &mut self,
        channel: ChannelId,
        members: Vec<agora_e2e::Leaf>,
        joined: Vec<agora_e2e::Leaf>,
    ) {
        let known = self.model.devices.insert(channel, members).is_some();
        if !known || self.model.channel != Some(channel) {
            return;
        }
        let me = self.model.me.id;
        let names: Vec<String> = joined
            .iter()
            .filter(|leaf| leaf.user != me)
            .map(|leaf| {
                let name = self
                    .model
                    .workspace
                    .and_then(|ws| self.model.members.get(&ws))
                    .and_then(|list| list.iter().find(|m| m.user.id == leaf.user))
                    .map_or_else(
                        || tr("Someone").to_string(),
                        |m| m.user.display_name.clone(),
                    );
                format!("{name} ({})", agora_e2e::fingerprint(&leaf.public_key))
            })
            .collect();
        if !names.is_empty() {
            self.notices.push(i18n::trf(
                "New device in this conversation: {}",
                &[&names.join(", ")],
            ));
        }
    }

    fn act(&mut self, net: &Net, action: Action, now: f64) {
        match action {
            Action::OpenGitHubEvents => {
                let Some(workspace) = self.model.workspace else {
                    return;
                };
                self.organization_generation = self.organization_generation.wrapping_add(1);
                self.dialog = Some(dialogs::Dialog::GitHubEvents {
                    generation: self.organization_generation,
                    workspace,
                    events: Vec::new(),
                    pending: false,
                    failed: false,
                });
                self.act(net, Action::RefreshGitHubEvents, now);
            }
            Action::RefreshGitHubEvents => {
                let Some(dialogs::Dialog::GitHubEvents {
                    generation,
                    workspace,
                    pending,
                    ..
                }) = &mut self.dialog
                else {
                    return;
                };
                if *pending {
                    return;
                }
                *pending = true;
                let (generation, workspace) = (*generation, *workspace);
                let client = self.client.clone();
                net.run(async move {
                    Reply::GitHubEvents(
                        generation,
                        workspace,
                        client.github_events(workspace).await,
                    )
                });
            }
            Action::Security(action) => {
                if !matches!(self.dialog, Some(dialogs::Dialog::Security(_))) {
                    self.dialog = Some(dialogs::Dialog::Security(Default::default()));
                }
                if let Some(dialogs::Dialog::Security(d)) = &mut self.dialog {
                    d.act(net, &self.client, action);
                }
            }
            Action::OpenIntegrations(channel) => {
                let admin = self
                    .model
                    .channel_info(channel)
                    .is_some_and(|c| c.kind != ChannelKind::Direct)
                    && self
                        .model
                        .current_workspace()
                        .is_some_and(|w| w.role.is_admin());
                let channel_name = self
                    .model
                    .channel_info(channel)
                    .map(|c| c.name.clone())
                    .unwrap_or_default();
                let mut dialog =
                    crate::integrations::IntegrationsDialog::new(channel, admin, &channel_name);
                dialog.act(
                    net,
                    &self.client,
                    crate::integrations::IntegrationsAction::Load,
                );
                self.dialog = Some(dialogs::Dialog::Integrations(dialog));
            }
            Action::Integrations(action) => {
                if let Some(dialogs::Dialog::Integrations(d)) = &mut self.dialog {
                    d.act(net, &self.client, action);
                }
            }
            Action::OpenOrganizations => {
                self.organization_generation = self.organization_generation.wrapping_add(1);
                let generation = self.organization_generation;
                self.dialog = Some(dialogs::Dialog::Organizations(
                    dialogs::OrganizationDialog {
                        generation,
                        organizations: Vec::new(),
                        selected: None,
                        workspaces: Vec::new(),
                        members: Vec::new(),
                        name: String::new(),
                        workspace_name: String::new(),
                        pending: true,
                        loaded: false,
                        details_loaded: false,
                    },
                ));
                let client = self.client.clone();
                net.run(
                    async move { Reply::Organizations(generation, client.organizations().await) },
                );
            }
            Action::SelectOrganization(org) => {
                let Some(dialogs::Dialog::Organizations(d)) = &mut self.dialog else {
                    return;
                };
                if d.pending {
                    return;
                }
                let Some(selected) = d.organizations.iter().find(|o| o.id == org) else {
                    return;
                };
                let is_owner = selected.role == Role::Owner;
                d.selected = Some(org);
                d.pending = true;
                d.details_loaded = false;
                d.workspaces.clear();
                d.members.clear();
                let generation = d.generation;
                let client = self.client.clone();
                net.run(async move {
                    let result = async {
                        let workspaces = client.organization_workspaces(org).await?;
                        let members = if is_owner {
                            client.organization_members(org).await?
                        } else {
                            Vec::new()
                        };
                        Ok((workspaces, members))
                    }
                    .await;
                    Reply::OrganizationDetails(generation, org, result)
                });
            }
            Action::CreateOrganization(name) => {
                let Some(dialogs::Dialog::Organizations(d)) = &mut self.dialog else {
                    return;
                };
                if d.pending || agora_core::validate::workspace_name(&name).is_err() {
                    return;
                }
                d.pending = true;
                let generation = d.generation;
                let client = self.client.clone();
                net.run(async move {
                    Reply::OrganizationCreated(generation, client.create_organization(&name).await)
                });
            }
            Action::CreateOrganizationWorkspace(org, name) => {
                let Some(dialogs::Dialog::Organizations(d)) = &mut self.dialog else {
                    return;
                };
                if d.pending
                    || d.selected != Some(org)
                    || agora_core::validate::workspace_name(&name).is_err()
                {
                    return;
                }
                d.pending = true;
                let generation = d.generation;
                let client = self.client.clone();
                net.run(async move {
                    Reply::OrganizationWorkspaceCreated(
                        generation,
                        org,
                        client.create_organization_workspace(org, &name).await,
                    )
                });
            }
            Action::SetOrganizationRole(org, user, role) => {
                let Some(dialogs::Dialog::Organizations(d)) = &mut self.dialog else {
                    return;
                };
                if d.pending || d.selected != Some(org) || role == Role::Owner {
                    return;
                }
                d.pending = true;
                let generation = d.generation;
                let client = self.client.clone();
                net.run(async move {
                    Reply::OrganizationMemberChanged(
                        generation,
                        org,
                        client.set_organization_member(org, user, role).await,
                    )
                });
            }
            Action::OpenOrganizationWorkspace(ws) => {
                self.dialog = None;
                self.select_workspace(net, ws);
            }
            Action::SelectWorkspace(ws) => self.select_workspace(net, ws),
            Action::SelectChannel(id) => {
                self.section = crate::sections::Section::Chat;
                self.inbox = false;
                self.select_channel(net, id);
            }
            Action::JoinChannel(id) => {
                let client = self.client.clone();
                net.run(async move { Reply::ChannelOpened(client.join_channel(id).await) });
            }
            Action::LeaveChannel(id) => {
                let client = self.client.clone();
                net.run(async move { Reply::ChannelLeft(id, client.leave_channel(id).await) });
            }
            Action::LoadOlder(id) => {
                let before = self
                    .model
                    .conversations
                    .get(&id)
                    .and_then(|c| c.messages.first())
                    .map(|m| m.id);
                if before.is_some() {
                    self.load_history(net, id, before);
                }
            }
            Action::Send { channel, thread } => {
                let Some(draft) = self.drafts.get_mut(&(channel, thread)) else {
                    return;
                };
                let body = draft.trim_end().to_string();
                if body.trim().is_empty() {
                    return;
                }
                draft.clear();
                let body = match self.quotes.remove(&(channel, thread)) {
                    Some(q) => agora_core::content::quote(&q.author, &q.body) + &body,
                    None => body,
                };
                let pending = Pending {
                    channel,
                    thread_root: thread,
                    nonce: agora_client::new_nonce(),
                    body,
                    failed: false,
                    file: None,
                };
                self.post(net, pending);
                self.focus_composer = true;
            }
            Action::AttachFiles { channel, thread } => {
                net.run(async move {
                    let picked = rfd::AsyncFileDialog::new()
                        .set_title(tr("Send files"))
                        .pick_files()
                        .await
                        .unwrap_or_default();
                    Reply::FilesPicked {
                        channel,
                        thread,
                        paths: picked.iter().map(|f| f.path().to_path_buf()).collect(),
                    }
                });
            }
            Action::SendFiles {
                channel,
                thread,
                paths,
            } => self.send_files(net, channel, thread, paths),
            Action::SaveFile(attachment) => {
                let secure = self.secure.clone();
                net.run(async move {
                    let name = attachment.name.clone();
                    let target = rfd::AsyncFileDialog::new()
                        .set_title(tr("Save file"))
                        .set_file_name(&name)
                        .save_file()
                        .await;
                    let result = match target {
                        None => Ok(false),
                        Some(target) => save_file(&secure, &attachment, target.path()).await,
                    };
                    Reply::FileSaved(name, result)
                });
            }
            Action::LoadPreview(attachment) => {
                let secure = self.secure.clone();
                net.run(async move {
                    let file = attachment.file;
                    let result = match secure.open_file(&attachment).await {
                        Ok(bytes) => tokio::task::spawn_blocking(move || {
                            crate::preview::thumbnail(&bytes, crate::preview::THUMBNAIL_SIDE)
                        })
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r),
                        Err(e) => Err(e.to_string()),
                    };
                    Reply::PreviewReady(file, result)
                });
            }
            Action::ShareHistory(channel, count) => self.share_history(net, channel, count),
            Action::Retry(nonce) => {
                if let Some(p) = self
                    .model
                    .pending
                    .iter()
                    .find(|p| p.nonce == nonce)
                    .cloned()
                {
                    self.post(net, p);
                }
            }
            Action::Discard(nonce) => self.model.pending.retain(|p| p.nonce != nonce),
            Action::OpenThread(root) => {
                self.model.thread = None;
                self.panel = Panel::Thread;
                if let Some(message) = self.find_message(root) {
                    self.model.thread = Some(crate::model::ThreadView {
                        root: message,
                        replies: Vec::new(),
                        loaded: false,
                    });
                }
                self.load_thread(net, root);
            }
            Action::ClosePanel => {
                if self.panel == Panel::Thread {
                    self.model.thread = None;
                }
                self.results = None;
                self.panel = Panel::Details;
            }
            Action::React(id, emoji) => {
                let client = self.client.clone();
                net.run(async move { Reply::Reacted(id, client.react(id, &emoji).await) });
            }
            Action::SetPinned(id, pinned) => {
                let client = self.client.clone();
                net.run(async move {
                    Reply::Done(if pinned {
                        client.pin_message(id).await
                    } else {
                        client.unpin_message(id).await
                    })
                });
            }
            Action::SetSaved(id, saved) => {
                let Some(ws) = self.model.workspace else {
                    return;
                };
                let client = self.client.clone();
                let secure = self.secure.clone();
                net.run(async move {
                    let done = if saved {
                        client.save_message(id).await
                    } else {
                        client.unsave_message(id).await
                    };
                    match done {
                        Ok(()) => net::saved(&secure, ws).await,
                        Err(e) => Reply::Done(Err(e)),
                    }
                });
            }
            Action::OpenPins => {
                self.panel = Panel::Pins;
                if let Some(channel) = self.model.channel {
                    self.load_pins(net, channel);
                }
            }
            Action::ShowSection(section) => {
                self.show_section(net, section);
            }
            Action::ShowInbox => {
                self.show_section(net, crate::sections::Section::Chat);
                self.inbox = true;
            }
            Action::Filter(channel) => self.filter = channel,
            Action::ShowPane(pane) => {
                self.pane = pane;
                self.dialog = Some(dialogs::Dialog::Preferences);
            }
            Action::OpenChannelFiles => {
                self.panel = Panel::Files;
                self.load_files(net);
            }
            Action::SaveEdit(id, body) => {
                self.dialog = None;
                let Some(message) = self.find_message(id) else {
                    return;
                };
                let mentions = self.mentioned(&body);
                let secure = self.secure.clone();
                net.run(async move { Reply::Edited(secure.edit(&message, &body, mentions).await) });
            }
            Action::Delete(id) => {
                self.dialog = None;
                let client = self.client.clone();
                net.run(async move { Reply::Done(client.delete_message(id).await) });
            }
            Action::OpenDirect(user) => {
                let Some(ws) = self.model.workspace else {
                    return;
                };
                let client = self.client.clone();
                net.run(async move { Reply::ChannelOpened(client.open_direct(ws, user).await) });
            }
            Action::Dialog(dialog) => self.dialog = Some(dialog),
            Action::CloseDialog => self.dialog = None,
            Action::CreateWorkspace(name) => {
                let client = self.client.clone();
                net.run(
                    async move { Reply::WorkspaceOpened(client.create_workspace(&name).await) },
                );
            }
            Action::DeleteWorkspace(id, name) => {
                if let Some(dialogs::Dialog::DeleteWorkspace { pending, .. }) = &mut self.dialog {
                    *pending = true;
                }
                let client = self.client.clone();
                net.run(async move {
                    Reply::WorkspaceDeleted(id, client.delete_workspace(id, &name).await)
                });
            }
            Action::JoinWorkspace(code) => {
                let client = self.client.clone();
                net.run(
                    async move { Reply::WorkspaceOpened(client.join_workspace(code.trim()).await) },
                );
            }
            Action::CreateChannel {
                name,
                topic,
                private,
            } => {
                let Some(ws) = self.model.workspace else {
                    return;
                };
                let client = self.client.clone();
                let request = CreateChannelRequest {
                    name,
                    topic,
                    private,
                };
                net.run(
                    async move { Reply::ChannelOpened(client.create_channel(ws, &request).await) },
                );
            }
            Action::CreateInvite { max_uses, hours } => {
                let Some(ws) = self.model.workspace else {
                    return;
                };
                let client = self.client.clone();
                let request = CreateInviteRequest {
                    max_uses: Some(max_uses),
                    expires_in_hours: Some(hours),
                    role: None,
                };
                net.run(async move {
                    let result: Result<Invite, ClientError> =
                        client.create_invite(ws, &request).await;
                    Reply::Invite(result)
                });
            }
            Action::SetArchived(id, archived) => {
                let client = self.client.clone();
                let request = agora_protocol::UpdateChannelRequest {
                    archived: Some(archived),
                    ..Default::default()
                };
                net.run(async move {
                    Reply::Administered(
                        None,
                        false,
                        client.update_channel(id, &request).await.map(|_| ()),
                    )
                });
            }
            Action::RenameWorkspace(id, name) => {
                self.workspace_pending(true);
                let client = self.client.clone();
                net.run(async move {
                    Reply::Administered(
                        Some(id),
                        false,
                        client.rename_workspace(id, &name).await.map(|_| ()),
                    )
                });
            }
            Action::SetMemberRole(id, user, role) => {
                self.workspace_pending(true);
                let client = self.client.clone();
                net.run(async move {
                    Reply::Administered(
                        Some(id),
                        false,
                        client.set_member_role(id, user, role).await,
                    )
                });
            }
            Action::RemoveMember(id, user) => {
                self.workspace_pending(true);
                let leaving = user == self.model.me.id;
                let client = self.client.clone();
                net.run(async move {
                    Reply::Administered(Some(id), leaving, client.remove_member(id, user).await)
                });
            }
            Action::OpenProfile(user) => {
                self.dialog = Some(dialogs::Dialog::Person(user));
                self.load_profile(net, user);
            }
            Action::EditProfile => {
                let me = &self.model.me;
                let known = self.model.profiles.get(&me.id);
                self.dialog = Some(dialogs::Dialog::Profile(Box::new(
                    crate::people::Editor::new(me, known),
                )));
                self.load_profile(net, self.model.me.id);
            }
            Action::UpdateProfile(request, status) => {
                let client = self.client.clone();
                let changed = status != self.model.me.status;
                net.run(async move {
                    let result = async {
                        let me = client.update_profile(&request).await?;
                        if changed {
                            client.set_status(status).await
                        } else {
                            Ok(me)
                        }
                    }
                    .await;
                    Reply::ProfileUpdated(result)
                });
            }
            Action::SetBusy(busy) => {
                let mut status = self
                    .model
                    .me
                    .status_at(crate::people::now())
                    .cloned()
                    .unwrap_or_default();
                status.busy = busy;
                let empty = !busy && status.text.is_empty() && status.emoji.is_empty();
                let client = self.client.clone();
                net.run(async move {
                    let status = (!empty).then_some(status);
                    Reply::MeChanged(client.set_status(status).await.map(Some))
                });
            }
            Action::PickPicture(which) => {
                let client = self.client.clone();
                net.run(async move { Reply::MeChanged(pick_picture(&client, which).await) });
            }
            Action::RemovePicture(which) => {
                let client = self.client.clone();
                net.run(async move {
                    Reply::MeChanged(client.set_picture(which, None).await.map(Some))
                });
            }
            Action::SetNotify(channel, notify) => {
                let client = self.client.clone();
                net.run(async move { Reply::NotifySet(client.set_notify(channel, notify).await) });
            }
            Action::RecordVoice { channel, thread } => {
                if let Some(player) = &mut self.player {
                    // Otherwise the microphone hears it.
                    if player.playing() {
                        player.toggle(net.ctx());
                    }
                }
                self.recorder = Some(crate::voice::Recorder::start(channel, thread, net.ctx()));
            }
            Action::PauseRecording => {
                if let Some(recorder) = &self.recorder {
                    recorder.set_paused(!recorder.paused());
                }
            }
            Action::DiscardRecording => {
                self.recorder = None;
                self.focus_composer = true;
            }
            Action::SendRecording => {
                let Some(recorder) = self.recorder.take() else {
                    return;
                };
                let (channel, thread) = (recorder.channel, recorder.thread);
                self.focus_composer = true;
                match recorder.finish() {
                    Ok(recording) => {
                        let length =
                            agora_core::content::human_duration(recording.voice.duration_ms);
                        self.post_body(
                            net,
                            channel,
                            thread,
                            format!("🎤 {length}"),
                            Some(Outgoing::Voice(recording)),
                        );
                    }
                    Err(why) => self.notices.push(
                        match why {
                            crate::voice::Empty::TooShort => {
                                tr("The voice message was too short to send.")
                            }
                            crate::voice::Empty::Silent => {
                                tr("Nothing was heard. Check the microphone.")
                            }
                        }
                        .to_string(),
                    ),
                }
            }
            Action::PlayVoice(attachment, from) => {
                if let Some(player) = self.player.as_mut().filter(|p| p.file == attachment.file) {
                    match from {
                        None => player.toggle(net.ctx()),
                        Some(at) => {
                            player.seek(at);
                            if !player.playing() {
                                player.toggle(net.ctx());
                            }
                        }
                    }
                    return;
                }
                self.player = None;
                self.voice_loading = Some((attachment.file, from.unwrap_or(0.0)));
                let secure = self.secure.clone();
                net.run(async move {
                    let result = match secure.open_file(&attachment).await {
                        Ok(bytes) => {
                            tokio::task::spawn_blocking(move || crate::voice::decode_wav(&bytes))
                                .await
                                .map_err(|e| e.to_string())
                                .and_then(|r| r)
                        }
                        Err(e) => Err(e.to_string()),
                    };
                    Reply::VoiceReady(attachment.file, result)
                });
            }
            Action::VoiceSpeed => {
                let speeds = crate::voice::SPEEDS;
                let at = speeds
                    .iter()
                    .position(|s| (*s - self.voice_speed).abs() < 0.01)
                    .unwrap_or(0);
                self.voice_speed = speeds.get(at + 1).copied().unwrap_or(1.0);
                if let Some(player) = &self.player {
                    player.set_speed(self.voice_speed);
                }
            }
            Action::SendPoll {
                channel,
                thread,
                text,
            } => {
                self.dialog = None;
                self.post_body(net, channel, thread, text, None);
            }
            Action::Vote(id, option) => {
                let Some(message) = self.find_message(id) else {
                    return;
                };
                let Some(poll) = agora_core::content::Poll::parse(&message.body) else {
                    return;
                };
                let flips = crate::poll::flips(&poll, &message.reactions, self.model.me.id, option);
                let client = self.client.clone();
                net.run(async move {
                    let mut result = Ok(message.reactions);
                    for mark in flips {
                        result = client.react(id, mark).await;
                        if result.is_err() {
                            break;
                        }
                    }
                    Reply::Reacted(id, result)
                });
            }
            Action::Quote { message, thread } => {
                let Some(message) = self.find_message(message) else {
                    return;
                };
                let place = (message.channel_id, thread);
                self.quotes.insert(
                    place,
                    Quote {
                        author: message.author.display_name,
                        body: message.body,
                    },
                );
                let end = self.drafts.get(&place).map_or(0, |d| d.chars().count());
                crate::view::focus_composer(net.ctx(), place.0, place.1, end);
            }
            Action::Unquote { channel, thread } => {
                self.quotes.remove(&(channel, thread));
            }
            Action::Forward { body, author, to } => {
                use agora_core::content::{parse, Content};
                self.dialog = None;
                let (body, file) = match parse(&body) {
                    Content::File {
                        attachment,
                        caption,
                    } => {
                        let file = Outgoing::Copy {
                            attachment,
                            caption: caption.to_string(),
                        };
                        (agora_core::content::preview(&body), Some(file))
                    }
                    Content::Text(text) if author != self.model.me.display_name => {
                        (agora_core::content::forwarded(&author, text), None)
                    }
                    _ => (body.clone(), None),
                };
                self.post_body(net, to, None, body, file);
                self.notices.push(tr("Forwarded.").to_string());
            }
            Action::UpdateTopic(id, topic) => {
                self.dialog = None;
                let client = self.client.clone();
                let request = agora_protocol::UpdateChannelRequest {
                    topic: Some(topic),
                    ..Default::default()
                };
                net.run(
                    async move { Reply::ChannelOpened(client.update_channel(id, &request).await) },
                );
            }
            Action::Search => {
                let query = self.search.trim().to_string();
                let Some(ws) = self.model.workspace else {
                    return;
                };
                if query.is_empty() {
                    self.results = None;
                    return;
                }
                let secure = self.secure.clone();
                net.run(async move {
                    let result = secure.search(ws, &query).await;
                    Reply::Search(query, result)
                });
            }
            Action::OpenResult(message) => {
                self.section = crate::sections::Section::Chat;
                self.inbox = false;
                self.select_channel(net, message.channel_id);
                if let Some(root) = message.thread_root_id {
                    self.panel = Panel::Thread;
                    self.load_thread(net, root);
                }
            }
            Action::Typing { channel, thread } => {
                if !self.behaviour.hide_typing && now - self.last_typing > TYPING_EVERY {
                    self.last_typing = now;
                    if let Some(rt) = &self.realtime {
                        rt.send(ClientFrame::Typing {
                            channel_id: channel,
                            thread_root_id: thread,
                        });
                    }
                }
            }
            Action::JoinCall(channel) => {
                if self.call.as_ref().is_some_and(|c| c.channel == channel) {
                    return;
                }
                // Joining another call leaves this one.
                self.call = None;
                self.joining = Some(channel);
                let secure = self.secure.clone();
                net.run(
                    async move { Reply::CallKey(channel, true, secure.call_key(channel).await) },
                );
            }
            Action::LeaveCall => {
                self.joining = None;
                if let Some(call) = self.call.take() {
                    if let Some(rt) = &self.realtime {
                        rt.send(ClientFrame::CallLeave {
                            channel_id: call.channel,
                        });
                    }
                }
            }
            Action::ToggleMute => {
                if let Some(call) = &self.call {
                    call.set_muted(!call.muted());
                    self.announce_call_state();
                }
            }
            Action::ToggleCallFullscreen => {
                self.call_fullscreen = !self.call_fullscreen && self.call.is_some();
            }
            Action::ToggleCamera => {
                if let Some(call) = &mut self.call {
                    call.set_camera(!call.camera_on);
                    self.announce_call_state();
                }
            }
            Action::TogglePanel
            | Action::Logout
            | Action::CheckForUpdates
            | Action::LogoutForget
            | Action::SettingsChanged
            | Action::Copy(_)
            | Action::FocusSearch
            | Action::Quit
            | Action::CheckServer
            | Action::SignIn
            | Action::ResetPassword => {}
        }
    }

    fn find_message(&self, id: MessageId) -> Option<Message> {
        self.model
            .conversations
            .values()
            .flat_map(|c| c.messages.iter())
            .chain(self.results.iter().flat_map(|(_, r)| r.iter()))
            .chain(
                self.model
                    .thread
                    .iter()
                    .flat_map(|t| std::iter::once(&t.root).chain(t.replies.iter())),
            )
            .find(|m| m.id == id)
            .cloned()
    }

    /// Whether the person may delete `message`: their own, or any as a moderator.
    pub fn can_delete(&self, message: &Message) -> bool {
        message.author.id == self.model.me.id
            || self
                .model
                .current_workspace()
                .is_some_and(|w| w.role.can_moderate())
    }
}

/// The cursor over anything that can be pressed is the pointing hand. Most of Ágora's buttons,
/// rows and chips are drawn by the shared Nodalia widgets, which do not ask for it, so the frame
/// asks once at its end: when nothing claimed the cursor (text fields, resize edges and links
/// do) and the pointer is over a widget that senses a click, it becomes the hand.
fn pressables_show_a_hand(ctx: &egui::Context) {
    if ctx.output(|o| o.cursor_icon) != egui::CursorIcon::Default {
        return;
    }
    let hovered: Vec<egui::Id> = ctx.interaction_snapshot(|s| s.hovered.iter().copied().collect());
    let over_pressable = hovered.into_iter().any(|id| {
        ctx.read_response(id)
            .is_some_and(|r| r.enabled() && r.sense.senses_click())
    });
    if over_pressable {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let focused = ctx.input(|i| i.focused);
        if let Screen::Main(main) = &mut self.screen {
            main.model.focused = focused;
        }
        self.handle_replies(now);
        self.apply_appearance(&ctx);
        self.updates.tick(&ctx);

        let decorated = !self.ndl_controls();
        if self.decorated != Some(decorated) {
            if self.decorated.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(decorated));
            }
            self.decorated = Some(decorated);
        }

        if let Screen::Main(main) = &mut self.screen {
            main.model.focused = focused;
            if focused && !self.was_focused {
                main.refocused(&self.net);
            }
        }
        self.was_focused = focused;

        self.toasts.retain(|t| t.until > now);
        #[cfg(target_os = "linux")]
        let chosen = self.global_menu_commands();
        #[cfg(not(target_os = "linux"))]
        let chosen = Vec::new();
        self.act(&ctx, chosen, now);
        let actions = match &mut self.screen {
            Screen::SignIn(_) | Screen::Restoring => signin::show(ui, self),
            Screen::Main(_) => view::show(ui, self, now),
        };
        self.act(&ctx, actions, now);
        if let Screen::Main(main) = &mut self.screen {
            main.load_pictures(&self.net);
            main.tend_voice(&ctx);
        }
        self.updates.show(&ctx);

        // Typing indicators and toasts expire on their own: wake up to remove them.
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.window_fill.to_normalized_gamma_f32()
    }
}

/// The server's name and registration policy, for the sign-in screen.
pub type ServerCheck = Result<ServerInfo, String>;

/// The most files one pick or drop sends, so a dropped folder's worth cannot flood a conversation.
const FILES_AT_ONCE: usize = 20;

/// Read a file from this computer, encrypt it and send it.
async fn send_file(
    secure: &Secure,
    channel: ChannelId,
    file: Outgoing,
    nonce: &str,
    thread: Option<MessageId>,
) -> agora_client::Result<Message> {
    let path = match file {
        Outgoing::Path(path) => path,
        Outgoing::Voice(recording) => {
            let name = format!("{}.wav", tr("Voice message"));
            return secure
                .send_file(
                    channel,
                    &name,
                    "audio/wav",
                    &recording.wav,
                    "",
                    nonce,
                    thread,
                    Some(recording.voice),
                )
                .await;
        }
        // Fetched and encrypted again under a new key: the other conversation gets a file of its
        // own, not a way into this one's.
        Outgoing::Copy {
            attachment,
            caption,
        } => {
            let data = secure.open_file(&attachment).await?;
            return secure
                .send_file(
                    channel,
                    &attachment.name,
                    &attachment.mime,
                    &data,
                    &caption,
                    nonce,
                    thread,
                    attachment.voice,
                )
                .await;
        }
    };
    let path = path.as_path();
    let local = |e: std::io::Error| ClientError::Local(e.to_string());
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let size = tokio::fs::metadata(path).await.map_err(local)?.len();
    if size > agora_core::limits::FILE_MAX_BYTES {
        return Err(ClientError::Local(trf(
            "{} is too large to send.",
            &[&agora_core::content::safe_file_name(&name)],
        )));
    }
    let data = tokio::fs::read(path).await.map_err(local)?;
    secure
        .send_file(
            channel,
            &name,
            mime_type(&name),
            &data,
            "",
            nonce,
            thread,
            None,
        )
        .await
}

/// The largest image file taken for a profile picture; it is shrunk before it is sent.
const PICTURE_FILE_MAX: u64 = 40 * 1024 * 1024;

/// Ask for an image and make it one of this person's pictures. `None` when they cancel.
async fn pick_picture(
    client: &Client,
    which: agora_protocol::Picture,
) -> agora_client::Result<Option<agora_protocol::User>> {
    let title = match which {
        agora_protocol::Picture::Avatar => tr("Change the picture"),
        agora_protocol::Picture::Banner => tr("Change the banner"),
    };
    let Some(picked) = rfd::AsyncFileDialog::new()
        .set_title(title)
        .add_filter(tr("Images"), &["png", "jpg", "jpeg", "webp", "gif"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let local = |e: std::io::Error| ClientError::Local(e.to_string());
    let unusable = || ClientError::Local(tr("That file cannot be used as a picture.").to_string());
    if tokio::fs::metadata(picked.path())
        .await
        .map_err(local)?
        .len()
        > PICTURE_FILE_MAX
    {
        return Err(unusable());
    }
    let bytes = tokio::fs::read(picked.path()).await.map_err(local)?;
    let ready = tokio::task::spawn_blocking(move || crate::people::prepare(&bytes, which))
        .await
        .map_err(|_| unusable())?
        .map_err(|e| {
            tracing::debug!("profile picture: {e}");
            unusable()
        })?;
    client.set_picture(which, Some(ready)).await.map(Some)
}

/// Download, decrypt and write a file a message carries. Written beside the target first, so a
/// failure never leaves half a file under the name the person chose.
async fn save_file(
    secure: &Secure,
    attachment: &agora_core::content::Attachment,
    target: &std::path::Path,
) -> agora_client::Result<bool> {
    let local = |e: std::io::Error| ClientError::Local(e.to_string());
    let data = secure.open_file(attachment).await?;
    let mut partial = target.as_os_str().to_owned();
    partial.push(".part");
    let partial = std::path::PathBuf::from(partial);
    tokio::fs::write(&partial, &data).await.map_err(local)?;
    tokio::fs::rename(&partial, target).await.map_err(local)?;
    Ok(true)
}

/// A media type from a file's extension, for the few kinds a client might show differently.
fn mime_type(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("pdf") => "application/pdf",
        Some("txt" | "md") => "text/plain",
        Some("zip") => "application/zip",
        Some("mp4") => "video/mp4",
        Some("mp3") => "audio/mpeg",
        _ => "",
    }
}

#[cfg(test)]
mod font_tests {
    #[test]
    fn the_interface_is_drawn_in_nodalia_arco() {
        let fonts = super::fonts();
        for (family, face) in [
            (egui::FontFamily::Proportional, nodalia_arco::UI[0]),
            (egui::FontFamily::Monospace, nodalia_arco::MONO),
        ] {
            let stack = &fonts.families[&family];
            assert_eq!(fonts.font_data[&stack[0]].bytes(), face);
            assert!(stack.len() > 1, "egui's faces stay behind: {stack:?}");
        }
    }
}
