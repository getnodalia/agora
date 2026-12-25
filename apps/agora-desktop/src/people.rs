// SPDX-License-Identifier: MIT OR Apache-2.0
//! How a person looks: their picture, banner, colour, status and profile, everywhere they appear.
//!
//! Pictures are asked for the first time they are drawn and kept as textures by person and
//! version, so a new picture replaces the old one by itself. Until one arrives, and for whoever
//! has none, the person is drawn as NDL draws them: their initial on their colour.

use std::collections::HashMap;

use agora_core::{limits, UserId};
use agora_protocol::{Picture, Profile, UpdateProfileRequest, User, UserStatus};
use egui::{
    pos2, vec2, Align, Color32, CornerRadius, Id, Layout, Margin, Rect, Response, RichText, Sense,
    Stroke, TextureHandle, Ui, UiBuilder,
};
use nodalia_theme::creator::{self as cr, Look};
use nodalia_theme::enterprise as ent;
use nodalia_theme::font_size;
use nodalia_theme::for_egui::color;

use crate::app::{Action, Main};
use crate::i18n::{tr, trf};
use crate::preview::Thumbnail;

/// The longest side pictures are kept at in memory: twice what the largest place draws.
pub const AVATAR_SIDE: u32 = 200;
pub const BANNER_SIDE: u32 = 960;
/// How wide a banner is for its height.
const BANNER_SHAPE: u32 = 3;

/// This moment, as the server writes it.
pub fn now() -> agora_protocol::Timestamp {
    chrono::Utc::now().timestamp_millis()
}

// --- Pictures ------------------------------------------------------------------------------------

#[derive(Clone)]
enum Slot {
    Loading,
    Ready(TextureHandle),
    Failed,
}

#[derive(Clone, Default)]
struct Pictures {
    slots: HashMap<(UserId, Picture), (i64, Slot)>,
    wanted: Vec<(UserId, Picture, i64)>,
}

fn store_id() -> Id {
    Id::unique("agora-pictures")
}

fn version(user: &User, which: Picture) -> i64 {
    match which {
        Picture::Avatar => user.avatar,
        Picture::Banner => user.banner,
    }
}

/// The person's picture, asking for it when this is the first time it is drawn.
fn texture(ctx: &egui::Context, user: &User, which: Picture) -> Option<TextureHandle> {
    let version = version(user, which);
    if version == 0 {
        return None;
    }
    ctx.data_mut(|d| {
        let pictures = d.get_temp_mut_or_default::<Pictures>(store_id());
        let key = (user.id, which);
        match pictures.slots.get(&key) {
            Some((v, slot)) if *v >= version => match slot {
                Slot::Ready(texture) => Some(texture.clone()),
                _ => None,
            },
            _ => {
                pictures.slots.insert(key, (version, Slot::Loading));
                pictures.wanted.push((user.id, which, version));
                None
            }
        }
    })
}

/// The pictures drawn since the last call that nobody has fetched yet.
pub fn take_wanted(ctx: &egui::Context) -> Vec<(UserId, Picture, i64)> {
    ctx.data_mut(|d| std::mem::take(&mut d.get_temp_mut_or_default::<Pictures>(store_id()).wanted))
}

/// A fetched picture. One that a newer version has replaced meanwhile is dropped.
pub fn arrived(
    ctx: &egui::Context,
    user: UserId,
    which: Picture,
    version: i64,
    result: Result<Thumbnail, String>,
) {
    let slot = match result {
        Ok(image) => Slot::Ready(ctx.load_texture(
            format!("agora-{}-{user}", which.path()),
            image.color_image(),
            egui::TextureOptions::LINEAR,
        )),
        Err(e) => {
            tracing::debug!("no {} for {user}: {e}", which.path());
            Slot::Failed
        }
    };
    ctx.data_mut(|d| {
        let pictures = d.get_temp_mut_or_default::<Pictures>(store_id());
        let entry = pictures
            .slots
            .entry((user, which))
            .or_insert((version, Slot::Loading));
        if entry.0 == version {
            entry.1 = slot;
        }
    });
}

