use egui::{Color32, RichText, Ui};
use crate::models::EnigmaBox;
use crate::i18n::Language;

pub struct SupportView;

impl Default for SupportView {
    fn default() -> Self {
        Self
    }
}

impl SupportView {
    pub fn render(
        &mut self,
        ui: &mut Ui,
        _active_box: Option<&EnigmaBox>,
        _lang: Language,
        autostart_menu: &mut bool,
        keep_menu_on_exit: &mut bool,
    ) -> bool {
        let mut changed = false;

        ui.heading("ℹ Tietoja & Asetukset");
        ui.add_space(8.0);

        ui.group(|ui| {
            ui.label(RichText::new("EnigmaSuite V2").size(20.0).strong().color(Color32::from_rgb(59, 130, 246)));
            ui.label(RichText::new(format!("Versio {} (Rust Native)", env!("CARGO_PKG_VERSION"))).size(13.0).color(Color32::GRAY));
            ui.label("Kehittäjä: Niko Pietinen");
            ui.add_space(6.0);
            ui.label("EnigmaSuite on moderni, huippunopea ja monialustainen hallintasovellus Enigma2-digibokseille (OpenATV, VTi, OpenPLi, PurE2 jne.).");
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                if ui.button("🌐 Avaa GitHub-sivu").clicked() {
                    let _ = open::that("https://github.com/pietini69/EnigmaSuite");
                }
                if ui.button("📖 OpenWebif API -ohjeistus").clicked() {
                    let _ = open::that("https://github.com/E2OpenPlugins/e2openplugin-OpenWebif/wiki/OpenWebif-API-documentation");
                }
            });
        });

        ui.add_space(12.0);

        ui.group(|ui| {
            ui.strong("Menupalkkisovellus (EnigmaMenu) -integraatio:");
            ui.add_space(4.0);
            ui.label("EnigmaMenu on EnigmaSuiten nopea menupalkki- ja ilmaisinaluesovellus, josta näet heti nykyisen lähetyksen, pikavalmiustilan, EPG:n ja kaukosäätimen.");
            ui.add_space(6.0);

            if ui.checkbox(autostart_menu, "Käynnistä EnigmaMenu automaattisesti taustalle EnigmaSuiten avautuessa").changed() {
                changed = true;
            }
            if ui.checkbox(keep_menu_on_exit, "Pidä EnigmaMenu käynnissä menupalkissa, kun EnigmaSuite suljetaan").changed() {
                changed = true;
            }
        });

        ui.add_space(12.0);

        ui.group(|ui| {
            ui.strong("Pikaohjeet ja vinkit:");
            ui.add_space(4.0);
            ui.label("• Yhteyden muodostus: Varmista, että vastaanottimen OpenWebif-laajennus on päällä ja samaan lähiverkkoon yhdistetty.");
            ui.label("• Suoratoisto: Suoratoistopainikkeet (VLC) avaavat suoran striimin suoraan oletusmediasoittimellasi.");
            ui.label("• Asetusten synkronointi: Voit verrata ja kloonata kanavat sekä asetukset kahden boksin välillä vaivattomasti.");
            ui.label("• Käynnistyskuva & FFmpeg: MVI-käynnistyskuvien muuntaminen (Bootlogo) edellyttää FFmpeg-työkalua tietokoneellasi. Asenna FFmpeg macOS:llä komennolla 'brew install ffmpeg' tai Windowsissa lataamalla ffmpeg.exe koneelle (aseta PATH-ympäristömuuttujaan tai kopioi EnigmaSuiten viereen).");
            ui.label("• Ohjelmisto (Distro) & Käynnistyskuvat: VTi käyttää kansiota /usr/share/vuplus-bootlogo. Muut jakelut (OpenATV, PurE2) käyttävät /etc/enigma2 (joka säilyy ohjelmistopäivityksissä) tai /usr/share/enigma2 (OpenPLi, OpenViX).");
            ui.label("• Turvallisuus: Kaikki tiedot tallennetaan paikallisesti koneellesi ilman pilvipalveluita.");

            ui.add_space(6.0);
            if let Some(p) = crate::services::BootlogoService::find_ffmpeg() {
                ui.label(RichText::new(format!("✓ FFmpeg-moottori käytettävissä: {}", p.display())).color(Color32::from_rgb(22, 163, 74)).small());
            } else {
                ui.label(RichText::new("⚠ FFmpeg-työkalua ei löytynyt tietokoneeltasi. Asenna FFmpeg ('brew install ffmpeg'), jotta käynnistyskuvien MVI-muunnos toimii!").color(Color32::from_rgb(217, 119, 6)).small());
            }
        });

        changed
    }
}
