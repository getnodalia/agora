//! The window frame when Ágora draws its own (Linux, unless the person picked the system's) and
//! the inset on macOS. It is the Enterprise suite's (`nodalia_theme::enterprise::chrome`, shared
//! with Hito); this file gives the window controls their Spanish and English
//! labels, and puts Windows' own style of caption buttons in the bar ([`nodalia_caption`]).

use egui::{Rect, Ui};
use nodalia_theme::creator::Look;
use nodalia_theme::enterprise as ent;
use nodalia_theme::{window_controls, Mode, Palette};

pub use nodalia_theme::enterprise::chrome::{
    drag_area, drags_window, frame, resize_edges, NDL_CONTROLS_POSSIBLE,
};

use crate::i18n::tr;

/// Whether the app draws the frame on every run, with caption buttons in Windows' style.
pub const WINDOWS_CAPTION: bool = nodalia_caption::WANTED;

/// Whether the app draws the window's frame: always on Windows, and on Linux unless the person
/// picked the desktop's.
pub fn draws_frame(nodalia: bool) -> bool {
    WINDOWS_CAPTION || (NDL_CONTROLS_POSSIBLE && nodalia)
}

/// The app's top bar: `add` lays its content out in the room the window controls leave.
pub fn top_bar(
    ui: &mut Ui,
    look: &Look,
    mode: Mode,
    ndl: bool,
    bar: Rect,
    add: impl FnOnce(&mut Ui),
) {
    if WINDOWS_CAPTION {
        drag_area(ui, bar);
        controls(ui, bar, &look.palette, mode);
        let room = bar.with_max_x(bar.right() - nodalia_caption::WIDTH);
        ent::top_bar(ui, look, mode, false, room, labels(), add);
    } else {
        ent::top_bar(ui, look, mode, ndl, bar, labels(), add);
    }
}

/// Draw the window controls at the desktop's side of `row` and act on them.
pub fn controls(ui: &Ui, row: Rect, palette: &Palette, mode: Mode) {
    if WINDOWS_CAPTION {
        let labels = nodalia_caption::Labels {
            minimize: tr("Minimize"),
            maximize: tr("Maximize"),
            restore: tr("Restore"),
            close: tr("Close"),
        };
        if let Some(command) = nodalia_caption::show(ui, row, labels) {
            ui.ctx().send_viewport_cmd(command);
        }
        return;
    }
    ent::chrome::controls(ui, row, palette, mode, labels());
}

fn labels() -> window_controls::Labels<'static> {
    window_controls::Labels {
        minimize: tr("Minimize"),
        maximize: tr("Maximize"),
        restore: tr("Restore"),
        close: tr("Close"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_frame_is_a_choice_on_linux_only() {
        assert_eq!(draws_frame(true), !cfg!(target_os = "macos"));
        assert_eq!(draws_frame(false), cfg!(windows));
        assert_eq!(WINDOWS_CAPTION, cfg!(windows));
    }
}
