use eframe::egui::{self, Color32, RichText, TopBottomPanel, SidePanel, CentralPanel};
use crate::models::{EnigmaBox, NavigationTab};
use crate::services::{AppPrefs, BoxStorage, OpenWebifClient};
use crate::i18n::Language;
use crate::ui::views::{
    BootlogoView, BoxManagerView, ChannelsView, ImageView, RecordingsView, RemoteView, SettingsSyncView, SupportView, TimersView,
};

pub struct EnigmaSuiteApp {
    pub boxes: Vec<EnigmaBox>,
    pub active_box_id: Option<String>,
    pub selected_tab: NavigationTab,
    pub language: Language,
    pub autostart_menu: bool,
    pub keep_menu_on_exit: bool,

    // Views
    pub box_manager_view: BoxManagerView,
    pub remote_view: RemoteView,
    pub channels_view: ChannelsView,
    pub recordings_view: RecordingsView,
    pub timers_view: TimersView,
    pub sync_view: SettingsSyncView,
    pub bootlogo_view: BootlogoView,
    pub image_view: ImageView,
    pub support_view: SupportView,
}

impl Default for EnigmaSuiteApp {
    fn default() -> Self {
        let boxes = BoxStorage::load_boxes();
        let prefs = BoxStorage::load_prefs();
        let language = Language::from_code(&prefs.language);

        let active_box_id = if let Some(id) = prefs.active_box_id {
            if boxes.iter().any(|b| b.id == id) {
                Some(id)
            } else {
                boxes.first().map(|b| b.id.clone())
            }
        } else {
            boxes.first().map(|b| b.id.clone())
        };

        // Autostart EnigmaMenu in the background if configured
        if prefs.autostart_menu {
            Self::launch_menu_app();
        }

        let mut app = Self {
            boxes,
            active_box_id,
            selected_tab: prefs.selected_tab,
            language,
            autostart_menu: prefs.autostart_menu,
            keep_menu_on_exit: prefs.keep_menu_on_exit,
            box_manager_view: BoxManagerView::default(),
            remote_view: RemoteView::default(),
            channels_view: ChannelsView::default(),
            recordings_view: RecordingsView::default(),
            timers_view: TimersView::default(),
            sync_view: SettingsSyncView::default(),
            bootlogo_view: BootlogoView::default(),
            image_view: ImageView::default(),
            support_view: SupportView::default(),
        };

        // Query active box on startup if distro or model is missing
        if let Some(b) = app.active_box_mut() {
            if b.distro.is_none() || b.model.is_none() {
                let _ = OpenWebifClient::test_connection(b);
                BoxStorage::save_boxes(&app.boxes);
            }
        }

        app
    }
}

impl EnigmaSuiteApp {
    pub fn active_box(&self) -> Option<&EnigmaBox> {
        let id = self.active_box_id.as_ref()?;
        self.boxes.iter().find(|b| &b.id == id)
    }

    pub fn active_box_mut(&mut self) -> Option<&mut EnigmaBox> {
        let id = self.active_box_id.as_ref()?;
        self.boxes.iter_mut().find(|b| &b.id == id)
    }

    pub fn refresh_active_box(&mut self) {
        if let Some(b) = self.active_box_mut() {
            let _ = OpenWebifClient::test_connection(b);
        }
        BoxStorage::save_boxes(&self.boxes);
    }

    pub fn save_current_prefs(&self) {
        let prefs = AppPrefs {
            active_box_id: self.active_box_id.clone(),
            selected_tab: self.selected_tab,
            language: self.language.code().to_string(),
            autostart_menu: self.autostart_menu,
            keep_menu_on_exit: self.keep_menu_on_exit,
        };
        BoxStorage::save_prefs(&prefs);
    }

