#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use tray_icon::{Icon, TrayIconBuilder};
use muda::{Menu, MenuItem, PredefinedMenuItem};
use enigma_suite::ui::EnigmaTrayApp;

fn load_tray_icon(png_bytes: &[u8]) -> Icon {
    if let Ok(img) = image::load_from_memory(png_bytes) {
        let resized = img.resize_exact(32, 32, image::imageops::FilterType::Lanczos3);
        let rgba = resized.to_rgba8();
        let (w, h) = rgba.dimensions();
        if let Ok(icon) = Icon::from_rgba(rgba.into_raw(), w, h) {
            return icon;
        }
    }
    // Fallback simple 32x32 cyan icon
    let mut raw = Vec::with_capacity(32 * 32 * 4);
    for _ in 0..(32 * 32) {
        raw.extend_from_slice(&[56, 189, 248, 255]);
    }
    Icon::from_rgba(raw, 32, 32).expect("Failed to create fallback tray icon")
}

fn main() -> eframe::Result<()> {
    env_logger::init();

    // 1. Load icon data
    let icon_bytes = include_bytes!("../../assets/icon.png");
    let tray_icon_data = load_tray_icon(icon_bytes);
    let app_icon_data = eframe::icon_data::from_png_bytes(icon_bytes).ok();

    // 2. Build tray context menu
    let tray_menu = Menu::new();
    let item_show = MenuItem::new("Avaa EnigmaMenu", true, None);
    let item_power = MenuItem::new("Valmiustila / Herätä", true, None);
    let item_launch = MenuItem::new("Avaa EnigmaSuite Desktop", true, None);
    let item_sep = PredefinedMenuItem::separator();
    let item_quit = MenuItem::new("Sulje", true, None);

    let _ = tray_menu.append(&item_show);
    let _ = tray_menu.append(&item_power);
    let _ = tray_menu.append(&item_launch);
    let _ = tray_menu.append(&item_sep);
    let _ = tray_menu.append(&item_quit);

    let show_id = item_show.id().clone();
    let power_id = item_power.id().clone();
    let launch_id = item_launch.id().clone();
    let quit_id = item_quit.id().clone();

    // 3. Build TrayIcon
    let _tray_icon = TrayIconBuilder::new()
        .with_tooltip("EnigmaSuite Menu & EPG")
        .with_icon(tray_icon_data)
        .with_menu(Box::new(tray_menu))
        .build()
        .expect("Failed to build TrayIcon");

    // 4. Viewport options for sleek popover window
    #[cfg(target_os = "macos")]
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("EnigmaMenu")
        .with_inner_size([440.0, 620.0])
        .with_min_inner_size([380.0, 480.0])
        .with_decorations(true)
        .with_title_shown(false)
        .with_titlebar_buttons_shown(false)
        .with_titlebar_shown(false)
        .with_fullsize_content_view(true)
        .with_transparent(true)
        .with_always_on_top();

    #[cfg(not(target_os = "macos"))]
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("EnigmaMenu")
        .with_inner_size([440.0, 620.0])
        .with_min_inner_size([380.0, 480.0])
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top();

    if let Some(icon) = app_icon_data {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "EnigmaMenu",
        native_options,
        Box::new(move |cc| {
            enigma_suite::ui::configure_fonts(&cc.egui_ctx);
            Ok(Box::new(EnigmaTrayApp::new(cc, show_id, power_id, launch_id, quit_id)))
        }),
    )
}