/// Forget every picture: another account, maybe on another server, starts clean.
pub fn forget(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(store_id(), Pictures::default()));
}

/// The part of a `w` by `h` picture that fills `rect` without stretching.
fn cover(size: egui::Vec2, rect: Rect) -> Rect {
    let (w, h) = (size.x.max(1.0), size.y.max(1.0));
    let shape = rect.width().max(1.0) / rect.height().max(1.0);
    let (u, v) = if w / h > shape {
        (h * shape / w, 1.0)
    } else {
        (1.0, w / shape / h)
    };
    Rect::from_center_size(pos2(0.5, 0.5), vec2(u, v))
}

fn draw(ui: &Ui, rect: Rect, corners: CornerRadius, texture: &TextureHandle) {
    ui.painter().add(
        egui::epaint::RectShape::filled(rect, corners, Color32::WHITE)
            .with_texture(texture.id(), cover(texture.size_vec2(), rect)),
    );
}

// --- Avatars -------------------------------------------------------------------------------------

/// What picks a person's colour: the one they chose, else their id.
fn seed(user: &User) -> i64 {
    if user.color > 0 {
        i64::from(user.color) - 1
    } else {
        user.id.0
    }
}

/// A profile colour by its number, `1..=PROFILE_COLORS`: the same ones NDL gives avatars.
fn profile_color(look: &Look, number: i64) -> Color32 {
    let p = &look.palette;
    let choices = [
        p.accent_default,
        p.status_info_fg,
        p.status_success_fg,
        p.status_warning_fg,
        p.status_danger_fg,
    ];
    let i = usize::try_from(number.rem_euclid(choices.len() as i64)).unwrap_or(0);
    choices.get(i).map_or(Color32::GRAY, |c| color(*c))
}

fn busy(user: &User) -> bool {
    user.status_at(now()).is_some_and(|s| s.busy)
}

/// The presence dot at the corner of an avatar, or the "do not disturb" sign.
fn presence(ui: &Ui, look: &Look, rect: Rect, online: bool, busy: bool) {
    let p = &look.palette;
    // As NDL draws it, but on a large picture it stops growing and sits on its edge.
    let large = rect.width() > 48.0;
    let r = if large {
        7.0
    } else {
        (rect.width() * 0.16).max(3.5)
    };
    let c = if large {
        rect.center() + egui::Vec2::angled(std::f32::consts::FRAC_PI_4) * rect.width() * 0.5
    } else {
        rect.right_bottom() - vec2(r, r)
    };
    let painter = ui.painter();
    painter.circle_filled(c, r + 1.5, color(p.surface_panel));
    if busy {
        painter.circle_filled(c, r, color(p.status_danger_fg));
        painter.line_segment(
            [c - vec2(r * 0.5, 0.0), c + vec2(r * 0.5, 0.0)],
            Stroke::new((r * 0.4).max(1.5), color(p.surface_panel)),
        );
    } else if online {
        painter.circle_filled(c, r, color(p.status_success_fg));
    } else {
        painter.circle_stroke(c, r - 0.5, Stroke::new(1.5, color(p.text_tertiary)));
    }
}

/// Draw the person's picture over an avatar NDL has just painted at `rect`. The shared sidebar
/// and rows know only initials; this goes when they take a picture themselves.
pub fn over(ui: &Ui, look: &Look, user: &User, rect: Rect, online: Option<bool>) {
    let picture = texture(ui.ctx(), user, Picture::Avatar);
    if let Some(texture) = &picture {
        draw(
            ui,
            rect,
            CornerRadius::same((rect.width() / 2.0) as u8),
            texture,
        );
    }
    if let Some(online) = online {
        let busy = busy(user);
        if picture.is_some() || busy || rect.width() > 48.0 {
            presence(ui, look, rect, online, busy);
        }
    }
}

/// A round avatar: the person's picture, else their initial on their colour. `online` adds the
/// presence dot.
pub fn avatar(ui: &mut Ui, look: &Look, user: &User, size: f32, online: Option<bool>) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
    ent::avatar(
        &mut child,
        look,
        seed(user),
        &user.display_name,
        size,
        online.filter(|_| size <= 48.0),
    );
    over(ui, look, user, rect, online);
    response
}

