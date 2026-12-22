// SPDX-License-Identifier: MIT OR Apache-2.0
//! Voice messages on screen: the bar that takes the composer's place while one is recorded, and
//! the player inside a message.

use agora_core::content::{human_duration, Attachment, Voice};
use egui::{
    pos2, vec2, Align, CornerRadius, Id, Layout, Margin, Rect, Response, RichText, Sense, Stroke,
    Ui,
};
use nodalia_theme::creator::{self as cr, Look};
use nodalia_theme::font_size;
use nodalia_theme::for_egui::color;
use nodalia_theme::icons;

use crate::app::{Action, Main};
use crate::i18n::tr;
use crate::voice::{Recorder, BARS, MAX_SAMPLES};
use crate::widgets::icon_button;

/// Vertical bars of `levels` (0 to 255) across `rect`, those before `played` in `on`.
fn bars(ui: &Ui, rect: Rect, levels: &[u8], played: f32, on: egui::Color32, off: egui::Color32) {
    let count = levels.len().max(1);
    let pitch = rect.width() / count as f32;
    let width = (pitch * 0.55).clamp(1.5, 4.0);
    for (i, level) in levels.iter().enumerate() {
        let x = rect.left() + pitch * (i as f32 + 0.5);
        let height = (rect.height() * f32::from(*level) / 255.0).max(width);
        let bar = Rect::from_center_size(pos2(x, rect.center().y), vec2(width, height));
        let ink = if (i as f32 + 0.5) / count as f32 <= played {
            on
        } else {
            off
        };
        ui.painter()
            .rect_filled(bar, CornerRadius::same((width / 2.0).ceil() as u8), ink);
    }
}

/// NDL's bold pause closes up at these sizes and reads as a stop, so its two bars are drawn here.
const PAUSE: &str = "voice-pause";

fn pause(ui: &Ui, at: egui::Pos2, height: f32, ink: egui::Color32) {
    let width = (height * 0.28).round();
    for side in [-1.0, 1.0] {
        let bar = Rect::from_center_size(at + vec2(side * height * 0.29, 0.0), vec2(width, height));
        ui.painter().rect_filled(bar, CornerRadius::same(1), ink);
    }
}

/// A filled round button with an icon.
fn round_button(ui: &mut Ui, look: &Look, name: &str, label: &str, size: f32) -> Response {
    let p = &look.palette;
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let fill = if response.hovered() {
        color(p.accent_default).gamma_multiply(0.88)
    } else {
        color(p.accent_default)
    };
    ui.painter().circle_filled(rect.center(), size / 2.0, fill);
    if response.has_focus() {
        ui.painter().circle_stroke(
            rect.center(),
            size / 2.0 + 2.0,
            Stroke::new(2.0, color(p.border_focus)),
        );
    }
    if name == PAUSE {
        pause(ui, rect.center(), size * 0.4, color(p.text_on_accent));
    } else if let Some(icon) = icons::get(name) {
        icons::paint(
            ui.painter(),
            rect.shrink(size * 0.27),
            icon,
            icons::Style::bold(color(p.text_on_accent)),
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response
}

/// The player of a voice message. Its shape and length come with the message, so it is drawn
/// before the sound is fetched, which happens the first time it is played.
pub fn card(
    ui: &mut Ui,
    main: &Main,
    look: &Look,
    attachment: &Attachment,
    voice: &Voice,
    actions: &mut Vec<Action>,
) {
    let p = &look.palette;
    let player = main.player.as_ref().filter(|x| x.file == attachment.file);
    let playing = player.is_some_and(|x| x.playing());
    let loading = main
        .voice_loading
        .is_some_and(|(f, _)| f == attachment.file);
    let progress = player.map_or(0.0, |x| x.progress());
    ui.add_space(2.0);
    // Everything but the shape: the margins, the button, the time, the speed and their gaps. In
    // the thread panel there is no room to save from here; the message's menu does.
    let roomy = ui.available_width() > 330.0;
    let rest = if roomy { 216.0 } else { 176.0 };
    let shape = (ui.available_width() - rest).clamp(48.0, 224.0);
    egui::Frame::NONE
        .fill(color(p.surface_sunken))
        .stroke(Stroke::new(1.0, color(p.border_subtle)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.spacing_mut().interact_size.y = 20.0;
                let (name, label) = if playing {
                    (PAUSE, tr("Pause"))
                } else {
                    ("play", tr("Play"))
                };
                if loading {
                    let (rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                    ui.put(
                        rect,
                        egui::Spinner::new()
                            .size(22.0)
                            .color(color(p.accent_default)),
                    );
                } else if round_button(ui, look, name, label, 36.0).clicked() {
                    actions.push(Action::PlayVoice(attachment.clone(), None));
                }
                let (rect, response) =
                    ui.allocate_exact_size(vec2(shape, 32.0), Sense::click_and_drag());
                let flat = [40u8; BARS];
                let levels = if voice.waveform.is_empty() {
                    &flat[..]
                } else {
                    &voice.waveform
                };
                bars(
                    ui,
                    rect,
                    levels,
                    // Heard to the end, it is ready to be heard again.
                    if playing || progress < 1.0 && player.is_some() {
                        progress
                    } else {
                        -1.0
                    },
                    color(p.accent_default),
                    color(p.text_tertiary).gamma_multiply(0.7),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::slider(true, f64::from(progress), tr("Position"))
                });
                if response.clicked() || response.drag_stopped() {
                    if let Some(at) = response.interact_pointer_pos() {
                        let to = ((at.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                        actions.push(Action::PlayVoice(attachment.clone(), Some(to)));
                    }
                }
                let shown = match player {
                    Some(x) if x.playing() || progress > 0.0 && progress < 1.0 => x.position_ms(),
                    _ => voice.duration_ms,
                };
                fixed(ui, look, &human_duration(shown), 38.0);
                if player.is_some() {
                    let text = match main.voice_speed {
                        s if s > 1.9 => "2×",
                        s if s > 1.1 => "1.5×",
                        _ => "1×",
                    };
                    let button = ui.add(
                        egui::Button::new(
                            RichText::new(text)
                                .size(font_size::SMALL)
                                .strong()
                                .color(color(p.accent_text)),
                        )
                        .fill(color(p.accent_subtle))
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(10))
                        .min_size(vec2(42.0, 22.0)),
                    );
                    button.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Speed"))
                    });
                    if button.on_hover_text(tr("Speed")).clicked() {
                        actions.push(Action::VoiceSpeed);
                    }
                }
                if roomy && icon_button(ui, look, "save", tr("Save"), false).clicked() {
                    actions.push(Action::SaveFile(attachment.clone()));
                }
            });
        });
}