    pub fn launch_menu_app() {
        #[cfg(target_os = "macos")]
        {
            let candidate1 = std::path::PathBuf::from("/Applications/EnigmaMenu.app");
            if candidate1.exists() {
                let _ = std::process::Command::new("open")
                    .arg("-g")
                    .arg("/Applications/EnigmaMenu.app")
                    .spawn();
                return;
            }

            if let Ok(exe) = std::env::current_exe() {
                let candidate2 = exe.parent().map(|p| p.join("enigma_tray"));
                if let Some(c) = candidate2.filter(|p| p.exists()) {
                    let _ = std::process::Command::new(c).spawn();
                    return;
                }
                let candidate3 = exe.parent().map(|p| p.join("EnigmaMenu.app"));
                if let Some(c) = candidate3.filter(|p| p.exists()) {
                    let _ = std::process::Command::new("open")
                        .arg("-g")
                        .arg(c)
                        .spawn();
                    return;
                }
            }
        }

        #[cfg(target_os = "windows")]
        {
            if let Ok(exe) = std::env::current_exe() {
                let candidate1 = exe.parent().map(|p| p.join("EnigmaTray.exe"));
                let candidate2 = exe.parent().map(|p| p.join("enigma_tray.exe"));
                if let Some(c) = candidate1.filter(|p| p.exists()) {
                    let _ = std::process::Command::new(c).spawn();
                    return;
                } else if let Some(c) = candidate2.filter(|p| p.exists()) {
                    let _ = std::process::Command::new(c).spawn();
                    return;
                }
            }
            let _ = std::process::Command::new("EnigmaTray.exe").spawn();
        }

        #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
        {
            let _ = std::process::Command::new("enigma_tray").spawn();
        }
    }

    pub fn terminate_menu_app() {
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("killall")
                .arg("enigma_tray")
                .output();
        }
        #[cfg(target_os = "windows")]
        {
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/IM", "EnigmaTray.exe"])
                .output();
        }
        #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
        {
            let _ = std::process::Command::new("killall")
                .arg("enigma_tray")
                .output();
        }
    }
}