/// An avatar that opens the person's profile.
pub fn avatar_button(ui: &mut Ui, look: &Look, user: &User, size: f32, actions: &mut Vec<Action>) {
    let response = avatar(ui, look, user, size, None).interact(Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &user.display_name));
    if response.clicked() {
        actions.push(Action::OpenProfile(user.id));
    }
}

/// The colour the shared sidebar pieces should give this person's initial.
pub fn seed_of(user: &User) -> i64 {
    seed(user)
}

// --- Status --------------------------------------------------------------------------------------

/// The status as one line: its emoji and words, or what do not disturb means when it has none.
pub fn status_line(user: &User) -> Option<String> {
    let status = user.status_at(now())?;
    let words = match (status.text.is_empty(), status.busy) {
        (false, _) => status.text.as_str(),
        (true, true) => tr("Do not disturb"),
        (true, false) => "",
    };
    let line = format!("{} {words}", status.emoji);
    let line = line.trim();
    (!line.is_empty()).then(|| line.to_string())
}

// --- Banner and card -----------------------------------------------------------------------------

/// The banner with the avatar over its lower edge. Returns where each was drawn; the cursor is
/// left below the avatar.
fn header(
    ui: &mut Ui,
    look: &Look,
    user: &User,
    corners: CornerRadius,
    face: f32,
    online: Option<bool>,
) -> (Rect, Rect) {
    let p = &look.palette;
    let width = ui.available_width();
    let height = width / BANNER_SHAPE as f32;
    let (whole, _) = ui.allocate_exact_size(vec2(width, height + face * 0.5), Sense::hover());
    let banner = Rect::from_min_size(whole.min, vec2(width, height));
    match texture(ui.ctx(), user, Picture::Banner) {
        Some(texture) => draw(ui, banner, corners, &texture),
        None => {
            // Their colour, quiet enough for the picture to stand out on it.
            let fill = profile_color(look, seed(user));
            ui.painter()
                .rect_filled(banner, corners, color(p.surface_raised));
            ui.painter()
                .rect_filled(banner, corners, fill.gamma_multiply(0.45));
        }
    }
    let at = Rect::from_center_size(
        pos2(banner.left() + 14.0 + face / 2.0, banner.bottom()),
        vec2(face, face),
    );
    ui.painter()
        .circle_filled(at.center(), face / 2.0 + 4.0, color(p.surface_panel));
    let mut child = ui.new_child(UiBuilder::new().max_rect(at));
    avatar(&mut child, look, user, face, online);
    (banner, at)
}

fn wrapped(ui: &mut Ui, text: RichText) {
    ui.add(egui::Label::new(text).wrap().selectable(true));
}

/// Name, handle, title, status and bio.
fn about(ui: &mut Ui, look: &Look, user: &User, profile: Option<&Profile>, online: bool) {
    let p = &look.palette;
    ui.spacing_mut().item_spacing.y = 2.0;
    wrapped(
        ui,
        RichText::new(&user.display_name)
            .size(font_size::TITLE)
            .strong()
            .color(color(p.text_primary)),
    );
    if let Some(profile) = profile.filter(|x| !x.title.is_empty()) {
        wrapped(
            ui,
            RichText::new(&profile.title).color(color(p.text_primary)),
        );
    }
    let state = if busy(user) {
        tr("Do not disturb")
    } else if online {
        tr("Online")
    } else {
        tr("Offline")
    };
    ui.label(
        RichText::new(format!("@{} · {state}", user.username))
            .size(font_size::SMALL)
            .color(color(p.text_tertiary)),
    );
    if let Some(line) = status_line(user).filter(|l| l != tr("Do not disturb")) {
        ui.add_space(6.0);
        wrapped(ui, RichText::new(line).color(color(p.text_primary)));
        if let Some(until) = user.status_at(now()).and_then(|s| s.until) {
            ui.label(
                RichText::new(trf("Until {}", &[&moment(until)]))
                    .size(font_size::CAPTION)
                    .color(color(p.text_tertiary)),
            );
        }
    }
    if let Some(profile) = profile.filter(|x| !x.bio.is_empty()) {
        ui.add_space(8.0);
        wrapped(
            ui,
            RichText::new(&profile.bio).color(color(p.text_secondary)),
        );
    }
}

