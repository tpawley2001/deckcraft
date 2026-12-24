//! Headless screenshots of the whole window, for looking at the chrome without a display.
//!
//! ```sh
//! cargo run -p deckcraft-ui-egui --example ui_shot -- OUT_DIR [PREFIX]
//! ```
//!
//! Writes `PREFIX-start.png` (the start page), `PREFIX-edit.png` (the sample deck in Normal view),
//! `PREFIX-pirate-theme.png` and `PREFIX-midnight-theme.png` (the sample deck in Broadside's two
//! pirate themes), `PREFIX-dark.png` (Midnight Sea, the dark chrome), `PREFIX-dark-start.png`, and
//! `PREFIX-view.png` (the View tab) and `PREFIX-about.png` (the About box). PREFIX defaults to
//! `broadside`; `UI_SHOT_COLOR_THEME=<id>` draws them in one of the suite's colour themes. Nothing touches the user's
//! settings or the network; the GPU (or a software adapter) renders through wgpu.

use deckcraft_engine::Session;
use std::sync::Arc;

use deckcraft_ui_egui::{Platform, SlideApp};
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
        ("view", |app| {
            sample(app);
            run(app, "view.tab", json!({"tab": "View"}));
        }),
        ("dark-start", |app| run(app, "view.dark", json!({"on": true}))),
        ("about", |app| run(app, "app.about", json!({}))),
    ]
}

/// The window as the desktop app builds it, with settings in memory and no file service.
fn platform() -> Platform {
    let host = craft::host::Host::builder(craft::host::AppInfo {
        id: "deckcraft",
        name: deckcraft_ui_egui::flavor::app_name(),
        version: deckcraft_ui_egui::flavor::version(),
    })
    .files(Arc::new(craft::host::ScriptedFiles::new()))
    .build();
    let clipboard = craft::platform::clipboard::Clipboard::new(craft::platform::clipboard::MemoryClipboard::default());
    Platform {
        install: craft::ui::runtime::InstallSpec::new(Default::default(), Arc::new(craft::window::system::SystemWindows))
            .app_id("deckcraft")
            .clipboard(clipboard),
        host,
        settings: craft::settings::Location::Memory,
        intake: None,
        audio_out: None,
        control: None,
        frame: craft::window::policy::Frame::Native,
        at_exit: None,
    }
}

/// The window as the desktop app runs it: input hook, logic, then the whole window.
struct Shot(SlideApp);

impl eframe::App for Shot {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.0.raw_input_hook(ctx, raw);
    }
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.0.logic(ctx);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.ui(ui);
    }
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
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1440.0, 900.0))
            .with_pixels_per_point(1.0)
            .with_step_dt(1.0 / 30.0)
            .wgpu()
            .build_eframe(move |cc| {
                let mut app = SlideApp::new(&cc.egui_ctx, platform()).unwrap_or_else(|e| panic!("window: {e}"));
                app.session = Session::new();
                setup(&mut app);
                if let Ok(theme) = std::env::var("UI_SHOT_COLOR_THEME") {
                    run(&mut app, "view.colorTheme", json!({"theme": theme}));
                }
                Shot(app)
            });
        // Thumbnails and slide pictures arrive over a few frames.
        h.run_steps(40);
        let image = h.render()?;
        let out = dir.join(format!("{prefix}-{name}.png"));
        image.save(&out)?;
        println!("wrote {}", out.display());
    }
    Ok(())
}
