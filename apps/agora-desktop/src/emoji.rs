// SPDX-License-Identifier: MIT OR Apache-2.0
//! The emoji picker: a scrollable grid in groups, used by the composer and by reactions.

use egui::{vec2, RichText, Ui};
use nodalia_theme::creator::Look;
use nodalia_theme::font_size;
use nodalia_theme::for_egui::color;

use crate::i18n::tr;

/// Groups of emoji, by the English name of the group (translated when drawn).
pub const GROUPS: &[(&str, &[&str])] = &[
    (
        "Smileys",
        &[
            "😀", "😃", "😄", "😁", "😆", "😅", "😂", "🙂", "😉", "😊", "😇", "😍", "😘", "😋",
            "😎", "🤔", "😐", "😑", "😶", "🙄", "😏", "😣", "😥", "😮", "😴", "😌", "😛", "😜",
            "😒", "😓", "😔", "😕", "🙃", "😲", "😖", "😞", "😤", "😢", "😭", "😨", "😩", "😬",
            "😰", "😱", "😳", "😵", "😡", "😠", "😷", "🤒", "🤕",
        ],
    ),
    (
        "People",
        &[
            "👍", "👎", "👌", "✌", "👏", "🙌", "🙏", "💪", "👋", "🤝", "👀", "🧠", "👤", "👥",
            "🎅", "🙋", "🤷", "🤦", "💁", "🙇",
        ],
    ),
    (
        "Symbols",
        &[
            "❤", "💙", "💚", "💛", "💜", "💔", "💯", "✅", "❌", "⭐", "✨", "🔥", "⚡", "💡",
            "❓", "❗", "⚠", "➕", "➖", "➡", "⬆", "⬇", "🔴", "🟢", "🔵", "🟡",
        ],
    ),
    (
        "Objects",
        &[
            "🎉", "🎊", "🎁", "🏆", "🚀", "💻", "📱", "📷", "📞", "📧", "📝", "📌", "📎", "📅",
            "📈", "📉", "🔒", "🔑", "🔧", "🔍", "💰", "🕐", "☕", "🍕", "🍺", "🎵",
        ],
    ),
    (
        "Nature",
        &[
            "🌞", "🌙", "⛅", "☔", "❄", "🌈", "🌲", "🌸", "🍀", "🐶", "🐱", "🐻", "🦊", "🐢",
        ],
    ),
];

/// Draw the picker; returns the emoji that was clicked, if any.
pub fn picker(ui: &mut Ui, look: &Look) -> Option<String> {
    let mut picked: Option<String> = None;
    ui.set_width(334.0);
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("emoji-picker")
                .max_height(260.0)
                .show(ui, |ui| {
                    for (name, list) in GROUPS {
                        ui.label(
                            RichText::new(tr(name))
                                .size(font_size::SMALL)
                                .color(color(look.palette.text_secondary)),
                        );
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                            for emoji in *list {
                                // Framed only under the pointer, so each one answers a hover.
                                let button = egui::Button::new(
                                    RichText::new(*emoji)
                                        .family(egui::FontFamily::Name(
                                            nodalia_arco::EMOJI_NAME.into(),
                                        ))
                                        .size(18.0),
                                )
                                .frame_when_inactive(false)
                                .min_size(vec2(32.0, 32.0));
                                if ui.add(button).clicked() {
                                    picked = Some((*emoji).to_string());
                                }
                            }
                        });
                        ui.add_space(6.0);
                    }
                });
        });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_renders_color_and_keeps_math_as_text() {
        let ctx = egui::Context::default();
        let mut defs = egui::FontDefinitions::default();
        nodalia_arco::install!(egui, defs, UI);
        ctx.set_fonts(defs);
        let mut frame = ctx.run_pass(egui::RawInput::default(), |ctx| {
            ctx.fonts_mut(|fonts| {
                let picker = egui::FontFamily::Name(nodalia_arco::EMOJI_NAME.into());
                for emoji in ["🫰", "🙂‍↔️", "🙂‍↕️", "🤫", "🫢", "💅🏻", "❤️", "🇪🇸"]
                {
                    let id = egui::FontId::new(23.0, picker.clone());
                    let row = fonts.layout_no_wrap(emoji.to_owned(), id, egui::Color32::WHITE);
                    assert_eq!(
                        row.rows[0].glyphs.iter().filter(|g| g.is_color).count(),
                        1,
                        "{emoji}"
                    );
                }
                let id = egui::FontId::proportional(17.0);
                let math = fonts.layout_no_wrap("1+1=2 ∑∫Δ√∞".to_owned(), id, egui::Color32::WHITE);
                assert!(math.rows[0].glyphs.iter().all(|g| !g.is_color));
            });
        });
        frame.textures_delta.clear();
    }

    #[test]
    fn no_emoji_is_listed_twice_and_every_group_has_some() {
        let mut seen = std::collections::HashSet::new();
        for (name, list) in GROUPS {
            assert!(!list.is_empty(), "{name} is empty");
            for e in *list {
                assert!(seen.insert(*e), "{e} appears twice");
            }
        }
    }
}