/// A time today by its clock, any other day with its date.
fn moment(at: agora_protocol::Timestamp) -> String {
    let (day, clock) = (crate::formats::date(at), crate::formats::clock(at));
    if day == crate::formats::date(now()) {
        clock
    } else {
        format!("{day}, {clock}")
    }
}

/// The person as a card in the details panel.
pub fn card(ui: &mut Ui, main: &Main, look: &Look, user: &User) {
    let p = &look.palette;
    let online = main.model.online.contains(&user.id);
    egui::Frame::NONE
        .fill(color(p.surface_panel))
        .stroke(Stroke::new(1.0, color(p.border_subtle)))
        .corner_radius(CornerRadius::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let corners = CornerRadius {
                nw: 14,
                ne: 14,
                sw: 0,
                se: 0,
            };
            header(ui, look, user, corners, 60.0, Some(online));
            egui::Frame::NONE
                .inner_margin(Margin {
                    left: 14,
                    right: 14,
                    top: 8,
                    bottom: 14,
                })
                .show(ui, |ui| {
                    about(ui, look, user, main.model.profiles.get(&user.id), online);
                });
        });
}

/// Someone's profile, in its dialog.
pub fn view_profile(ui: &mut Ui, main: &Main, look: &Look, id: UserId, actions: &mut Vec<Action>) {
    let profile = main.model.profiles.get(&id);
    let Some(user) = main.model.person(id).or(profile.map(|p| &p.user)).cloned() else {
        ui.label(tr("Working…"));
        return;
    };
    let online = main.model.online.contains(&id);
    header(ui, look, &user, CornerRadius::same(14), 84.0, Some(online));
    ui.add_space(6.0);
    ui.vertical(|ui| about(ui, look, &user, profile, online));
    ui.add_space(16.0);
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 32.0),
        Layout::right_to_left(Align::Center),
        |ui| {
            if id == main.model.me.id {
                if cr::primary_button(ui, look, tr("Edit profile"), true).clicked() {
                    actions.push(Action::EditProfile);
                }
            } else if cr::primary_button(ui, look, tr("Send a message"), true).clicked() {
                actions.push(Action::OpenDirect(id));
            }
        },
    );
}

// --- The person's own profile --------------------------------------------------------------------

/// When a status ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clear {
    /// As it was.
    Kept,
    Never,
    Minutes(i64),
    Today,
}

impl Clear {
    const CHOICES: [Clear; 5] = [
        Clear::Never,
        Clear::Minutes(30),
        Clear::Minutes(60),
        Clear::Minutes(240),
        Clear::Today,
    ];

    fn label(self, kept: Option<agora_protocol::Timestamp>) -> String {
        match self {
            Clear::Kept => kept.map_or_else(
                || tr("Don't clear").to_string(),
                |at| trf("Until {}", &[&moment(at)]),
            ),
            Clear::Never => tr("Don't clear").to_string(),
            Clear::Minutes(30) => tr("30 minutes").to_string(),
            Clear::Minutes(60) => tr("1 hour").to_string(),
            Clear::Minutes(m) => trf("{} hours", &[&(m / 60).to_string()]),
            Clear::Today => tr("Today").to_string(),
        }
    }

    fn until(self, kept: Option<agora_protocol::Timestamp>) -> Option<agora_protocol::Timestamp> {
        match self {
            Clear::Kept => kept,
            Clear::Never => None,
            Clear::Minutes(m) => Some(now() + m * 60_000),
            Clear::Today => chrono::Local::now()
                .date_naive()
                .and_hms_opt(23, 59, 59)
                .and_then(|t| t.and_local_timezone(chrono::Local).latest())
                .map(|t| t.timestamp_millis()),
        }
    }
}

