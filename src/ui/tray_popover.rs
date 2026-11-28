use std::collections::HashSet;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{DateTime, Local};
use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, ScrollArea, Stroke, Ui};

use crate::models::{Channel, CurrentPlaybackInfo, EnigmaBox, EpgEvent, TimerItem};
use crate::services::{BoxStorage, MediaPlayer, OpenWebifClient};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayTab {
    Epg,
    Channels,
    Timers,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpgDayFilter {
    All,
    Today,
    Tomorrow,
}

// Background worker commands
enum WorkerCmd {
    FetchPlayback(EnigmaBox),
    FetchChannels(EnigmaBox),
    FetchEpg(EnigmaBox, String), // s_ref
    FetchTimers(EnigmaBox),
    Zap(EnigmaBox, String),
    AddTimer(EnigmaBox, String, i64), // s_ref, event_id
    DeleteTimer(EnigmaBox, String, i64, i64),
    SetStandby(EnigmaBox, bool), // true=standby, false=wake
    SetVolume(EnigmaBox, u8),
    ToggleMute(EnigmaBox),
    SendKey(EnigmaBox, String),
}

// Background worker responses
enum WorkerMsg {
    PlaybackResult(Result<CurrentPlaybackInfo, String>),
    ChannelsResult(Result<Vec<Channel>, String>),
    EpgResult { s_ref: String, result: Result<Vec<EpgEvent>, String> },
    TimersResult(Result<Vec<TimerItem>, String>),
    TimerAdded { event_id: i64, result: Result<(), String> },
    ActionFinished(String),
}

pub struct EnigmaTrayApp {
    // Boxes
    pub boxes: Vec<EnigmaBox>,
    pub active_box_index: usize,

    // Navigation & State
    pub active_tab: TrayTab,
    pub is_visible: bool,
    pub is_pinned: bool,
    pub has_had_focus: bool,
    pub opened_at: Instant,
    pub last_focus_loss: Instant,
    pub status_message: Option<(String, Instant, bool)>, // (msg, time, is_error)

    // Data
    pub playback: Option<CurrentPlaybackInfo>,
    pub channels: Vec<Channel>,
    pub selected_channel_sref: String,
    pub selected_channel_name: String,
    pub epg_events: Vec<EpgEvent>,
    pub epg_search_query: String,
    pub epg_filter_day: EpgDayFilter,
    pub expanded_epg_id: Option<i64>,
    pub scheduled_event_ids: HashSet<i64>,
    pub timers: Vec<TimerItem>,

    // Threading
    cmd_sender: Sender<WorkerCmd>,
    msg_receiver: Receiver<WorkerMsg>,

    // Timers
    last_poll: Instant,
    last_tray_click: Instant,
    is_loading_epg: bool,
    is_loading_playback: bool,

    // Muda menu IDs
    pub show_id: muda::MenuId,
    pub power_id: muda::MenuId,
    pub launch_id: muda::MenuId,
    pub quit_id: muda::MenuId,
}

impl EnigmaTrayApp {
    pub fn new(
        _cc: &eframe::CreationContext<'_>,
        show_id: muda::MenuId,
        power_id: muda::MenuId,
        launch_id: muda::MenuId,
        quit_id: muda::MenuId,
    ) -> Self {
        let mut boxes = BoxStorage::load_boxes();
        // If 192.168.68.59 is not in the list, ensure it's available
        if !boxes.iter().any(|b| b.ip == "192.168.68.59") {
            boxes.insert(0, EnigmaBox::new("Vu+ Duo 4K SE", "192.168.68.59"));
        }

        let (cmd_tx, cmd_rx) = channel::<WorkerCmd>();
        let (msg_tx, msg_rx) = channel::<WorkerMsg>();

        // Spawn background worker thread
        thread::spawn(move || {
            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    WorkerCmd::FetchPlayback(b) => {
                        let res = OpenWebifClient::get_current_playback(&b);
                        let _ = msg_tx.send(WorkerMsg::PlaybackResult(res));
                    }
                    WorkerCmd::FetchChannels(b) => {
                        let res = match OpenWebifClient::fetch_bouquets(&b, false) {
                            Ok(bouquets) => {
                                let mut all_channels = Vec::new();
                                for bq in &bouquets {
                                    if let Ok(chans) = OpenWebifClient::fetch_channels_in_bouquet(&b, &bq.s_ref) {
                                        for c in chans {
                                            if !all_channels.iter().any(|existing: &Channel| existing.s_ref == c.s_ref) {
                                                all_channels.push(c);
                                            }
                                        }
                                    }
                                }
                                Ok(all_channels)
                            }
                            Err(e) => Err(e),
                        };
                        let _ = msg_tx.send(WorkerMsg::ChannelsResult(res));
                    }
                    WorkerCmd::FetchEpg(b, s_ref) => {
                        let res = OpenWebifClient::fetch_epg(&b, &s_ref);
                        let _ = msg_tx.send(WorkerMsg::EpgResult { s_ref, result: res });
                    }
                    WorkerCmd::FetchTimers(b) => {
                        let res = OpenWebifClient::fetch_timers(&b);
                        let _ = msg_tx.send(WorkerMsg::TimersResult(res));
                    }
                    WorkerCmd::Zap(b, s_ref) => {
                        let _ = OpenWebifClient::zap(&b, &s_ref);
                        thread::sleep(Duration::from_millis(300));
                        let res = OpenWebifClient::get_current_playback(&b);
                        let _ = msg_tx.send(WorkerMsg::PlaybackResult(res));
                        let _ = msg_tx.send(WorkerMsg::ActionFinished("Kanava vaihdettu!".to_string()));
                    }
                    WorkerCmd::AddTimer(b, s_ref, event_id) => {
                        let res = OpenWebifClient::add_timer_by_event_id(&b, &s_ref, event_id);
                        let _ = msg_tx.send(WorkerMsg::TimerAdded { event_id, result: res });
                    }
                    WorkerCmd::DeleteTimer(b, s_ref, begin, end) => {
                        let _ = OpenWebifClient::delete_timer(&b, &s_ref, begin, end);
                        let res = OpenWebifClient::fetch_timers(&b);
                        let _ = msg_tx.send(WorkerMsg::TimersResult(res));
                        let _ = msg_tx.send(WorkerMsg::ActionFinished("Ajastus poistettu".to_string()));
                    }
                    WorkerCmd::SetStandby(b, to_standby) => {
                        let newstate = if to_standby { 5 } else { 4 };
                        let _ = OpenWebifClient::set_powerstate(&b, newstate);
                        thread::sleep(Duration::from_millis(700));
                        let res = OpenWebifClient::get_current_playback(&b);
                        let _ = msg_tx.send(WorkerMsg::PlaybackResult(res));
                        let action_msg = if to_standby {
                            "💤 Boksi asetettu valmiustilaan".to_string()
                        } else {
                            "⚡ Boksi herätetty valmiustilasta".to_string()
                        };
                        let _ = msg_tx.send(WorkerMsg::ActionFinished(action_msg));
                    }
                    WorkerCmd::SetVolume(b, vol) => {
                        let _ = OpenWebifClient::set_volume(&b, vol);
                    }
                    WorkerCmd::ToggleMute(b) => {
                        let _ = OpenWebifClient::toggle_mute(&b);
                    }
                    WorkerCmd::SendKey(b, key) => {
                        let _ = OpenWebifClient::send_remote_key(&b, &key);
                    }
                }
            }
        });

        let mut app = Self {
            boxes,
            active_box_index: 0,
            active_tab: TrayTab::Epg,
            is_visible: true,
            is_pinned: false,
            has_had_focus: false,
            opened_at: Instant::now(),
            last_focus_loss: Instant::now() - Duration::from_secs(10),
            status_message: None,
            playback: None,
            channels: Vec::new(),
            selected_channel_sref: String::new(),
            selected_channel_name: String::new(),
            epg_events: Vec::new(),
            epg_search_query: String::new(),
            epg_filter_day: EpgDayFilter::All,
            expanded_epg_id: None,
            scheduled_event_ids: HashSet::new(),
            timers: Vec::new(),
            cmd_sender: cmd_tx,
            msg_receiver: msg_rx,
            last_poll: Instant::now() - Duration::from_secs(60),
            last_tray_click: Instant::now() - Duration::from_secs(10),
            is_loading_epg: false,
            is_loading_playback: false,
            show_id,
            power_id,
            launch_id,
            quit_id,
        };

        app.refresh_all();
        app
    }

    pub fn active_box(&self) -> Option<&EnigmaBox> {
        self.boxes.get(self.active_box_index)
    }

    pub fn set_status(&mut self, text: impl Into<String>, is_error: bool) {
        self.status_message = Some((text.into(), Instant::now(), is_error));
    }

    pub fn refresh_all(&mut self) {
        if let Some(b) = self.active_box().cloned() {
            self.is_loading_playback = true;
            let _ = self.cmd_sender.send(WorkerCmd::FetchPlayback(b.clone()));
            let _ = self.cmd_sender.send(WorkerCmd::FetchChannels(b.clone()));
            let _ = self.cmd_sender.send(WorkerCmd::FetchTimers(b));
            self.last_poll = Instant::now();
        }
    }

    pub fn refresh_epg(&mut self) {
        if let Some(b) = self.active_box().cloned() {
            if !self.selected_channel_sref.is_empty() {
                self.is_loading_epg = true;
                let _ = self.cmd_sender.send(WorkerCmd::FetchEpg(b, self.selected_channel_sref.clone()));
            }
        }
    }

    fn handle_incoming_messages(&mut self) {
        while let Ok(msg) = self.msg_receiver.try_recv() {
            match msg {
                WorkerMsg::PlaybackResult(res) => {
                    self.is_loading_playback = false;
                    match res {
                        Ok(pb) => {
                            if self.selected_channel_sref.is_empty() && !pb.service_ref.is_empty() {
                                self.selected_channel_sref = pb.service_ref.clone();
                                self.selected_channel_name = pb.channel_name.clone();
                                self.refresh_epg();
                            }
                            self.playback = Some(pb);
                        }
                        Err(e) => {
                            self.set_status(format!("Boksi ei vastaa: {}", e), true);
                        }
                    }
                }
                WorkerMsg::ChannelsResult(res) => {
                    if let Ok(chans) = res {
                        if self.selected_channel_sref.is_empty() && !chans.is_empty() {
                            self.selected_channel_sref = chans[0].s_ref.clone();
                            self.selected_channel_name = chans[0].name.clone();
                            self.refresh_epg();
                        }
                        self.channels = chans;
                    }
                }
                WorkerMsg::EpgResult { s_ref, result } => {
                    self.is_loading_epg = false;
                    if s_ref == self.selected_channel_sref {
                        match result {
                            Ok(evs) => {
                                self.epg_events = evs;
                            }
                            Err(e) => {
                                self.set_status(format!("EPG-virhe: {}", e), true);
                            }
                        }
                    }
                }
                WorkerMsg::TimersResult(res) => {
                    if let Ok(t) = res {
                        self.timers = t;
                    }
                }
                WorkerMsg::TimerAdded { event_id, result } => {
                    match result {
                        Ok(_) => {
                            self.scheduled_event_ids.insert(event_id);
                            self.set_status("✔ Tallennus ajastettu onnistuneesti!", false);
                            if let Some(b) = self.active_box().cloned() {
                                let _ = self.cmd_sender.send(WorkerCmd::FetchTimers(b));
                            }
                        }
                        Err(e) => {
                            self.set_status(format!("Ajastus epäonnistui: {}", e), true);
                        }
                    }
                }
                WorkerMsg::ActionFinished(msg) => {
                    self.set_status(msg, false);
                }
            }
        }
    }
}

