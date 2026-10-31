//! Headless screenshots of the whole window, for looking at the chrome without a display.
//!
//! ```sh
//! cargo run -p deckcraft-ui-egui --example ui_shot -- OUT_DIR [PREFIX]
//! ```
//!
//! Writes `PREFIX-start.png` (the start page), `PREFIX-edit.png` (the sample deck in Normal view),
//! `PREFIX-pirate-theme.png` and `PREFIX-midnight-theme.png` (the sample deck in Broadside's two
//! pirate themes), `PREFIX-dark.png` (Midnight Sea, the dark chrome), `PREFIX-dark-start.png`, and
//! `PREFIX-about.png` (the About box). PREFIX defaults to `broadside`. Nothing touches the user's
//! settings or the network; the GPU (or a software adapter) renders through wgpu.

use deckcraft_engine::Session;
use deckcraft_ui_egui::{Services, SlideApp};
use serde_json::json;

type Setup = fn(&mut SlideApp);

fn sample(app: &mut SlideApp) {
    if let Err(e) = deckcraft_engine::sample::open_sample(&mut app.session) {
        eprintln!("sample: {e}");
    }
}

fn run(app: &mut SlideApp, id: &str, params: serde_json::Value) {
    if let Err(e) = app.run(id, params) {
        eprintln!("{id}: {e}");
    }
}

fn scenes() -> Vec<(&'static str, Setup)> {
    vec![
        ("start", |_app| {}),
        ("edit", |app| sample(app)),
        ("pirate-theme", |app| {
            sample(app);
            run(app, "design.theme", json!({"name": "Treasure Map"}));
        }),
        ("midnight-theme", |app| {
            sample(app);
            run(app, "design.theme", json!({"name": "Midnight Voyage"}));
            run(app, "view.tab", json!({"tab": "Design"}));
        }),
        ("dark", |app| {
            sample(app);
            run(app, "view.dark", json!({"on": true}));
        }),
        ("dark-start", |app| run(app, "view.dark", json!({"on": true}))),
        ("about", |app| run(app, "app.about", json!({}))),
    ]
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().unwrap_or_else(|| ".".into()));
    let prefix = args.next().unwrap_or_else(|| "broadside".into());
    let only = args.next();
    std::fs::create_dir_all(&dir)?;
    for (name, setup) in scenes() {
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        let mut app = SlideApp::new(Session::new(), Services::default());
        setup(&mut app);
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1440.0, 900.0))
            .with_pixels_per_point(1.0)
            .with_step_dt(1.0 / 30.0)
            .wgpu()
            .build_ui_state(
                |ui, app: &mut SlideApp| {
                    app.logic(ui.ctx());
                    // The harness frames its UI with an 8 pt margin; the desktop app's root UI is
                    // the whole window, so draw there.
                    let whole = ui.ctx().content_rect();
                    let mut root = ui.new_child(egui::UiBuilder::new().max_rect(whole));
                    root.set_clip_rect(whole);
                    app.ui(&mut root);
                },
                app,
            );
        // Thumbnails and slide pictures arrive over a few frames.
        h.run_steps(40);
        let image = h.render()?;
        let out = dir.join(format!("{prefix}-{name}.png"));
        image.save(&out)?;
        println!("wrote {}", out.display());
    }
    Ok(())
}
