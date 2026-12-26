//! Desktop entry point for `rnote-egui` using `eframe` + `wgpu`.

use ink_ui::RnoteApp;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Rnote (egui)")
            .with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };

    eframe::run_native(
        "rnote-egui",
        native_options,
        Box::new(|_cc| Ok(Box::new(RnoteApp::new()))),
    )
    .map_err(|err| anyhow::anyhow!("eframe error: {err}"))
}