/// What the profile dialog is editing.
#[derive(Clone, Debug)]
pub struct Editor {
    pub name: String,
    pub title: String,
    pub bio: String,
    pub color: u8,
    pub emoji: String,
    pub text: String,
    pub busy: bool,
    pub clear: Clear,
    kept: Option<agora_protocol::Timestamp>,
    /// The title and the bio came from the server: saving before that would wipe them.
    pub loaded: bool,
    pub pending: bool,
}

impl Editor {
    pub fn new(me: &User, profile: Option<&Profile>) -> Editor {
        let status = me.status_at(now()).cloned().unwrap_or_default();
        let mut editor = Editor {
            name: me.display_name.clone(),
            title: String::new(),
            bio: String::new(),
            color: me.color,
            emoji: status.emoji,
            text: status.text,
            busy: status.busy,
            clear: Clear::Kept,
            kept: status.until,
            loaded: false,
            pending: false,
        };
        if let Some(profile) = profile {
            editor.fill(profile);
        }
        editor
    }

    pub fn fill(&mut self, profile: &Profile) {
        if !self.loaded {
            self.title.clone_from(&profile.title);
            self.bio.clone_from(&profile.bio);
            self.loaded = true;
        }
    }

    fn status(&self) -> Option<UserStatus> {
        let text = self.text.trim();
        if text.is_empty() && self.emoji.is_empty() && !self.busy {
            return None;
        }
        Some(UserStatus {
            emoji: self.emoji.clone(),
            text: text.to_string(),
            until: self.clear.until(self.kept),
            busy: self.busy,
        })
    }

    fn valid(&self) -> bool {
        let fits = |s: &str, max: usize| s.trim().chars().count() <= max;
        !self.name.trim().is_empty()
            && fits(&self.name, limits::DISPLAY_NAME_MAX)
            && fits(&self.title, limits::TITLE_MAX)
            && fits(&self.bio, limits::BIO_MAX)
            && fits(&self.text, limits::STATUS_TEXT_MAX)
    }
}

/// A round button over a picture.
fn camera_button(ui: &mut Ui, look: &Look, at: egui::Pos2, id: Id, label: &str) -> Response {
    let p = &look.palette;
    let rect = Rect::from_center_size(at, vec2(30.0, 30.0));
    let response = ui.interact(rect, id, Sense::click());
    ui.painter()
        .circle_filled(at, 15.0, color(p.surface_raised));
    if response.hovered() || response.has_focus() {
        ui.painter()
            .circle_filled(at, 15.0, color(p.control_bg_hover));
    }
    if let Some(icon) = nodalia_theme::icons::get("camera") {
        nodalia_theme::icons::suite::paint_tool(
            ui.painter(),
            rect.shrink(6.5),
            icon,
            color(p.text_primary),
            color(p.accent_text),
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response.on_hover_text(label)
}

/// Pick a picture, or take off the one there is.
fn picture_control(
    ui: &mut Ui,
    look: &Look,
    at: egui::Pos2,
    which: Picture,
    set: bool,
    actions: &mut Vec<Action>,
) {
    let (change, remove) = match which {
        Picture::Avatar => (tr("Change the picture"), tr("Remove the picture")),
        Picture::Banner => (tr("Change the banner"), tr("Remove the banner")),
    };
    let button = camera_button(ui, look, at, Id::unique(("agora-picture", which)), change);
    if !set {
        if button.clicked() {
            actions.push(Action::PickPicture(which));
        }
        return;
    }
    egui::Popup::menu(&button).show(|ui| {
        if ui.button(change).clicked() {
            actions.push(Action::PickPicture(which));
        }
        if ui.button(remove).clicked() {
            actions.push(Action::RemovePicture(which));
        }
    });
}

fn heading(ui: &mut Ui, look: &Look, text: &str, used: Option<(usize, usize)>) {
    let p = &look.palette;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 16.0;
        ui.label(
            RichText::new(text)
                .size(font_size::SMALL)
                .color(color(p.text_secondary)),
        );
        // Only worth the noise when the limit is near.
        if let Some((used, max)) = used.filter(|(used, max)| used * 5 >= max * 4) {
            let ink = if used > max {
                p.status_danger_fg
            } else {
                p.text_tertiary
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{used}/{max}"))
                        .size(font_size::CAPTION)
                        .color(color(ink)),
                );
            });
        }
    });
}