/// A time that does not push what follows it around as its digits change.
fn fixed(ui: &mut Ui, look: &Look, text: &str, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 20.0), Sense::hover());
    ui.painter().text(
        rect.left_center(),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(font_size::SMALL),
        color(look.palette.text_secondary),
    );
}

/// The composer while a voice message is being recorded.
pub fn recording(ui: &mut Ui, look: &Look, recorder: &Recorder, actions: &mut Vec<Action>) {
    let p = &look.palette;
    let paused = recorder.paused();
    cr::field_frame(look)
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(28.0);
                if icon_button(ui, look, "delete", tr("Discard"), false).clicked() {
                    actions.push(Action::DiscardRecording);
                }
                let (dot, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                // The light beats while it records and stays out while it is paused.
                let beat = if paused {
                    0.35
                } else {
                    let t = ui.input(|i| i.time);
                    0.6 + 0.4 * (t * std::f64::consts::PI).cos().abs() as f32
                };
                ui.painter().circle_filled(
                    dot.center(),
                    5.0,
                    color(p.status_danger_fg).gamma_multiply(beat),
                );
                let ms = recorder.duration_ms();
                fixed(ui, look, &human_duration(ms), 40.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, look, "send", tr("Send"), true).clicked()
                        || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
                    {
                        actions.push(Action::SendRecording);
                    }
                    let (name, label) = if paused {
                        ("microphone", tr("Go on recording"))
                    } else {
                        (PAUSE, tr("Pause"))
                    };
                    let full = ms * 16 >= MAX_SAMPLES as u64;
                    if !full {
                        let button = icon_button(ui, look, name, label, false);
                        if name == PAUSE {
                            pause(ui, button.rect.center(), 13.0, color(p.text_secondary));
                        }
                        if button.clicked() {
                            actions.push(Action::PauseRecording);
                        }
                    }
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                    let count = ((rect.width() / 5.0) as usize).max(1);
                    let mut levels = recorder.levels(count);
                    // New sound comes in at the right.
                    let mut line = vec![0u8; count.saturating_sub(levels.len())];
                    line.append(&mut levels);
                    let quiet = color(p.text_tertiary).gamma_multiply(0.5);
                    let ink = if paused {
                        color(p.text_tertiary)
                    } else {
                        color(p.accent_default)
                    };
                    let silent = line.iter().take_while(|l| **l == 0).count();
                    let start = silent as f32 / count as f32;
                    let split = rect.left() + rect.width() * start;
                    let (idle, sound) = line.split_at(silent);
                    let left = Rect::from_min_max(rect.min, pos2(split, rect.bottom()));
                    let right = Rect::from_min_max(pos2(split, rect.top()), rect.max);
                    if !idle.is_empty() {
                        bars(ui, left, idle, 0.0, quiet, quiet);
                    }
                    if !sound.is_empty() {
                        bars(ui, right, sound, 1.0, ink, ink);
                    }
                });
            });
        });
}

/// The memory slot of the composer of a conversation or a thread.
pub fn composer_id(channel: agora_core::ChannelId, thread: Option<agora_core::MessageId>) -> Id {
    Id::unique(("composer", channel.0, thread.map(|t| t.0)))
}