impl eframe::App for EnigmaTrayApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Poll muda menu events (drain all)
        while let Ok(event) = muda::MenuEvent::receiver().try_recv() {
            if event.id == self.quit_id {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            } else if event.id == self.show_id {
                self.is_visible = true;
                self.has_had_focus = false;
                self.opened_at = Instant::now();
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            } else if event.id == self.power_id {
                if let Some(b) = self.active_box().cloned() {
                    let to_standby = !self.playback.as_ref().map(|p| p.is_standby).unwrap_or(false);
                    if let Some(ref mut p) = self.playback {
                        p.is_standby = to_standby;
                    }
                    let msg = if to_standby { "💤 Asetetaan valmiustilaan..." } else { "⚡ Herätetään boksi..." };
                    self.set_status(msg, false);
                    let _ = self.cmd_sender.send(WorkerCmd::SetStandby(b, to_standby));
                }
            } else if event.id == self.launch_id {
                Self::launch_desktop_app();
                self.set_status("🚀 Käynnistetään EnigmaSuite...", false);
            }
        }

        // Poll tray icon click events (drain ALL queued events so no leftover clicks fire on mouse move)
        let mut toggle_tray_visibility = false;
        while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
            if let tray_icon::TrayIconEvent::Click {
                button: tray_icon::MouseButton::Left,
                button_state: tray_icon::MouseButtonState::Up,
                ..
            } = event
            {
                if self.last_tray_click.elapsed() > Duration::from_millis(250) {
                    self.last_tray_click = Instant::now();
                    toggle_tray_visibility = true;
                }
            }
        }

        if toggle_tray_visibility {
            if self.last_focus_loss.elapsed() > Duration::from_millis(350) {
                self.is_visible = !self.is_visible;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(self.is_visible));
                if self.is_visible {
                    self.has_had_focus = false;
                    self.opened_at = Instant::now();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    self.refresh_all();
                }
            }
        }

        // Track focus & auto-hide when losing focus (clicking anywhere outside) if unpinned
        let is_currently_focused = ctx.input(|i| i.focused);
        if self.is_visible {
            if is_currently_focused {
                self.has_had_focus = true;
            }

            if !self.is_pinned {
                let lost_focus = self.has_had_focus && !is_currently_focused;
                let timed_out_unfocused = self.opened_at.elapsed() > Duration::from_millis(800) && !is_currently_focused;
                let escape_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape));

                if lost_focus || timed_out_unfocused || escape_pressed {
                    self.is_visible = false;
                    self.has_had_focus = false;
                    self.last_focus_loss = Instant::now();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
            }
        }

        // Handle async background worker responses
        self.handle_incoming_messages();

        // Auto-poll playback every 8 seconds when visible
        if self.is_visible && self.last_poll.elapsed() > Duration::from_secs(8) {
            if let Some(b) = self.active_box().cloned() {
                let _ = self.cmd_sender.send(WorkerCmd::FetchPlayback(b));
                self.last_poll = Instant::now();
            }
        }

        // Clean Modern Light Theme
        let mut visuals = egui::Visuals::light();
        visuals.panel_fill = Color32::from_rgb(248, 250, 252); // #F8FAFC
        visuals.window_fill = Color32::from_rgb(248, 250, 252);
        visuals.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225)); // #CBD5E1
        ctx.set_visuals(visuals);
        crate::ui::configure_fonts(ctx);

        ctx.request_repaint_after(Duration::from_millis(500));

        // Frameless Popover Layout
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::from_rgb(248, 250, 252)).inner_margin(Margin::same(12)))
            .show(ctx, |ui| {
                self.render_header(ui, ctx);
                ui.add_space(8.0);

                self.render_now_playing_card(ui);
                ui.add_space(8.0);

                self.render_tabs(ui);
                ui.add_space(6.0);

                match self.active_tab {
                    TrayTab::Epg => self.render_epg_view(ui),
                    TrayTab::Channels => self.render_channels_view(ui),
                    TrayTab::Timers => self.render_timers_view(ui),
                    TrayTab::Remote => self.render_remote_view(ui),
                }

                self.render_footer(ui);
            });
    }
}