fn line(ui: &mut Ui, look: &Look, text: &mut String, hint: &str, width: f32) {
    cr::field_frame(look)
        .inner_margin(Margin::symmetric(8, 0))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .frame(egui::Frame::NONE)
                    .hint_text(hint)
                    .align(egui::Align2::LEFT_CENTER)
                    .desired_width(width - 18.0),
            )
        });
}

/// The person's own profile, in its dialog. `true` when it should close.
pub fn edit_profile(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    editor: &mut Editor,
    actions: &mut Vec<Action>,
) -> bool {
    let p = &look.palette;
    ui.spacing_mut().item_spacing.y = 4.0;
    // Seen as it will be once saved.
    let mut me = main.model.me.clone();
    me.color = editor.color;
    if !editor.name.trim().is_empty() {
        me.display_name = editor.name.trim().to_string();
    }
    let (banner, face) = header(ui, look, &me, CornerRadius::same(14), 84.0, None);
    picture_control(
        ui,
        look,
        banner.right_top() + vec2(-24.0, 24.0),
        Picture::Banner,
        me.banner != 0,
        actions,
    );
    picture_control(
        ui,
        look,
        face.right_bottom() + vec2(-11.0, -11.0),
        Picture::Avatar,
        me.avatar != 0,
        actions,
    );

    let width = ui.available_width();
    let count = |s: &str| s.trim().chars().count();
    ui.columns(2, |sides| {
        let [left, right] = sides else {
            return;
        };
        heading(
            left,
            look,
            tr("Display name"),
            Some((count(&editor.name), limits::DISPLAY_NAME_MAX)),
        );
        let room = left.available_width();
        line(left, look, &mut editor.name, "", room);
        heading(
            right,
            look,
            tr("Title"),
            Some((count(&editor.title), limits::TITLE_MAX)),
        );
        let room = right.available_width();
        line(right, look, &mut editor.title, tr("What you do"), room);
    });
    heading(
        ui,
        look,
        tr("About you"),
        Some((count(&editor.bio), limits::BIO_MAX)),
    );
    cr::field_frame(look)
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut editor.bio)
                    .frame(egui::Frame::NONE)
                    .hint_text(tr("Anything your team should know about you"))
                    .desired_rows(3)
                    .desired_width(width - 18.0),
            );
        });

    heading(ui, look, tr("Color"), None);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for number in 0..=limits::PROFILE_COLORS {
            let (rect, response) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
            let fill = if number == 0 {
                profile_color(look, main.model.me.id.0)
            } else {
                profile_color(look, i64::from(number) - 1)
            };
            let selected = editor.color == number;
            if selected || response.has_focus() {
                ui.painter().circle_stroke(
                    rect.center(),
                    13.0,
                    Stroke::new(2.0, color(p.border_focus)),
                );
            }
            ui.painter().circle_filled(rect.center(), 9.5, fill);
            if number == 0 {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "A",
                    egui::FontId::proportional(font_size::CAPTION),
                    color(p.text_on_accent),
                );
            }
            let name = if number == 0 {
                tr("Automatic").to_string()
            } else {
                trf("Color {}", &[&number.to_string()])
            };
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, &name)
            });
            if response.clicked() {
                editor.color = number;
            }
        }
    });

    heading(
        ui,
        look,
        tr("Status"),
        Some((count(&editor.text), limits::STATUS_TEXT_MAX)),
    );
    ui.horizontal(|ui| {
        let face = if editor.emoji.is_empty() {
            crate::widgets::emoji_button(ui, look, tr("Add an emoji"), false)
        } else {
            ui.add(
                egui::Button::new(RichText::new(&editor.emoji).size(18.0))
                    .frame(false)
                    .min_size(vec2(28.0, 28.0)),
            )
        };
        egui::Popup::menu(&face).show(|ui| {
            if let Some(emoji) = crate::emoji::picker(ui, look) {
                editor.emoji = emoji;
                ui.close();
            }
        });
        let clear = !editor.text.is_empty() || !editor.emoji.is_empty();
        let room = ui.available_width() - if clear { 36.0 } else { 0.0 };
        line(ui, look, &mut editor.text, tr("What are you up to?"), room);
        if clear && ent::icon_button(ui, look, "close", tr("Clear the status"), false).clicked() {
            editor.text.clear();
            editor.emoji.clear();
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.checkbox(&mut editor.busy, tr("Do not disturb"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            egui::ComboBox::from_id_salt("status-clear")
                .selected_text(editor.clear.label(editor.kept))
                .width(130.0)
                .show_ui(ui, |ui| {
                    if editor.kept.is_some() {
                        let label = Clear::Kept.label(editor.kept);
                        ui.selectable_value(&mut editor.clear, Clear::Kept, label);
                    }
                    for choice in Clear::CHOICES {
                        ui.selectable_value(&mut editor.clear, choice, choice.label(None));
                    }
                });
            ui.label(
                RichText::new(tr("Clear after"))
                    .size(font_size::SMALL)
                    .color(color(p.text_secondary)),
            );
        });
    });
    ui.add_space(2.0);
    ui.label(
        RichText::new(tr(
            "Your profile and status are seen by the people in your workspaces and stored by the server. They are not end-to-end encrypted.",
        ))
        .size(font_size::CAPTION)
        .color(color(p.text_tertiary)),
    );

    ui.add_space(14.0);
    let mut close = false;
    let ready = editor.loaded && !editor.pending && editor.valid();
    ui.allocate_ui_with_layout(
        vec2(width, 32.0),
        Layout::right_to_left(Align::Center),
        |ui| {
            if cr::primary_button(ui, look, tr("Save"), ready).clicked() && ready {
                editor.pending = true;
                actions.push(Action::UpdateProfile(
                    UpdateProfileRequest {
                        display_name: editor.name.trim().to_string(),
                        title: Some(editor.title.trim().to_string()),
                        bio: Some(editor.bio.trim().to_string()),
                        color: Some(editor.color),
                    },
                    editor.status(),
                ));
            }
            close = cr::secondary_button(ui, look, tr("Cancel"), true).clicked();
        },
    );
    close
}

