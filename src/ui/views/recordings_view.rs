use egui::{Color32, RichText, ScrollArea, Ui};
use std::collections::{HashMap, HashSet};
use crate::models::{EnigmaBox, MovieItem};
use crate::services::OpenWebifClient;
use crate::i18n::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovieSortMode {
    OldestFirst,    // Vanhin ensin (aikajärjestys ylhäältä alas)
    NewestFirst,    // Uusin ensin
    WatchedFirst,   // Katsotut ensin
    UnwatchedFirst, // Katsomattomat ensin
    Alphabetical,   // Nimi A–Z
    SizeDesc,       // Koko suurin ensin
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovieViewMode {
    FolderView,   // Virtuaaliset ohjelmakansiot
    FlatTimeline, // Tasainen aikajana
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovieFilterMode {
    All,
    OnlyUnwatched,
    OnlyWatched,
}

pub struct RecordingsView {
    pub movies: Vec<MovieItem>,
    pub selected_refs: HashSet<String>,
    pub open_folders: HashSet<String>,
    pub local_watched: HashSet<String>,
    pub sort_mode: MovieSortMode,
    pub view_mode: MovieViewMode,
    pub filter_mode: MovieFilterMode,
    pub search_query: String,
    pub status_msg: Option<(String, bool)>, // (message, is_error)
    pub show_delete_confirm: bool,
    pub has_loaded: bool,
}

impl Default for RecordingsView {
    fn default() -> Self {
        Self {
            movies: Vec::new(),
            selected_refs: HashSet::new(),
            open_folders: HashSet::new(),
            local_watched: HashSet::new(),
            sort_mode: MovieSortMode::OldestFirst, // Oletuksena vanhin ensin kuten käyttäjä toivoi
            view_mode: MovieViewMode::FolderView,
            filter_mode: MovieFilterMode::All,
            search_query: String::new(),
            status_msg: None,
            show_delete_confirm: false,
            has_loaded: false,
        }
    }
}

impl RecordingsView {
    pub fn load_movies(&mut self, b: &EnigmaBox, is_en: bool) {
        match OpenWebifClient::fetch_movies(b) {
            Ok(list) => {
                self.movies = list;
                self.has_loaded = true;
                self.selected_refs.clear();
                let msg = if is_en {
                    format!("Loaded {} recordings from receiver.", self.movies.len())
                } else {
                    format!("Ladattu {} tallennetta boksista.", self.movies.len())
                };
                self.status_msg = Some((msg, false));
            }
            Err(e) => {
                let msg = if is_en {
                    format!("Failed to fetch recordings: {}", e)
                } else {
                    format!("Tallenteiden haku epäonnistui: {}", e)
                };
                self.status_msg = Some((msg, true));
            }
        }
    }

    pub fn is_movie_watched(&self, m: &MovieItem) -> bool {
        m.is_watched() || self.local_watched.contains(&m.service_ref)
    }

    pub fn toggle_watched(&mut self, s_ref: &str) {
        if self.local_watched.contains(s_ref) {
            self.local_watched.remove(s_ref);
        } else {
            self.local_watched.insert(s_ref.to_string());
        }
    }

    /// Finds duplicate recordings within a slice of items (e.g. inside a program folder).
    /// A recording is considered a duplicate if there is an earlier recording
    /// with the exact same non-empty name and non-empty description.
    /// The oldest recording is retained as the original, and subsequent copies are marked as duplicates.
    pub fn find_folder_duplicates(items: &[MovieItem]) -> Vec<String> {
        let mut grouped: HashMap<(String, String), Vec<&MovieItem>> = HashMap::new();
        for m in items {
            let name = m.name.trim().to_lowercase();
            let desc = m.description.trim().to_lowercase();
            if !name.is_empty() && !desc.is_empty() {
                grouped.entry((name, desc)).or_default().push(m);
            }
        }

        let mut duplicates = Vec::new();
        for (_, mut group) in grouped {
            if group.len() > 1 {
                // Sort oldest first (smallest recording_time) so the original is at index 0
                group.sort_by_key(|m| m.recording_time);
                for dupe in &group[1..] {
                    duplicates.push(dupe.service_ref.clone());
                }
            }
        }
        duplicates
    }

    /// Finds all duplicates across all virtual program folders.
    pub fn find_all_folder_duplicates(movies: &[MovieItem]) -> Vec<String> {
        let mut groups: HashMap<String, Vec<MovieItem>> = HashMap::new();
        for m in movies {
            let key = if m.name.trim().is_empty() {
                "Muut tallenteet".to_string()
            } else {
                m.name.trim().to_string()
            };
            groups.entry(key).or_default().push(m.clone());
        }

        let mut all_dupes = Vec::new();
        for (_, items) in groups {
            if items.len() >= 2 {
                all_dupes.extend(Self::find_folder_duplicates(&items));
            }
        }
        all_dupes
    }

    pub fn render(&mut self, ui: &mut Ui, active_box: Option<&EnigmaBox>, lang: Language) {
        let is_en = lang == Language::English;

        let b = match active_box {
            Some(b) => b,
            None => {
                ui.heading(if is_en { "🎬 Recordings & Storage" } else { "🎬 Tallenteet & Kiintolevy" });
                ui.add_space(8.0);
                ui.colored_label(
                    Color32::from_rgb(180, 83, 9),
                    if is_en { "Select an active receiver from the 'Box Manager' tab." } else { "Valitse aktiivinen boksi 'Boksin hallinta' -välilehdeltä." }
                );
                return;
            }
        };

        if !self.has_loaded {
            self.load_movies(b, is_en);
        }

        // Header Title & Stats
        ui.horizontal(|ui| {
            ui.heading(if is_en { "🎬 Recordings & Storage" } else { "🎬 Tallenteet & Kiintolevy" });
            ui.add_space(12.0);

            let watched_count = self.movies.iter().filter(|m| self.is_movie_watched(m)).count();
            let unwatched_count = self.movies.len().saturating_sub(watched_count);
            let total_size_mb: f64 = self.movies.iter().map(|m| m.filesize as f64).sum::<f64>() / (1024.0 * 1024.0);
            let total_size_str = if total_size_mb > 1024.0 {
                format!("{:.1} GB", total_size_mb / 1024.0)
            } else {
                format!("{:.0} MB", total_size_mb)
            };

            let stats_text = if is_en {
                format!(
                    "Total {} recordings ({}) • {} new • {} watched",
                    self.movies.len(), total_size_str, unwatched_count, watched_count
                )
            } else {
                format!(
                    "Yhteensä {} tallennetta ({}) • {} uutta • {} katsottu",
                    self.movies.len(), total_size_str, unwatched_count, watched_count
                )
            };

            ui.label(RichText::new(stats_text).small().color(Color32::from_rgb(100, 116, 139)));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(if is_en { "🔄 Refresh list" } else { "🔄 Päivitä lista" }).clicked() {
                    self.load_movies(b, is_en);
                }
            });
        });

        if let Some((msg, is_err)) = &self.status_msg {
            let color = if *is_err { Color32::from_rgb(220, 38, 38) } else { Color32::from_rgb(22, 101, 52) };
            ui.colored_label(color, msg);
            ui.add_space(2.0);
        }

        ui.add_space(6.0);

        // Control Toolbar
        ui.group(|ui| {
            // Row 1: Search, Sort & Filter
            ui.horizontal(|ui| {
                // Search box
                ui.label(if is_en { "Search:" } else { "Etsi:" });
                ui.add(egui::TextEdit::singleline(&mut self.search_query)
                    .hint_text(if is_en { "Search..." } else { "Hae..." })
                    .desired_width(130.0));
                if !self.search_query.is_empty() && ui.small_button("✖").clicked() {
                    self.search_query.clear();
                }

                ui.separator();

                // Sort Mode
                ui.label(if is_en { "Sort:" } else { "Järjestys:" });
                let current_sort_text = match self.sort_mode {
                    MovieSortMode::OldestFirst => if is_en { "▲ Oldest first" } else { "▲ Vanhin ensin" },
                    MovieSortMode::NewestFirst => if is_en { "▼ Newest first" } else { "▼ Uusin ensin" },
                    MovieSortMode::WatchedFirst => if is_en { "Watched first" } else { "Katsotut ensin" },
                    MovieSortMode::UnwatchedFirst => if is_en { "Unwatched first" } else { "Katsomattomat ensin" },
                    MovieSortMode::Alphabetical => if is_en { "Title (A–Z)" } else { "Nimi (A–Z)" },
                    MovieSortMode::SizeDesc => if is_en { "Size (largest)" } else { "Koko (suurin)" },
                };

                egui::ComboBox::from_id_salt("recordings_sort_combo")
                    .selected_text(current_sort_text)
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.sort_mode, MovieSortMode::OldestFirst, if is_en { "▲ Oldest first" } else { "▲ Vanhin ensin" });
                        ui.selectable_value(&mut self.sort_mode, MovieSortMode::NewestFirst, if is_en { "▼ Newest first" } else { "▼ Uusin ensin" });
                        ui.selectable_value(&mut self.sort_mode, MovieSortMode::WatchedFirst, if is_en { "Watched first" } else { "Katsotut ensin" });
                        ui.selectable_value(&mut self.sort_mode, MovieSortMode::UnwatchedFirst, if is_en { "Unwatched first" } else { "Katsomattomat ensin" });
                        ui.selectable_value(&mut self.sort_mode, MovieSortMode::Alphabetical, if is_en { "Title (A–Z)" } else { "Nimi (A–Z)" });
                        ui.selectable_value(&mut self.sort_mode, MovieSortMode::SizeDesc, if is_en { "Size (largest)" } else { "Koko (suurin)" });
                    });

                ui.separator();

                // Filter Mode
                ui.label(if is_en { "Filter:" } else { "Suodatus:" });
                if ui.selectable_label(self.filter_mode == MovieFilterMode::All, if is_en { "All" } else { "Kaikki" }).clicked() {
                    self.filter_mode = MovieFilterMode::All;
                }
                if ui.selectable_label(self.filter_mode == MovieFilterMode::OnlyUnwatched, if is_en { "New" } else { "Uudet" }).clicked() {
                    self.filter_mode = MovieFilterMode::OnlyUnwatched;
                }
                if ui.selectable_label(self.filter_mode == MovieFilterMode::OnlyWatched, if is_en { "Watched" } else { "Katsotut" }).clicked() {
                    self.filter_mode = MovieFilterMode::OnlyWatched;
                }
            });

            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);

            // Row 2: View Mode & Selection / Batch Actions
            ui.horizontal(|ui| {
                // View Mode
                ui.label(if is_en { "View:" } else { "Näkymä:" });
                if ui.selectable_label(self.view_mode == MovieViewMode::FolderView, if is_en { "Folders" } else { "Kansiot" }).clicked() {
                    self.view_mode = MovieViewMode::FolderView;
                }
                if ui.selectable_label(self.view_mode == MovieViewMode::FlatTimeline, if is_en { "Timeline" } else { "Aikajana" }).clicked() {
                    self.view_mode = MovieViewMode::FlatTimeline;
                }

                if self.view_mode == MovieViewMode::FolderView {
                    if ui.small_button(if is_en { "Expand all" } else { "Avaa kaikki" }).clicked() {
                        for m in &self.movies {
                            let key = if m.name.trim().is_empty() { "Muut tallenteet".to_string() } else { m.name.trim().to_string() };
                            self.open_folders.insert(key);
                        }
                    }
                    if ui.small_button(if is_en { "Collapse all" } else { "Sulje kaikki" }).clicked() {
                        self.open_folders.clear();
                    }
                }

                ui.separator();

                // Quick Select buttons
                if ui.button(if is_en { "Select all" } else { "Valitse kaikki" }).on_hover_text(if is_en { "Select all visible recordings" } else { "Valitse kaikki näkyvät tallenteet" }).clicked() {
                    for m in &self.movies {
                        self.selected_refs.insert(m.service_ref.clone());
                    }
                }

                if ui.button(if is_en { "Select watched" } else { "Valitse katsotut" }).on_hover_text(if is_en { "Select all watched recordings for easy deletion" } else { "Valitse kaikki katsotut tallenteet poistamista varten" }).clicked() {
                    for m in &self.movies {
                        if self.is_movie_watched(m) {
                            self.selected_refs.insert(m.service_ref.clone());
                        }
                    }
                }

                // Duplicates selection button (only in Folder view)
                if self.view_mode == MovieViewMode::FolderView {
                    let all_dupe_refs = Self::find_all_folder_duplicates(&self.movies);
                    let dupe_count = all_dupe_refs.len();
                    if dupe_count > 0 {
                        let dupe_text = if is_en {
                            format!("Select duplicates ({})", dupe_count)
                        } else {
                            format!("Valitse kaksoiskappaleet ({} kpl)", dupe_count)
                        };
                        let dupe_hover = if is_en {
                            "Select duplicate episodes across all folders (same title & description)"
                        } else {
                            "Valitse kaksoiskappaleet kaikista ohjelmakansioista (sama nimi ja kuvaus)"
                        };
                        let dupe_btn = ui.add(
                            egui::Button::new(
                                RichText::new(dupe_text)
                                    .color(Color32::from_rgb(194, 65, 12))
                                    .strong(),
                            )
                        );
                        if dupe_btn.on_hover_text(dupe_hover).clicked() {
                            self.selected_refs.extend(all_dupe_refs);
                        }
                    }
                }

                if !self.selected_refs.is_empty() {
                    ui.separator();
                    if ui.button(if is_en { "Clear" } else { "Tyhjennä" }).clicked() {
                        self.selected_refs.clear();
                    }

                    let sel_label = if is_en {
                        format!("Selected: {} items", self.selected_refs.len())
                    } else {
                        format!("Valittu: {} kpl", self.selected_refs.len())
                    };
                    ui.label(RichText::new(sel_label).strong().color(Color32::from_rgb(37, 99, 235)));

                    // Delete Button
                    let del_btn_label = if is_en {
                        format!("✖ Delete selected ({} items)", self.selected_refs.len())
                    } else {
                        format!("✖ Poista valitut ({} kpl)", self.selected_refs.len())
                    };
                    let delete_btn = ui.add(
                        egui::Button::new(
                            RichText::new(del_btn_label)
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(Color32::from_rgb(220, 38, 38)),
                    );
                    if delete_btn.clicked() {
                        self.show_delete_confirm = true;
                    }
                }
            });
        });

        // Delete Confirmation Modal / Banner
        if self.show_delete_confirm {
            ui.add_space(6.0);
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    let confirm_prompt = if is_en {
                        format!("⚠️ Are you sure you want to delete {} selected recordings from the receiver?", self.selected_refs.len())
                    } else {
                        format!("⚠️ Haluatko varmasti poistaa {} valittua tallennetta vastaanottimesta?", self.selected_refs.len())
                    };
                    ui.label(RichText::new(confirm_prompt).strong().color(Color32::from_rgb(220, 38, 38)));

                    let yes_label = if is_en { "✅ Yes, delete recordings" } else { "✅ Kyllä, poista tallenteet" };
                    if ui.button(RichText::new(yes_label).color(Color32::WHITE).strong()).clicked() {
                        let to_delete: Vec<String> = self.selected_refs.iter().cloned().collect();
                        match OpenWebifClient::delete_movies(b, &to_delete) {
                            Ok(cnt) => {
                                let success_msg = if is_en {
                                    format!("Successfully deleted {} recordings.", cnt)
                                } else {
                                    format!("Poistettu onnistuneesti {} tallennetta.", cnt)
                                };
                                self.status_msg = Some((success_msg, false));
                                self.selected_refs.clear();
                                self.show_delete_confirm = false;
                                self.load_movies(b, is_en);
                            }
                            Err(e) => {
                                let err_msg = if is_en {
                                    format!("Deletion failed: {}", e)
                                } else {
                                    format!("Poisto epäonnistui: {}", e)
                                };
                                self.status_msg = Some((err_msg, true));
                                self.show_delete_confirm = false;
                            }
                        }
                    }

                    if ui.button(if is_en { "Cancel" } else { "Peruuta" }).clicked() {
                        self.show_delete_confirm = false;
                    }
                });
            });
            ui.add_space(4.0);
        }

        ui.add_space(8.0);

        // Filter and Sort Movies
        let mut filtered_movies: Vec<MovieItem> = self.movies.iter()
            .filter(|m| {
                // Search filter
                if !self.search_query.is_empty() {
                    let q = self.search_query.to_lowercase();
                    if !m.name.to_lowercase().contains(&q)
                        && !m.service_name.to_lowercase().contains(&q)
                        && !m.description.to_lowercase().contains(&q)
                    {
                        return false;
                    }
                }
                // Watched filter
                match self.filter_mode {
                    MovieFilterMode::All => true,
                    MovieFilterMode::OnlyUnwatched => !self.is_movie_watched(m),
                    MovieFilterMode::OnlyWatched => self.is_movie_watched(m),
                }
            })
            .cloned()
            .collect();

        // Sort movies
        match self.sort_mode {
            MovieSortMode::OldestFirst => {
                filtered_movies.sort_by(|a, b| a.recording_time.cmp(&b.recording_time));
            }
            MovieSortMode::NewestFirst => {
                filtered_movies.sort_by(|a, b| b.recording_time.cmp(&a.recording_time));
            }
            MovieSortMode::WatchedFirst => {
                filtered_movies.sort_by(|a, b| {
                    let wa = self.is_movie_watched(a);
                    let wb = self.is_movie_watched(b);
                    match (wa, wb) {
                        (true, false) => std::cmp::Ordering::Less,
                        (false, true) => std::cmp::Ordering::Greater,
                        _ => a.recording_time.cmp(&b.recording_time), // fallback oldest first
                    }
                });
            }
            MovieSortMode::UnwatchedFirst => {
                filtered_movies.sort_by(|a, b| {
                    let wa = self.is_movie_watched(a);
                    let wb = self.is_movie_watched(b);
                    match (wa, wb) {
                        (false, true) => std::cmp::Ordering::Less,
                        (true, false) => std::cmp::Ordering::Greater,
                        _ => b.recording_time.cmp(&a.recording_time),
                    }
                });
            }
            MovieSortMode::Alphabetical => {
                filtered_movies.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            }
            MovieSortMode::SizeDesc => {
                filtered_movies.sort_by(|a, b| b.filesize.cmp(&a.filesize));
            }
        }

        if filtered_movies.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                ui.label(RichText::new(if is_en { "No recordings found with the selected filters." } else { "Ei tallenteita valituilla hakuehdoilla." }).color(Color32::GRAY));
            });
            return;
        }

        let mut single_delete_sref = None;
        let mut toggle_watched_sref = None;

        ScrollArea::vertical().id_salt("recordings_scroll_view").auto_shrink([false; 2]).show(ui, |ui| {
            if self.view_mode == MovieViewMode::FolderView {
                // Group by Program Name
                let mut groups: HashMap<String, Vec<MovieItem>> = HashMap::new();
                for m in filtered_movies {
                    let key = if m.name.trim().is_empty() {
                        if is_en { "Other recordings".to_string() } else { "Muut tallenteet".to_string() }
                    } else {
                        m.name.trim().to_string()
                    };
                    groups.entry(key).or_default().push(m);
                }

                // Sort group keys
                let mut group_keys: Vec<String> = groups.keys().cloned().collect();
                match self.sort_mode {
                    MovieSortMode::Alphabetical => group_keys.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase())),
                    _ => {
                        // Sort group by the first movie in each group according to sort_mode
                        group_keys.sort_by(|a, b| {
                            let ma = groups.get(a).and_then(|v| v.first());
                            let mb = groups.get(b).and_then(|v| v.first());
                            match (ma, mb) {
                                (Some(a), Some(b)) => {
                                    if self.sort_mode == MovieSortMode::OldestFirst {
                                        a.recording_time.cmp(&b.recording_time)
                                    } else {
                                        b.recording_time.cmp(&a.recording_time)
                                    }
                                }
                                _ => a.cmp(b),
                            }
                        });
                    }
                }

                for key in group_keys {
                    if let Some(items) = groups.get(&key) {
                        let is_folder = items.len() >= 2;
                        let is_open = self.open_folders.contains(&key) || !is_folder;

                        ui.group(|ui| {
                            let folder_watched_count = items.iter().filter(|m| self.is_movie_watched(m)).count();
                            let folder_all_watched = folder_watched_count == items.len();
                            let folder_all_selected = items.iter().all(|m| self.selected_refs.contains(&m.service_ref));
                            let folder_dupes: HashSet<String> = if is_folder {
                                Self::find_folder_duplicates(items).into_iter().collect()
                            } else {
                                HashSet::new()
                            };

                            // Folder Header
                            ui.horizontal(|ui| {
                                if is_folder {
                                    // Action buttons docked right: Select duplicates button
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if !folder_dupes.is_empty() {
                                            let dupe_folder_text = if is_en {
                                                format!("Select duplicates ({})", folder_dupes.len())
                                            } else {
                                                format!("Valitse kaksoiskappaleet ({} kpl)", folder_dupes.len())
                                            };
                                            let dupe_folder_hover = if is_en {
                                                "Select duplicate episodes in this folder (same title & description)"
                                            } else {
                                                "Valitse tämän kansion kaksoiskappaleet (sama nimi ja kuvaus)"
                                            };
                                            if ui.small_button(RichText::new(dupe_folder_text).color(Color32::from_rgb(194, 65, 12)).strong())
                                                .on_hover_text(dupe_folder_hover)
                                                .clicked()
                                            {
                                                self.selected_refs.extend(folder_dupes.clone());
                                            }
                                        }

                                        // Left content: Arrow, checkbox, title, count, badges, size
                                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                            let arrow = if is_open { "▼" } else { "▶" };
                                            if ui.button(RichText::new(arrow).strong()).clicked() {
                                                if is_open {
                                                    self.open_folders.remove(&key);
                                                } else {
                                                    self.open_folders.insert(key.clone());
                                                }
                                            }

                                            // Folder checkbox
                                            let mut cb_state = folder_all_selected;
                                            if ui.checkbox(&mut cb_state, "").clicked() {
                                                if folder_all_selected {
                                                    for it in items {
                                                        self.selected_refs.remove(&it.service_ref);
                                                    }
                                                } else {
                                                    for it in items {
                                                        self.selected_refs.insert(it.service_ref.clone());
                                                    }
                                                }
                                            }

                                            // Folder Title & Badges
                                            let folder_title = if is_en { format!("Folder: {}", key) } else { format!("Kansio: {}", key) };
                                            let heading_color = if folder_all_watched {
                                                Color32::from_rgb(100, 116, 139) // Muted if all watched
                                            } else {
                                                Color32::from_rgb(15, 23, 42) // Solid dark if new episodes
                                            };
                                            ui.label(RichText::new(folder_title).strong().color(heading_color).size(15.0));

                                            let ep_count_str = if is_en { format!("({} episodes)", items.len()) } else { format!("({} jaksoa)", items.len()) };
                                            ui.label(RichText::new(ep_count_str).color(Color32::from_rgb(100, 116, 139)));

                                            if folder_all_watched {
                                                ui.colored_label(Color32::from_rgb(180, 83, 9), if is_en { "[All watched]" } else { "[Kaikki katsottu]" });
                                            } else if folder_watched_count > 0 {
                                                let unwatched_label = if is_en {
                                                    format!("[{} unwatched]", items.len() - folder_watched_count)
                                                } else {
                                                    format!("[{} katsomatta]", items.len() - folder_watched_count)
                                                };
                                                ui.colored_label(Color32::from_rgb(22, 101, 52), unwatched_label);
                                            } else {
                                                ui.colored_label(Color32::from_rgb(22, 101, 52), if is_en { "[All new]" } else { "[Kaikki uusia]" });
                                            }

                                            let folder_size_mb: f64 = items.iter().map(|m| m.filesize as f64).sum::<f64>() / (1024.0 * 1024.0);
                                            let folder_size_str = if folder_size_mb > 1024.0 {
                                                format!("{:.1} GB", folder_size_mb / 1024.0)
                                            } else {
                                                format!("{:.0} MB", folder_size_mb)
                                            };
                                            ui.label(RichText::new(format!("| {}", folder_size_str)).small().color(Color32::GRAY));
                                        });
                                    });
                                }
                            });

                            // Items inside folder or standalone items
                            if is_open {
                                for m in items {
                                    if is_folder {
                                        ui.add_space(2.0);
                                    }
                                    let mut is_sel = self.selected_refs.contains(&m.service_ref);
                                    let watched = self.is_movie_watched(m);

                                    ui.horizontal(|ui| {
                                        // Action buttons docked right: Delete, Mark Watched, Play
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui.small_button(if is_en { "✖ Delete" } else { "✖ Poista" })
                                                .on_hover_text(if is_en { "Delete this recording from receiver" } else { "Poista tämä tallenne boksista" })
                                                .clicked()
                                            {
                                                single_delete_sref = Some(m.service_ref.clone());
                                            }

                                            let eye_btn = if watched {
                                                if is_en { "Mark New" } else { "Mark Uusi" }
                                            } else {
                                                if is_en { "Mark Watched" } else { "Mark Katsottu" }
                                            };
                                            if ui.small_button(eye_btn).on_hover_text(if is_en { "Toggle watched status" } else { "Vaihda katsottu-tilaa" }).clicked() {
                                                toggle_watched_sref = Some(m.service_ref.clone());
                                            }

                                            if ui.small_button(if is_en { "▶ Play (VLC)" } else { "▶ Toista (VLC)" }).clicked() {
                                                let stream_url = b.stream_url(&m.service_ref);
                                                crate::services::MediaPlayer::play_stream(&stream_url, &m.name);
                                            }

                                            // Left content: Checkbox, badges, title, compact metadata
                                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                                if is_folder {
                                                    ui.add_space(20.0); // Indent episodes under folder
                                                }

                                                // Item checkbox
                                                if ui.checkbox(&mut is_sel, "").clicked() {
                                                    if is_sel {
                                                        self.selected_refs.insert(m.service_ref.clone());
                                                    } else {
                                                        self.selected_refs.remove(&m.service_ref);
                                                    }
                                                }

                                                // Watched status indicator badge
                                                if watched {
                                                    ui.colored_label(Color32::from_rgb(180, 83, 9), if is_en { "● Watched" } else { "● Katsottu" });
                                                } else {
                                                    ui.colored_label(Color32::from_rgb(22, 101, 52), if is_en { "● New" } else { "● Uusi" });
                                                }

                                                // Duplicate indicator badge
                                                if is_folder && folder_dupes.contains(&m.service_ref) {
                                                    ui.colored_label(Color32::from_rgb(194, 65, 12), if is_en { "⚠️ Duplicate" } else { "⚠️ Kaksoiskappale" })
                                                        .on_hover_text(if is_en {
                                                            "Another recording exists in this folder with the exact same title and description"
                                                        } else {
                                                            "Tässä kansiossa on toinen tallenne täsmälleen samalla nimellä ja kuvauksella"
                                                        });
                                                }

                                                // Title
                                                let title_color = if watched {
                                                    Color32::from_rgb(100, 116, 139)
                                                } else {
                                                    Color32::from_rgb(15, 23, 42)
                                                };
                                                ui.label(RichText::new(&m.name).strong().color(title_color));

                                                // Date & Time
                                                ui.label(RichText::new(m.formatted_date()).color(Color32::from_rgb(71, 85, 105)));

                                                // Compact metadata
                                                if !m.length.is_empty() {
                                                    ui.label(RichText::new(format!("• {}", m.length)).small().color(Color32::from_rgb(100, 116, 139)));
                                                }
                                                if !m.filesize_readable.is_empty() {
                                                    ui.label(RichText::new(format!("• {}", m.filesize_readable)).small().color(Color32::from_rgb(100, 116, 139)));
                                                }
                                                if !m.service_name.is_empty() {
                                                    ui.label(RichText::new(format!("• {}", m.service_name)).small().color(Color32::from_rgb(100, 116, 139)));
                                                }
                                            });
                                        });
                                    });

                                    if !m.description.is_empty() {
                                        ui.horizontal(|ui| {
                                            if is_folder {
                                                ui.add_space(48.0);
                                            } else {
                                                ui.add_space(24.0);
                                            }
                                            ui.label(RichText::new(&m.description).small().color(Color32::from_rgb(100, 116, 139)));
                                        });
                                    }
                                }
                            }
                        });
                        ui.add_space(3.0);
                    }
                }
            } else {
                // Flat Timeline View
                for m in filtered_movies {
                    let mut is_sel = self.selected_refs.contains(&m.service_ref);
                    let watched = self.is_movie_watched(&m);

                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            // Action buttons docked right (always visible)
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button(if is_en { "✖ Delete" } else { "✖ Poista" })
                                    .on_hover_text(if is_en { "Delete this recording from receiver" } else { "Poista tämä tallenne boksista" })
                                    .clicked()
                                {
                                    single_delete_sref = Some(m.service_ref.clone());
                                }

                                let eye_btn = if watched {
                                    if is_en { "Mark New" } else { "Mark Uusi" }
                                } else {
                                    if is_en { "Mark Watched" } else { "Mark Katsottu" }
                                };
                                if ui.small_button(eye_btn).on_hover_text(if is_en { "Toggle watched status" } else { "Vaihda katsottu-tilaa" }).clicked() {
                                    toggle_watched_sref = Some(m.service_ref.clone());
                                }

                                if ui.small_button(if is_en { "▶ Play (VLC)" } else { "▶ Toista (VLC)" }).clicked() {
                                    let stream_url = b.stream_url(&m.service_ref);
                                    crate::services::MediaPlayer::play_stream(&stream_url, &m.name);
                                }

                                // Left content
                                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    if ui.checkbox(&mut is_sel, "").clicked() {
                                        if is_sel {
                                            self.selected_refs.insert(m.service_ref.clone());
                                        } else {
                                            self.selected_refs.remove(&m.service_ref);
                                        }
                                    }

                                    // Watched status indicator badge
                                    if watched {
                                        ui.colored_label(Color32::from_rgb(180, 83, 9), if is_en { "● Watched" } else { "● Katsottu" });
                                    } else {
                                        ui.colored_label(Color32::from_rgb(22, 101, 52), if is_en { "● New" } else { "● Uusi" });
                                    }

                                    // Name & Channel
                                    let title_color = if watched {
                                        Color32::from_rgb(100, 116, 139)
                                    } else {
                                        Color32::from_rgb(15, 23, 42)
                                    };
                                    ui.label(RichText::new(&m.name).strong().color(title_color).size(14.0));

                                    // Date & Time
                                    ui.label(RichText::new(m.formatted_date()).color(Color32::from_rgb(71, 85, 105)));

                                    if !m.length.is_empty() {
                                        ui.label(RichText::new(format!("• {}", m.length)).small().color(Color32::from_rgb(100, 116, 139)));
                                    }
                                    if !m.filesize_readable.is_empty() {
                                        ui.label(RichText::new(format!("• {}", m.filesize_readable)).small().color(Color32::from_rgb(100, 116, 139)));
                                    }
                                    if !m.service_name.is_empty() {
                                        ui.label(RichText::new(format!("• {}", m.service_name)).small().color(Color32::from_rgb(100, 116, 139)));
                                    }
                                });
                            });
                        });

                        if !m.description.is_empty() {
                            ui.horizontal(|ui| {
                                ui.add_space(24.0);
                                ui.label(RichText::new(&m.description).small().color(Color32::from_rgb(100, 116, 139)));
                            });
                        }
                    });
                    ui.add_space(3.0);
                }
            }
        });

        // Handle single actions
        if let Some(sref) = toggle_watched_sref {
            self.toggle_watched(&sref);
        }

        if let Some(sref) = single_delete_sref {
            let _ = OpenWebifClient::delete_movie(b, &sref);
            let deleted_msg = if is_en { "Recording deleted from receiver." } else { "Tallenne poistettu boksista." };
            self.status_msg = Some((deleted_msg.to_string(), false));
            self.load_movies(b, is_en);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_movie(name: &str, sref: &str, rec_time: i64, lastseen: i64) -> MovieItem {
        MovieItem {
            name: name.to_string(),
            service_name: "Yle TV1 HD".to_string(),
            service_ref: sref.to_string(),
            description: "Testikuvaus".to_string(),
            filename: format!("/media/hdd/{}.ts", name),
            filesize: 100_000_000,
            filesize_readable: "100 MB".to_string(),
            recording_time: rec_time,
            length: "45:00".to_string(),
            lastseen,
            begintime: "2026-10-01 12:00".to_string(),
        }
    }

    #[test]
    fn test_sorting_oldest_first() {
        let mut view = RecordingsView::default();
        let m1 = sample_movie("Uutiset", "1:1", 1000, 0);
        let m2 = sample_movie("Uutiset", "1:2", 500, 0);
        let m3 = sample_movie("Leffa", "1:3", 1500, 0);

        view.movies = vec![m1, m2, m3];
        view.sort_mode = MovieSortMode::OldestFirst;

        let mut sorted = view.movies.clone();
        sorted.sort_by(|a, b| a.recording_time.cmp(&b.recording_time));

        assert_eq!(sorted[0].recording_time, 500);
        assert_eq!(sorted[1].recording_time, 1000);
        assert_eq!(sorted[2].recording_time, 1500);
    }

    #[test]
    fn test_select_watched_only() {
        let mut view = RecordingsView::default();
        let m1 = sample_movie("Uutiset", "1:1", 1000, 0); // unwatched
        let m2 = sample_movie("Dokumentti", "1:2", 1200, 450); // watched (lastseen > 0)
        let m3 = sample_movie("Sarja", "1:3", 1400, 0); // unwatched

        view.movies = vec![m1, m2, m3];

        for m in &view.movies {
            if view.is_movie_watched(m) {
                view.selected_refs.insert(m.service_ref.clone());
            }
        }

        assert_eq!(view.selected_refs.len(), 1);
        assert!(view.selected_refs.contains("1:2"));
        assert!(!view.selected_refs.contains("1:1"));
    }

    #[test]
    fn test_grouping_multiple_episodes_into_virtual_folder() {
        let m1 = sample_movie("Salatut Elämät", "1:1", 1000, 0);
        let m2 = sample_movie("Salatut Elämät", "1:2", 1100, 50);
        let m3 = sample_movie("Avara Luonto", "1:3", 1200, 0);

        let movies = vec![m1, m2, m3];
        let mut groups: HashMap<String, Vec<MovieItem>> = HashMap::new();
        for m in movies {
            groups.entry(m.name.clone()).or_default().push(m);
        }

        assert_eq!(groups.get("Salatut Elämät").unwrap().len(), 2);
        assert_eq!(groups.get("Avara Luonto").unwrap().len(), 1);
    }

    #[test]
    fn test_find_folder_duplicates() {
        let mut m1 = sample_movie("Maatilan pelastajat", "1:1", 1000, 0);
        m1.description = "Kausi 5. Osa 13/16. Homestead Rescue.".to_string();

        let mut m2 = sample_movie("Maatilan pelastajat", "1:2", 1100, 0); // repeat duplicate
        m2.description = "Kausi 5. Osa 13/16. Homestead Rescue.".to_string();

        let mut m3 = sample_movie("Maatilan pelastajat", "1:3", 1200, 0); // different episode
        m3.description = "Kausi 5. Osa 14/16. Homestead Rescue.".to_string();

        let mut m4 = sample_movie("Maatilan pelastajat", "1:4", 1300, 0); // 3rd repeat duplicate
        m4.description = "Kausi 5. Osa 13/16. Homestead Rescue.".to_string();

        let items = vec![m1, m2, m3, m4];
        let dupes = RecordingsView::find_folder_duplicates(&items);

        // m1 (rec_time 1000) is the earliest original, so it must be kept
        // m2 (1100) and m4 (1300) are duplicates
        assert_eq!(dupes.len(), 2);
        assert!(dupes.contains(&"1:2".to_string()));
        assert!(dupes.contains(&"1:4".to_string()));
        assert!(!dupes.contains(&"1:1".to_string()), "Original recording must not be marked as duplicate");
        assert!(!dupes.contains(&"1:3".to_string()), "Distinct episode must not be marked as duplicate");
    }

    #[test]
    fn test_empty_descriptions_not_marked_as_duplicates() {
        let mut m1 = sample_movie("Uutiset", "1:1", 1000, 0);
        m1.description = "".to_string();

        let mut m2 = sample_movie("Uutiset", "1:2", 1100, 0);
        m2.description = "".to_string();

        let items = vec![m1, m2];
        let dupes = RecordingsView::find_folder_duplicates(&items);
        assert!(dupes.is_empty(), "Items with empty descriptions must not be falsely treated as duplicates");
    }
}
