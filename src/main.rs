#![windows_subsystem = "windows"]

mod iso_engine;
mod models;
mod script_gen;
mod ui;
mod updater;

use iso_engine::MountTracker;
use std::sync::{Arc, Mutex};
use ui::PlumaIsoApp;

fn load_viewport_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/plumaiso.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let tracker = Arc::new(Mutex::new(MountTracker::default()));
    let tracker_cleanup = Arc::clone(&tracker);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("PlumaISO v1.0")
        .with_inner_size([1120.0, 760.0])
        .with_min_inner_size([980.0, 660.0]);

    if let Some(icon) = load_viewport_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let res = eframe::run_native(
        "PlumaISO",
        options,
        Box::new(move |cc| Ok(Box::new(PlumaIsoApp::new(cc, Arc::clone(&tracker))))),
    );

    // Garante desmontagem limpa de qualquer ISO/WIM ao encerrar o processo
    if let Ok(mut guard) = tracker_cleanup.lock() {
        guard.dismount_all();
    }

    res
}