impl EnigmaTrayApp {
    fn render_header(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let box_options: Vec<(usize, String)> = self.boxes.iter().enumerate().map(|(i, b)| (i, b.name.clone())).collect();
        let active_name = self.active_box().map(|b| b.name.clone()).unwrap_or_else(|| "Boksi".to_string());
        let active_ip = self.active_box().map(|b| b.ip.clone()).unwrap_or_default();
        let is_standby = self.playback.as_ref().map(|p| p.is_standby).unwrap_or(false);
        let has_playback = self.playback.is_some();

        let mut changed_box_idx = None;
        let mut do_header_power = false;

        ui.horizontal(|ui| {
            let title_resp = ui.add(
                egui::Label::new(
                    RichText::new("📺 EnigmaMenu")
                        .strong()
                        .size(15.0)
                        .color(Color32::from_rgb(37, 99, 235)),
                )
                .sense(egui::Sense::drag()),
            );
            if title_resp.dragged() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }

            if box_options.len() > 1 {
                egui::ComboBox::from_id_salt("box_selector")
                    .width(130.0)
                    .selected_text(&active_name)
                    .show_ui(ui, |ui| {
                        for (idx, name) in &box_options {
                            if ui.selectable_label(self.active_box_index == *idx, name).clicked() {
                                changed_box_idx = Some(*idx);
                            }
                        }
                    });
            } else {
                ui.label(RichText::new(&active_name).size(12.0).color(Color32::from_rgb(51, 65, 85)));
            }

            if is_standby {
                let wake_btn = ui.button(RichText::new("⚡ Valmiustila").size(10.5).color(Color32::from_rgb(217, 119, 6)))
                    .on_hover_text("Boksi on valmiustilassa. Klikkaa herättääksesi!");
                if wake_btn.clicked() {
                    do_header_power = true;
                }
            } else if has_playback {
                let sleep_btn = ui.button(RichText::new(format!("• {}", active_ip)).size(10.5).color(Color32::from_rgb(22, 163, 74)))
                    .on_hover_text("Boksi on päällä. Klikkaa asettaaksesi valmiustilaan (Standby)!");
                if sleep_btn.clicked() {
                    do_header_power = true;
                }
            } else {
                ui.label(RichText::new("• Yhdistetään...").size(10.5).color(Color32::from_rgb(220, 38, 38)));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(RichText::new("✖").size(12.0)).clicked() {
                    self.is_visible = false;
                    self.has_had_focus = false;
                    self.last_focus_loss = Instant::now();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }

                let pin_text = if self.is_pinned { "📌" } else { "📍" };
                let pin_btn = ui.selectable_label(self.is_pinned, pin_text)
                    .on_hover_text(if self.is_pinned { "Kiinnitetty ruudulle (klikkaa vapauttaaksesi)" } else { "Kiinnitä auki (estää automaattisen piiloutumisen)" });
                if pin_btn.clicked() {
                    self.is_pinned = !self.is_pinned;
                }

                if ui.button(RichText::new("🔄").size(11.0)).on_hover_text("Päivitä tiedot heti").clicked() {
                    self.refresh_all();
                    self.refresh_epg();
                }
            });
        });

        if do_header_power {
            if let Some(b) = self.active_box().cloned() {
                let to_standby = !is_standby;
                if let Some(ref mut p) = self.playback {
                    p.is_standby = to_standby;
                }
                let msg = if to_standby { "💤 Asetetaan valmiustilaan..." } else { "⚡ Herätetään boksi..." };
                self.set_status(msg, false);
                let _ = self.cmd_sender.send(WorkerCmd::SetStandby(b, to_standby));
            }
        }

        if let Some(idx) = changed_box_idx {
            self.active_box_index = idx;
            self.refresh_all();
        }
    }

    fn render_now_playing_card(&mut self, ui: &mut Ui) {
        let pb_opt = self.playback.clone();
        let active_box_opt = self.active_box().cloned();

        let mut do_wake = false;
        let mut do_standby = false;
        let mut do_stream = None;
        let mut do_record = false;
        let mut do_mute = false;
        let mut do_set_vol = None;

        Frame::NONE
            .fill(Color32::WHITE)
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(226, 232, 240)))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                if let Some(pb) = pb_opt {
                    if pb.is_standby {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("⚡ Vastaanotin on valmiustilassa").strong().size(13.5).color(Color32::from_rgb(217, 119, 6)));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let wake_btn = egui::Button::new(RichText::new("⚡ Herätä boksi").strong().color(Color32::WHITE))
                                    .fill(Color32::from_rgb(37, 99, 235));
                                if ui.add(wake_btn).clicked() {
                                    do_wake = true;
                                }
                            });
                        });
                        return;
                    }

                    // Channel & Title
                    ui.horizontal(|ui| {
                        let ch_name = if !pb.channel_name.is_empty() {
                            &pb.channel_name
                        } else {
                            "Ei valittua kanavaa"
                        };
                        ui.label(RichText::new(ch_name).strong().size(14.0).color(Color32::from_rgb(37, 99, 235)));

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let vlc_btn = egui::Button::new(RichText::new("▶ Katso VLC").strong().color(Color32::WHITE))
                                .fill(Color32::from_rgb(22, 163, 74));
                            if ui.add(vlc_btn)
                                .on_hover_text("Käynnistä suoratoisto VLC-soittimessa")
                                .clicked()
                            {
                                do_stream = Some((pb.service_ref.clone(), pb.channel_name.clone()));
                            }

                            if ui.button(RichText::new("⚡ Valmiustila").size(11.0).color(Color32::from_rgb(217, 119, 6)))
                                .on_hover_text("Aseta vastaanotin valmiustilaan (Standby)")
                                .clicked()
                            {
                                do_standby = true;
                            }
                        });
                    });

                    // Event Title
                    if !pb.event_title.is_empty() {
                        ui.label(RichText::new(&pb.event_title).strong().size(13.0).color(Color32::from_rgb(15, 23, 42)));
                    }

                    // Progress Bar
                    if pb.duration_sec > 0 {
                        let progress = pb.progress_percent.clamp(0.0, 1.0);
                        let bar = egui::ProgressBar::new(progress)
                            .animate(false)
                            .show_percentage();
                        ui.add(bar);

                        let rem_min = pb.remaining_sec / 60;
                        ui.label(RichText::new(format!("Jäljellä n. {} min", rem_min)).size(10.5).color(Color32::from_rgb(100, 116, 139)));
                    }

                    ui.add_space(4.0);

                    // Quick controls row
                    ui.horizontal(|ui| {
                        if ui.button(RichText::new("• Tallenna heti").size(11.0).color(Color32::from_rgb(220, 38, 38))).clicked() {
                            do_record = true;
                        }

                        let mute_label = if pb.is_muted { "🔊 Mykistetty" } else { "🔇 Mykistä" };
                        if ui.button(RichText::new(mute_label).size(11.0)).clicked() {
                            do_mute = true;
                        }

                        let mut vol = pb.volume;
                        ui.label("🔊");
                        if ui.add(egui::Slider::new(&mut vol, 0..=100).show_value(false)).changed() {
                            do_set_vol = Some(vol);
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(RichText::new("⚡ Valmiustilaan").size(11.0).color(Color32::from_rgb(217, 119, 6)))
                                .on_hover_text("Sammuta / Aseta boksi valmiustilaan")
                                .clicked()
                            {
                                do_standby = true;
                            }
                        });
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Haetaan toistotietoja...").color(Color32::from_rgb(100, 116, 139)));
                        ui.spinner();
                    });
                }
            });

        // Apply actions outside the borrow
        if let Some(b) = active_box_opt {
            if do_wake {
                if let Some(ref mut p) = self.playback {
                    p.is_standby = false;
                }
                self.set_status("⚡ Herätetään boksi...", false);
                let _ = self.cmd_sender.send(WorkerCmd::SetStandby(b, false));
            } else if do_standby {
                if let Some(ref mut p) = self.playback {
                    p.is_standby = true;
                }
                self.set_status("💤 Asetetaan valmiustilaan...", false);
                let _ = self.cmd_sender.send(WorkerCmd::SetStandby(b, true));
            } else if let Some((sref, title)) = do_stream {
                let stream_url = b.stream_url(&sref);
                MediaPlayer::play_stream(&stream_url, &title);
                self.set_status("Suoratoisto käynnistetty VLC:ssä!", false);
            } else if do_record {
                let _ = self.cmd_sender.send(WorkerCmd::SendKey(b, "KEY_RECORD".to_string()));
                self.set_status("Tallennuspyyntö lähetetty!", false);
            } else if do_mute {
                let _ = self.cmd_sender.send(WorkerCmd::ToggleMute(b));
            } else if let Some(vol) = do_set_vol {
                let _ = self.cmd_sender.send(WorkerCmd::SetVolume(b, vol));
            }
        }
    }

    fn render_tabs(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.active_tab, TrayTab::Epg, "☰ EPG (Tulevat)");
            ui.selectable_value(&mut self.active_tab, TrayTab::Channels, "📺 Kanavat");
            ui.selectable_value(&mut self.active_tab, TrayTab::Timers, "⏱ Ajastukset");
            ui.selectable_value(&mut self.active_tab, TrayTab::Remote, "🎮 Kake");
        });
    }

    fn render_epg_view(&mut self, ui: &mut Ui) {
        let channel_choices: Vec<(String, String)> = self.channels.iter().map(|c| (c.s_ref.clone(), c.name.clone())).collect();
        let mut changed_channel = None;

        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("epg_channel_selector")
                .width(170.0)
                .selected_text(if !self.selected_channel_name.is_empty() {
                    &self.selected_channel_name
                } else {
                    "Valitse kanava"
                })
                .show_ui(ui, |ui| {
                    for (s_ref, name) in &channel_choices {
                        if ui.selectable_label(self.selected_channel_sref == *s_ref, name).clicked() {
                            changed_channel = Some((s_ref.clone(), name.clone()));
                        }
                    }
                });

            ui.add(
                egui::TextEdit::singleline(&mut self.epg_search_query)
                    .hint_text("🔍 Etsi ohjelmaa...")
                    .desired_width(180.0),
            );
        });

        if let Some((s_ref, name)) = changed_channel {
            self.selected_channel_sref = s_ref;
            self.selected_channel_name = name;
            self.refresh_epg();
        }

        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.epg_filter_day, EpgDayFilter::All, "Kaikki");
            ui.selectable_value(&mut self.epg_filter_day, EpgDayFilter::Today, "Tänään");
            ui.selectable_value(&mut self.epg_filter_day, EpgDayFilter::Tomorrow, "Huomenna");

            if self.is_loading_epg {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spinner();
                    ui.label(RichText::new("Ladataan EPG...").size(10.0).color(Color32::from_rgb(100, 116, 139)));
                });
            }
        });

        ui.separator();

        let query = self.epg_search_query.trim().to_lowercase();
        let current_filter_day = self.epg_filter_day;

        let filtered_events: Vec<EpgEvent> = self
            .epg_events
            .iter()
            .filter(|ev| {
                if !query.is_empty() {
                    let match_title = ev.title.to_lowercase().contains(&query);
                    let match_desc = ev.full_description().to_lowercase().contains(&query);
                    if !match_title && !match_desc {
                        return false;
                    }
                }

                if ev.begin_timestamp > 0 {
                    if let Some(dt) = DateTime::from_timestamp(ev.begin_timestamp, 0) {
                        let local_dt: DateTime<Local> = DateTime::from(dt);
                        let now_local = Local::now();
                        match current_filter_day {
                            EpgDayFilter::Today => {
                                if local_dt.date_naive() != now_local.date_naive() {
                                    return false;
                                }
                            }
                            EpgDayFilter::Tomorrow => {
                                let tomorrow = now_local.date_naive() + chrono::Duration::days(1);
                                if local_dt.date_naive() != tomorrow {
                                    return false;
                                }
                            }
                            EpgDayFilter::All => {}
                        }
                    }
                }
                true
            })
            .cloned()
            .collect();

        let scheduled_ids = self.scheduled_event_ids.clone();
        let existing_timer_names: HashSet<String> = self.timers.iter().map(|t| t.name.clone()).collect();
        let existing_timer_begins: HashSet<i64> = self.timers.iter().map(|t| t.begin).collect();
        let mut to_schedule = None;
        let mut toggle_expanded = None;

        ScrollArea::vertical()
            .max_height(340.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if filtered_events.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        if self.is_loading_epg {
                            ui.spinner();
                            ui.label("Ladataan EPG-tietoja vastaanottimelta...");
                        } else if self.selected_channel_sref.is_empty() {
                            ui.label(RichText::new("Valitse kanava yltä nähdäksesi ohjelmatiedot.").color(Color32::from_rgb(100, 116, 139)));
                        } else {
                            ui.label(RichText::new("Ei tulevia ohjelmatietoja saatavilla tälle kanavalle.").color(Color32::from_rgb(100, 116, 139)));
                        }
                    });
                    return;
                }

                for ev in &filtered_events {
                    let is_expanded = self.expanded_epg_id == Some(ev.id);
                    let is_scheduled = scheduled_ids.contains(&ev.id)
                        || existing_timer_names.contains(&ev.title)
                        || (ev.begin_timestamp > 0 && existing_timer_begins.contains(&ev.begin_timestamp));

                    Frame::NONE
                        .fill(if is_expanded {
                            Color32::from_rgb(241, 245, 249)
                        } else {
                            Color32::WHITE
                        })
                        .stroke(Stroke::new(0.8_f32, if is_scheduled { Color32::from_rgb(22, 163, 74) } else { Color32::from_rgb(226, 232, 240) }))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let time_str = ev.time_range_str();
                                if !time_str.is_empty() {
                                    ui.label(RichText::new(time_str).strong().size(11.5).color(Color32::from_rgb(37, 99, 235)));
                                } else if !ev.date.is_empty() {
                                    ui.label(RichText::new(&ev.date).size(11.0).color(Color32::from_rgb(37, 99, 235)));
                                }

                                if ev.duration_sec > 0 {
                                    ui.label(RichText::new(format!("({} min)", ev.duration_sec / 60)).size(10.0).color(Color32::from_rgb(100, 116, 139)));
                                }

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if is_scheduled {
                                        ui.label(RichText::new("✔ Ajastettu").size(11.0).color(Color32::from_rgb(22, 163, 74)));
                                    } else {
                                        let rec_btn = ui.button(RichText::new("• Ajasta").size(10.5).color(Color32::from_rgb(220, 38, 38)))
                                            .on_hover_text("Ajasta tallennus tälle ohjelmalle vastaanottimeen");
                                        if rec_btn.clicked() {
                                            let target_sref = if !ev.sref.is_empty() { ev.sref.clone() } else { self.selected_channel_sref.clone() };
                                            to_schedule = Some((target_sref, ev.id));
                                        }
                                    }
                                });
                            });

                            let title_btn = ui.selectable_label(is_expanded, RichText::new(&ev.title).strong().size(12.5).color(Color32::from_rgb(15, 23, 42)));
                            if title_btn.clicked() {
                                toggle_expanded = Some(if is_expanded { None } else { Some(ev.id) });
                            }

                            if is_expanded {
                                ui.add_space(4.0);
                                let desc = ev.full_description();
                                if !desc.is_empty() {
                                    ui.label(RichText::new(desc).size(11.0).color(Color32::from_rgb(51, 65, 85)));
                                } else {
                                    ui.label(RichText::new("Ei tarkempia ohjelmatietoja saatavilla.").size(10.5).italics().color(Color32::from_rgb(148, 163, 184)));
                                }
                            }
                        });

                    ui.add_space(4.0);
                }
            });

        if let Some(target) = toggle_expanded {
            self.expanded_epg_id = target;
        }

        if let Some((target_sref, event_id)) = to_schedule {
            if let Some(b) = self.active_box().cloned() {
                let _ = self.cmd_sender.send(WorkerCmd::AddTimer(b, target_sref, event_id));
                self.scheduled_event_ids.insert(event_id);
            }
        }
    }

    fn render_channels_view(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Kanavalista & Pikavaihto (Zap)").strong());
        ui.add_space(4.0);

        let chans = self.channels.clone();
        let selected_sref = self.selected_channel_sref.clone();
        let mut do_stream = None;
        let mut do_zap = None;

        ScrollArea::vertical()
            .max_height(350.0)
            .show(ui, |ui| {
                for c in &chans {
                    let is_active = selected_sref == c.s_ref;
                    Frame::NONE
                        .fill(if is_active { Color32::from_rgb(239, 246, 255) } else { Color32::WHITE })
                        .stroke(Stroke::new(0.6_f32, if is_active { Color32::from_rgb(191, 219, 254) } else { Color32::from_rgb(226, 232, 240) }))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&c.name).strong().size(12.5).color(Color32::from_rgb(15, 23, 42)));

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button(RichText::new("▶ VLC").size(10.5)).clicked() {
                                        do_stream = Some((c.s_ref.clone(), c.name.clone()));
                                    }

                                    if ui.button(RichText::new("📺 Vaihda").size(10.5)).clicked() {
                                        do_zap = Some((c.s_ref.clone(), c.name.clone()));
                                    }
                                });
                            });
                        });
                    ui.add_space(2.0);
                }
            });

        if let Some((sref, title)) = do_stream {
            if let Some(b) = self.active_box() {
                let stream_url = b.stream_url(&sref);
                MediaPlayer::play_stream(&stream_url, &title);
                self.set_status(format!("Suoratoistetaan: {}", title), false);
            }
        }

        if let Some((sref, name)) = do_zap {
            self.selected_channel_sref = sref.clone();
            self.selected_channel_name = name;
            if let Some(b) = self.active_box().cloned() {
                let _ = self.cmd_sender.send(WorkerCmd::Zap(b, sref));
                self.refresh_epg();
            }
        }
    }

    fn render_timers_view(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Aktiiviset tallennusajastukset").strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(RichText::new("🔄 Päivitä").size(10.5)).clicked() {
                    if let Some(b) = self.active_box().cloned() {
                        let _ = self.cmd_sender.send(WorkerCmd::FetchTimers(b));
                    }
                }
            });
        });

        ui.separator();

        let timers = self.timers.clone();
        let mut to_delete = None;

        ScrollArea::vertical()
            .max_height(350.0)
            .show(ui, |ui| {
                if timers.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Ei aktiivisia ajastuksia vastaanottimessa.").color(Color32::from_rgb(100, 116, 139)));
                    });
                    return;
                }

                for t in &timers {
                    Frame::NONE
                        .fill(Color32::WHITE)
                        .stroke(Stroke::new(0.6_f32, Color32::from_rgb(226, 232, 240)))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&t.name).strong().size(12.0).color(Color32::from_rgb(15, 23, 42)));

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button(RichText::new("✖").size(11.0).color(Color32::from_rgb(220, 38, 38))).on_hover_text("Poista ajastus").clicked() {
                                        to_delete = Some((t.service_ref.clone(), t.begin, t.end));
                                    }
                                });
                            });

                            ui.horizontal(|ui| {
                                if !t.service_name.is_empty() {
                                    ui.label(RichText::new(&t.service_name).size(10.5).color(Color32::from_rgb(37, 99, 235)));
                                }
                                if t.begin > 0 {
                                    if let Some(dt) = DateTime::from_timestamp(t.begin, 0) {
                                        let local: DateTime<Local> = DateTime::from(dt);
                                        ui.label(RichText::new(local.format("%d.%m. klo %H:%M").to_string()).size(10.5).color(Color32::from_rgb(100, 116, 139)));
                                    }
                                }
                            });
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some((sref, begin, end)) = to_delete {
            if let Some(b) = self.active_box().cloned() {
                let _ = self.cmd_sender.send(WorkerCmd::DeleteTimer(b, sref, begin, end));
            }
        }
    }

    fn render_remote_view(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Pikakaukosäädin").strong());
        ui.add_space(6.0);

        let mut key_to_send = None;
        let mut toggle_power = false;
        let mut toggle_mute = false;

        let btn_size = egui::vec2(68.0, 30.0);

        ui.vertical_centered(|ui| {
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 220.0).max(0.0) / 2.0);
                if ui.add_sized(egui::vec2(130.0, 30.0), egui::Button::new(RichText::new("⚡ Valmiustila").strong().color(Color32::from_rgb(220, 38, 38)))).clicked() {
                    toggle_power = true;
                }
                if ui.add_sized(egui::vec2(80.0, 30.0), egui::Button::new("🔇 Mykistys")).clicked() {
                    toggle_mute = true;
                }
            });

            ui.add_space(8.0);

            // D-Pad navigation
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - (btn_size.x * 3.0 + 8.0)).max(0.0) / 2.0);
                ui.add_sized(btn_size, egui::Label::new(""));
                if ui.add_sized(btn_size, egui::Button::new(RichText::new("▲").size(15.0))).clicked() {
                    key_to_send = Some("KEY_UP");
                }
                ui.add_sized(btn_size, egui::Label::new(""));
            });

            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - (btn_size.x * 3.0 + 8.0)).max(0.0) / 2.0);
                if ui.add_sized(btn_size, egui::Button::new(RichText::new("◀").size(15.0))).clicked() {
                    key_to_send = Some("KEY_LEFT");
                }
                if ui.add_sized(btn_size, egui::Button::new(RichText::new("OK").strong().color(Color32::from_rgb(37, 99, 235)))).clicked() {
                    key_to_send = Some("KEY_OK");
                }
                if ui.add_sized(btn_size, egui::Button::new(RichText::new("▶").size(15.0))).clicked() {
                    key_to_send = Some("KEY_RIGHT");
                }
            });

            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - (btn_size.x * 3.0 + 8.0)).max(0.0) / 2.0);
                ui.add_sized(btn_size, egui::Label::new(""));
                if ui.add_sized(btn_size, egui::Button::new(RichText::new("▼").size(15.0))).clicked() {
                    key_to_send = Some("KEY_DOWN");
                }
                ui.add_sized(btn_size, egui::Label::new(""));
            });

            ui.add_space(8.0);

            let row_btn_size = egui::vec2(58.0, 28.0);
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - (row_btn_size.x * 4.0 + 12.0)).max(0.0) / 2.0);
                if ui.add_sized(row_btn_size, egui::Button::new("CH -")).clicked() {
                    key_to_send = Some("KEY_CHANNELDOWN");
                }
                if ui.add_sized(row_btn_size, egui::Button::new("CH +")).clicked() {
                    key_to_send = Some("KEY_CHANNELUP");
                }
                if ui.add_sized(row_btn_size, egui::Button::new("Vol -")).clicked() {
                    key_to_send = Some("KEY_VOLUMEDOWN");
                }
                if ui.add_sized(row_btn_size, egui::Button::new("Vol +")).clicked() {
                    key_to_send = Some("KEY_VOLUMEUP");
                }
            });

            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - (row_btn_size.x * 4.0 + 12.0)).max(0.0) / 2.0);
                if ui.add_sized(row_btn_size, egui::Button::new("Poistu")).clicked() {
                    key_to_send = Some("KEY_EXIT");
                }
                if ui.add_sized(row_btn_size, egui::Button::new("Info")).clicked() {
                    key_to_send = Some("KEY_INFO");
                }
                if ui.add_sized(row_btn_size, egui::Button::new("Valikko")).clicked() {
                    key_to_send = Some("KEY_MENU");
                }
                if ui.add_sized(row_btn_size, egui::Button::new("EPG")).clicked() {
                    key_to_send = Some("KEY_EPG");
                }
            });
        });

        if let Some(b) = self.active_box().cloned() {
            if toggle_power {
                let to_standby = !self.playback.as_ref().map(|p| p.is_standby).unwrap_or(false);
                if let Some(ref mut p) = self.playback {
                    p.is_standby = to_standby;
                }
                let msg = if to_standby { "💤 Asetetaan valmiustilaan..." } else { "⚡ Herätetään boksi..." };
                self.set_status(msg, false);
                let _ = self.cmd_sender.send(WorkerCmd::SetStandby(b, to_standby));
            } else if toggle_mute {
                let _ = self.cmd_sender.send(WorkerCmd::ToggleMute(b));
            } else if let Some(key) = key_to_send {
                let _ = self.cmd_sender.send(WorkerCmd::SendKey(b, key.to_string()));
            }
        }
    }

    fn render_footer(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.horizontal(|ui| {
            if let Some((msg, time, is_err)) = &self.status_message {
                if time.elapsed() < Duration::from_secs(4) {
                    let col = if *is_err { Color32::from_rgb(220, 38, 38) } else { Color32::from_rgb(22, 163, 74) };
                    ui.label(RichText::new(msg).size(11.0).color(col));
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let launch_btn = egui::Button::new(
                    RichText::new("📺 Avaa EnigmaSuite").strong().size(11.5).color(Color32::WHITE),
                )
                .fill(Color32::from_rgb(37, 99, 235)); // Royal blue

                if ui.add(launch_btn).on_hover_text("Avaa täysi EnigmaSuite-työpöytäsovellus").clicked() {
                    Self::launch_desktop_app();
                    self.set_status("🚀 Käynnistetään EnigmaSuite...", false);
                }
            });
        });
    }

    pub fn launch_desktop_app() {
        #[cfg(target_os = "macos")]
        {
            let app_path = std::path::Path::new("/Applications/EnigmaSuite.app");
            if app_path.exists() {
                let _ = std::process::Command::new("/usr/bin/open")
                    .arg("/Applications/EnigmaSuite.app")
                    .spawn();
            } else if let Ok(exe) = std::env::current_exe() {
                let candidate1 = exe
                    .parent()
                    .and_then(|p| p.parent())
                    .and_then(|p| p.parent())
                    .and_then(|p| p.parent())
                    .map(|p| p.join("EnigmaSuite.app"));
                let candidate2 = exe.parent().map(|p| p.join("enigma_suite"));
                if let Some(c) = candidate1.filter(|p| p.exists()) {
                    let _ = std::process::Command::new("/usr/bin/open").arg(c).spawn();
                } else if let Some(c) = candidate2.filter(|p| p.exists()) {
                    let _ = std::process::Command::new(c).spawn();
                } else {
                    let _ = std::process::Command::new("/usr/bin/open")
                        .arg("-a")
                        .arg("EnigmaSuite")
                        .spawn();
                }
            } else {
                let _ = std::process::Command::new("/usr/bin/open")
                    .arg("-a")
                    .arg("EnigmaSuite")
                    .spawn();
            }

            // Always activate EnigmaSuite so the window comes to the foreground even if already running
            let _ = std::process::Command::new("/usr/bin/osascript")
                .arg("-e")
                .arg("tell application \"EnigmaSuite\" to activate")
                .spawn();
        }

        #[cfg(target_os = "windows")]
        {
            if let Ok(exe_path) = std::env::current_exe() {
                if let Some(parent) = exe_path.parent() {
                    let win_target = parent.join("EnigmaSuite.exe");
                    if win_target.exists() {
                        let _ = std::process::Command::new(win_target).spawn();
                        return;
                    }
                    let win_target_lower = parent.join("enigma_suite.exe");
                    if win_target_lower.exists() {
                        let _ = std::process::Command::new(win_target_lower).spawn();
                        return;
                    }
                }
            }
            let _ = std::process::Command::new("EnigmaSuite.exe").spawn();
        }

        #[cfg(target_os = "linux")]
        {
            if let Ok(exe_path) = std::env::current_exe() {
                if let Some(parent) = exe_path.parent() {
                    let target = parent.join("enigma_suite");
                    if target.exists() {
                        let _ = std::process::Command::new(target).spawn();
                        return;
                    }
                }
            }
            let _ = std::process::Command::new("enigma_suite").spawn();
        }
    }
}