impl eframe::App for EnigmaSuiteApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Enforce consistent modern light theme
        ctx.set_visuals(egui::Visuals::light());
        crate::ui::configure_fonts(ctx);

        // Top Bar
        TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading(RichText::new("EnigmaSuite").color(Color32::from_rgb(59, 130, 246)).strong());
                ui.label(RichText::new("v2.0").small().color(Color32::GRAY));

                ui.separator();

                // Active Box Selector
                ui.label(self.language.active_box_label());
                let current_name = self.active_box().map(|b| b.name.as_str()).unwrap_or("Ei valittu");
                let is_online = self.active_box().map(|b| b.is_online).unwrap_or(false);

                let dot = if is_online { "•" } else { "–" };
                let combo_label = format!("{} {}", dot, current_name);

                let mut changed_box = None;
                egui::ComboBox::from_id_salt("top_active_box_combo").selected_text(combo_label).show_ui(ui, |ui| {
                    for b in &self.boxes {
                        let dot = if b.is_online { "•" } else { "–" };
                        let label = format!("{} {}", dot, b.name);
                        let is_sel = self.active_box_id.as_deref() == Some(&b.id);
                        if ui.selectable_label(is_sel, label).clicked() {
                            changed_box = Some(b.id.clone());
                        }
                    }
                });

                if let Some(new_id) = changed_box {
                    self.active_box_id = Some(new_id);
                    self.save_current_prefs();
                    self.refresh_active_box();
                }

                if ui.button("🔄").on_hover_text(self.language.refresh_btn()).clicked() {
                    self.refresh_active_box();
                }

                // Quick Power actions
                if let Some(b) = self.active_box() {
                    if ui.button("⚡ Standby").on_hover_text("Vaihda valmiustilaa (Standby)").clicked() {
                        let _ = OpenWebifClient::set_powerstate(b, 0);
                    }
                }

                // Launch / Open companion EnigmaMenu
                if ui.button("📺 EnigmaMenu").on_hover_text("Käynnistä tai avaa EnigmaMenu-menupalkkisovellus").clicked() {
                    Self::launch_menu_app();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Language switcher
                    if ui.selectable_label(self.language == Language::English, "EN").on_hover_text("English").clicked() {
                        self.language = Language::English;
                        self.save_current_prefs();
                    }
                    if ui.selectable_label(self.language == Language::Finnish, "FI").on_hover_text("Suomi").clicked() {
                        self.language = Language::Finnish;
                        self.save_current_prefs();
                    }
                });
            });
            ui.add_space(4.0);
        });

        // Left Navigation Sidebar
        SidePanel::left("left_nav_panel").min_width(205.0).max_width(230.0).show(ctx, |ui| {
            ui.add_space(8.0);
            let tabs = [
                NavigationTab::BoxManager,
                NavigationTab::Channels,
                NavigationTab::Recordings,
                NavigationTab::Timers,
                NavigationTab::Remote,
                NavigationTab::SettingsSync,
                NavigationTab::Bootlogo,
                NavigationTab::ImageManager,
                NavigationTab::Support,
            ];

            for tab in tabs {
                let is_sel = self.selected_tab == tab;
                let text = format!("{}  {}", tab.icon(), self.language.tab_title(tab));

                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 35.0),
                    egui::Sense::click(),
                );

                let is_hovered = response.hovered();
                let bg_color = if is_sel {
                    Color32::from_rgb(37, 99, 235) // Modern accent blue
                } else if is_hovered {
                    Color32::from_rgb(220, 230, 245) // Subtle light blue highlight on hover
                } else {
                    Color32::TRANSPARENT
                };

                ui.painter().rect_filled(rect, 5.0, bg_color);

                let text_color = if is_sel {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(15, 23, 42) // Solid, crisp, sharp dark black text
                };

                // Explicit left-aligned text with 14px margin
                let text_pos = egui::pos2(rect.min.x + 14.0, rect.center().y);
                ui.painter().text(
                    text_pos,
                    egui::Align2::LEFT_CENTER,
                    &text,
                    egui::FontId::proportional(13.5),
                    text_color,
                );

                if response.clicked() {
                    self.selected_tab = tab;
                    self.save_current_prefs();
                }
                ui.add_space(3.0);
            }
        });

        // Main Content Area
        CentralPanel::default().show(ctx, |ui| {
            let active_box = self.active_box().cloned();
            match self.selected_tab {
                NavigationTab::BoxManager => {
                    self.box_manager_view.render(ui, &mut self.boxes, &mut self.active_box_id, self.language);
                }
                NavigationTab::Remote => {
                    self.remote_view.render(ui, active_box.as_ref(), self.language);
                }
                NavigationTab::Channels => {
                    self.channels_view.render(ui, active_box.as_ref(), self.language);
                }
                NavigationTab::Recordings => {
                    self.recordings_view.render(ui, active_box.as_ref(), self.language);
                }
                NavigationTab::Timers | NavigationTab::TimersAndMovies => {
                    self.timers_view.render(ui, active_box.as_ref(), self.language);
                }
                NavigationTab::SettingsSync => {
                    self.sync_view.render(ui, &self.boxes, self.language);
                }
                NavigationTab::Bootlogo => {
                    if self.bootlogo_view.render(ui, active_box.as_ref(), self.language) {
                        self.refresh_active_box();
                    }
                }
                NavigationTab::ImageManager => {
                    self.image_view.render(ui, active_box.as_ref(), self.language);
                }
                NavigationTab::Support => {
                    if self.support_view.render(
                        ui,
                        active_box.as_ref(),
                        self.language,
                        &mut self.autostart_menu,
                        &mut self.keep_menu_on_exit,
                    ) {
                        self.save_current_prefs();
                    }
                }
            }
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if !self.keep_menu_on_exit {
            Self::terminate_menu_app();
        }
    }
}
