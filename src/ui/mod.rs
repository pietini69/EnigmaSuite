pub mod app;
pub mod tray_popover;
pub mod views;

pub use app::EnigmaSuiteApp;
pub use tray_popover::EnigmaTrayApp;

/// Configures egui font definitions to ensure all arrow glyphs (▲, ▼, ◀, ▶)
/// and symbols are available in the proportional font family via Hack-Regular fallback.
pub fn configure_fonts(ctx: &eframe::egui::Context) {
    let mut fonts = eframe::egui::FontDefinitions::default();
    if let Some(prop) = fonts.families.get_mut(&eframe::egui::FontFamily::Proportional) {
        if !prop.contains(&"Hack".to_owned()) {
            prop.push("Hack".to_owned());
        }
    }
    ctx.set_fonts(fonts);
}
