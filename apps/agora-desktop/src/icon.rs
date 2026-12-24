//! The official app icon: the face of Alexander Graham Bell, drawn
//! by Nodalia in nodalia-design (`packages/app-icon`).
//! It is the logo drawn in the app, at the size it is shown so it stays sharp. The window shows the
//! drawing the person picked in Preferences (`nodalia-app-icon`).

use egui::{ColorImage, TextureHandle, TextureOptions};

/// Whose face it is, for About.
pub const CREDIT: &str = "Icon: Alexander Graham Bell";

/// The icon at `points`, made once per size and kept in the context.
pub fn texture(ctx: &egui::Context, points: f32) -> TextureHandle {
    nodalia_app_icon::texture(
        ctx,
        &nodalia_app_icon::apps::AGORA,
        nodalia_app_icon::Style::Face,
        points,
    )
    .unwrap_or_else(|| {
        // A drawing that does not decode shows as a tile of the accent colour.
        let tile = ColorImage::new([1, 1], vec![egui::Color32::from_rgb(0x0F, 0x7C, 0x80)]);
        ctx.load_texture("agora-icon", tile, TextureOptions::LINEAR)
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_icon_is_drawn_at_the_size_it_is_shown() {
        let ctx = egui::Context::default();
        for points in [22.0, 96.0] {
            assert_eq!(super::texture(&ctx, points).size(), [points as usize; 2]);
        }
    }
}