// --- Preparing a picture -------------------------------------------------------------------------

/// Turn an image file into what the server takes: cut to shape around its middle, shrunk, and
/// written again as a JPEG, which leaves behind whatever the camera noted in the file (the place,
/// the time, the device).
pub fn prepare(bytes: &[u8], which: Picture) -> Result<Vec<u8>, String> {
    let image = crate::preview::decode(bytes)?;
    let (w, h, max) = match which {
        Picture::Avatar => (
            limits::AVATAR_MAX_SIDE,
            limits::AVATAR_MAX_SIDE,
            limits::AVATAR_MAX_BYTES,
        ),
        Picture::Banner => (
            limits::BANNER_MAX_WIDTH,
            limits::BANNER_MAX_WIDTH / BANNER_SHAPE,
            limits::BANNER_MAX_BYTES,
        ),
    };
    // The largest piece of that shape the picture holds; a small one is not blown up.
    let scale =
        (f64::from(image.width()) / f64::from(w)).min(f64::from(image.height()) / f64::from(h));
    let cut = |side: u32| ((f64::from(side) * scale) as u32).max(1);
    let (cw, ch) = (cut(w), cut(h));
    let piece = image.crop_imm(
        image.width().saturating_sub(cw) / 2,
        image.height().saturating_sub(ch) / 2,
        cw,
        ch,
    );
    let piece = if cw > w {
        piece.resize_exact(w, h, image::imageops::FilterType::Triangle)
    } else {
        piece
    };
    // JPEG has no transparency: what was see-through becomes white, not black.
    let rgba = piece.to_rgba8();
    let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
    for (to, from) in rgb.pixels_mut().zip(rgba.pixels()) {
        let a = u32::from(from.0[3]);
        for (t, f) in to.0.iter_mut().zip(from.0) {
            *t = ((u32::from(f) * a + 255 * (255 - a)) / 255) as u8;
        }
    }
    for quality in [90, 80, 68, 50, 30] {
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
            .encode_image(&rgb)
            .map_err(|e| e.to_string())?;
        if out.len() <= max {
            return Ok(out);
        }
    }
    Err("the picture does not fit".to_string())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    fn png(width: u32, height: u32, noisy: bool, alpha: u8) -> Vec<u8> {
        let mut n = 7u32;
        let image = image::RgbaImage::from_fn(width, height, |x, y| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if noisy {
                image::Rgba([(n >> 24) as u8, (n >> 16) as u8, (n >> 8) as u8, alpha])
            } else {
                image::Rgba([(x % 256) as u8, (y % 256) as u8, 90, alpha])
            }
        });
        let mut out = std::io::Cursor::new(Vec::new());
        image.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn a_picture_is_cut_to_shape_and_fits_what_the_server_takes() {
        for (w, h) in [(3000, 1200), (900, 2400), (600, 600)] {
            for noisy in [false, true] {
                let file = png(w, h, noisy, 255);
                let avatar = prepare(&file, Picture::Avatar).unwrap();
                assert!(avatar.len() <= limits::AVATAR_MAX_BYTES);
                let shown = image::load_from_memory(&avatar).unwrap();
                assert_eq!((shown.width(), shown.height()), (512, 512));

                let banner = prepare(&file, Picture::Banner).unwrap();
                assert!(banner.len() <= limits::BANNER_MAX_BYTES);
                let shown = image::load_from_memory(&banner).unwrap();
                assert!(shown.width() <= limits::BANNER_MAX_WIDTH);
                assert!(shown.height() <= limits::BANNER_MAX_HEIGHT);
                assert!((shown.width() as i64 - shown.height() as i64 * 3).abs() <= 3);
            }
        }
    }

    #[test]
    fn a_small_picture_is_not_blown_up_and_a_see_through_one_turns_white() {
        let small = prepare(&png(40, 60, false, 255), Picture::Avatar).unwrap();
        let shown = image::load_from_memory(&small).unwrap();
        assert_eq!((shown.width(), shown.height()), (40, 40));
        let clear = prepare(&png(64, 64, false, 0), Picture::Avatar).unwrap();
        let shown = image::load_from_memory(&clear).unwrap().to_rgb8();
        assert!(shown.pixels().all(|p| p.0.iter().all(|c| *c > 250)));
        assert!(prepare(b"not a picture", Picture::Avatar).is_err());
        assert!(prepare(&png(1, 1, false, 255), Picture::Banner).is_ok());
    }

    #[test]
    fn a_picture_fills_its_place_without_stretching() {
        let place = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 100.0));
        let uv = cover(vec2(300.0, 300.0), place);
        assert!((uv.width() - 1.0).abs() < 1e-4);
        assert!((uv.height() - 1.0 / 3.0).abs() < 1e-4);
        let uv = cover(vec2(600.0, 100.0), place);
        assert!((uv.width() - 0.5).abs() < 1e-4);
        assert!((uv.height() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_status_that_ended_is_not_shown_and_an_empty_one_is_cleared() {
        let mut user = User::new(UserId(1), "ana", "Ana");
        assert_eq!(status_line(&user), None);
        user.status = Some(UserStatus {
            emoji: "🌴".into(),
            text: "Away".into(),
            until: Some(now() - 1),
            busy: true,
        });
        assert_eq!(status_line(&user), None);
        assert!(!busy(&user));
        if let Some(status) = &mut user.status {
            status.until = None;
        }
        assert_eq!(status_line(&user).as_deref(), Some("🌴 Away"));
        assert!(busy(&user));

        let mut editor = Editor::new(&user, None);
        assert!(!editor.loaded, "the bio has not come yet");
        assert_eq!(editor.status(), user.status);
        editor.text.clear();
        editor.emoji.clear();
        editor.busy = false;
        assert_eq!(editor.status(), None);
    }
}
