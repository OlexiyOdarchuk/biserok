#![warn(clippy::unwrap_used, clippy::expect_used, clippy::clone_on_ref_ptr)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod brush;
mod completion;
mod connections;
mod diagnostics;
mod editor;
mod layout;
mod materials;
mod motif;
mod palette;
mod pattern;
mod png;
mod print;
mod project;
mod route;
mod rows;
#[cfg(any(test, all(windows, target_arch = "x86_64")))]
mod update;
use eframe::egui::{ColorImage, TextureOptions, ViewportBuilder};
fn main() -> eframe::Result {
    #[cfg(all(windows, target_arch = "x86_64"))]
    if update::windows::launch_cached() {
        return Ok(());
    }
    diagnostics::start();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/brand/biser-ok.png"))
        .map_err(|e| eframe::Error::AppCreation(Box::new(e)))?;
    let logo =
        ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(icon)
            .with_drag_and_drop(true)
            .with_inner_size([1140., 720.])
            .with_min_inner_size([760., 460.]),
        ..Default::default()
    };
    let restart = app::Restart::default();
    let requested = std::sync::Arc::clone(&restart);
    eframe::run_native(
        "БісерОК",
        options,
        Box::new(|cc| {
            app::setup(&cc.egui_ctx);
            #[cfg(all(windows, target_arch = "x86_64"))]
            let worker = Some(update::windows::start(cc.egui_ctx.clone()));
            #[cfg(not(all(windows, target_arch = "x86_64")))]
            let worker = None;
            let logo = cc
                .egui_ctx
                .load_texture("biser-ok", logo, TextureOptions::LINEAR);
            Ok(Box::new(app::Studio::with_window(logo, worker, requested)))
        }),
    )?;
    #[cfg(all(windows, target_arch = "x86_64"))]
    if restart.load(std::sync::atomic::Ordering::Acquire) && !update::windows::launch_cached() {
        rfd::MessageDialog::new()
            .set_title("БісерОК")
            .set_description("Оновлення не вдалося запустити. Відкрийте БісерОК знову.")
            .show();
    }
    Ok(())
}
