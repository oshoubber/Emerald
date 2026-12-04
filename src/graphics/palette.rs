//! Analogous colors derived in OKLCH from the Emerald mark (hue 166.8°).
//! UI colors only. Device RGB commands and swatches are independent.
use egui::Color32;

pub const fn c(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

pub const BG: Color32 = c(0x020403);
pub const WHITE: Color32 = c(0xeef6fa);
pub const MUTED: Color32 = c(0xa7c3c3);
pub const LINE: Color32 = c(0x303d46);
pub const ORANGE: Color32 = c(0xffc585);
pub const ERROR_RED: Color32 = c(0xff8991);
pub const ACC: Color32 = c(0x5cffc8);
pub const MINT: Color32 = c(0xc5ffe7);
pub const JADE: Color32 = c(0x53ee94);
pub const TEAL: Color32 = c(0x2ccdc7);
pub const ICE: Color32 = c(0x8be8fc);
pub const SKY: Color32 = c(0x9bcdff);
pub const PINE: Color32 = c(0x1a3f35);

#[test]
fn text_colors_remain_legible_on_solid_dark_surfaces() {
    fn luminance(color: Color32) -> f32 {
        let linear = egui::Rgba::from(color);
        linear.r() * 0.2126 + linear.g() * 0.7152 + linear.b() * 0.0722
    }
    for surface in [BG, PINE] {
        for text in [WHITE, MUTED, MINT, JADE, ACC, ICE, SKY, ORANGE, ERROR_RED] {
            let contrast = (luminance(text) + 0.05) / (luminance(surface) + 0.05);
            assert!(contrast >= 4.5, "{text:?} on {surface:?}: {contrast}");
        }
    }
}
