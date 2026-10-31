//! Writes Broadside's app icon (drawn in code by `deckcraft_ui_egui::brand_icon`) as PNGs at every
//! hicolor size plus 1024 px, and as SVG.
//!
//! ```sh
//! cargo run -p deckcraft-ui-egui --example app_icon -- assets/app-icon
//! ```

use deckcraft_ui_egui::brand_icon;
use egui::{Rect, pos2, vec2};

const ID: &str = deckcraft_engine::brand::APP_ID;

fn render(px: u32, out: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let side = px as f32;
    let mut h = egui_kittest::Harness::builder().with_size(vec2(side, side)).with_pixels_per_point(1.0).wgpu().build_ui(|ui| {
        brand_icon::paint(ui.painter(), Rect::from_min_size(pos2(0.0, 0.0), vec2(side, side)));
    });
    h.run();
    h.render()?.save(out)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "assets/app-icon".into()));
    for s in [16u32, 24, 32, 48, 64, 128, 256, 512] {
        let d = dir.join(format!("hicolor/{s}x{s}/apps"));
        std::fs::create_dir_all(&d)?;
        let out = d.join(format!("{ID}.png"));
        render(s, &out)?;
        println!("wrote {}", out.display());
    }
    render(1024, &dir.join("broadside-1024.png"))?;
    let svg_dir = dir.join("hicolor/scalable/apps");
    std::fs::create_dir_all(&svg_dir)?;
    std::fs::write(svg_dir.join(format!("{ID}.svg")), brand_icon::svg(256))?;
    println!("wrote 1024 px PNG and SVG");
    Ok(())
}
