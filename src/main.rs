#![windows_subsystem = "windows"]

mod apo;
mod audio;
mod hotkey;
mod i18n;
mod reg;
mod settings;

use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use audio::{Mode, Shared, Source};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind,
    Vec2,
};
use i18n::{Lang, Tr};

const ACCENT: Color32 = Color32::from_rgb(255, 140, 40);
const LEFT_COL: Color32 = Color32::from_rgb(70, 150, 255);
const RIGHT_COL: Color32 = Color32::from_rgb(255, 80, 90);
const GOOD: Color32 = Color32::from_rgb(90, 210, 120);
const WARN: Color32 = Color32::from_rgb(255, 200, 80);

/// Depois de parar um teste, a saída de áudio fica aberta mais um pouco e então é fechada.
const AUDIO_LINGER: Duration = Duration::from_millis(700);

fn main() -> eframe::Result {
    let demo = std::env::args().any(|a| a == "--demo");
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Fone FPS")
        .with_inner_size([1020.0, 820.0])
        .with_min_inner_size([900.0, 600.0])
        .with_icon(egui::IconData {
            rgba: include_bytes!("../assets/icon-128.rgba").to_vec(),
            width: 128,
            height: 128,
        });
    if demo {
        viewport = viewport.with_position([12.0, 12.0]);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native("Fone FPS", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

/// Mensagem da barra de status. Guardada como "o que aconteceu" para trocar de idioma junto.
enum Status {
    None,
    TestOut(String),
    SwapOn,
    SwapOff,
    Preset(usize),
    Eq,
    EqReset,
    Balance,
    Pending,
    NotInstalled,
    Restarting,
    HotkeySet(u32),
    HotkeyBusy(u32),
    Error(String),
}

struct App {
    shared: Arc<Shared>,
    engine: Option<audio::Engine>,
    idle_since: Option<Instant>,
    cue_until: Option<Instant>,
    devices: Vec<audio::DeviceInfo>,
    /// Saída que o teste usa agora (None = padrão do Windows), resolvida a partir de settings.output.
    selected_device: Option<String>,
    auto_device_name: Option<String>,

    apo: apo::ApoState,
    apo_checked: bool,
    apo_installed: bool,
    apo_endpoints: Vec<apo::Endpoint>,
    apo_watch: Arc<Mutex<Option<(bool, Vec<apo::Endpoint>)>>>,
    /// ID da saída padrão do Windows na última verificação
    default_id: Option<String>,
    last_apply: Instant,
    watching: Arc<AtomicBool>,
    show_setup: bool,
    setup_prompted: bool,
    setup_msg: Option<(String, Color32)>,
    setup_targets: Vec<apo::Endpoint>,
    auto_setup_at: Option<Instant>,
    auto_failed: bool,
    auto_done: bool,
    eq_dirty: bool,
    bal_dirty: bool,

    settings: settings::Settings,
    hotkey: Option<hotkey::Hotkey>,
    hotkey_hits: Arc<AtomicU32>,
    capturing_key: bool,
    hotkey_check_at: Option<Instant>,
    swap_flash: Option<Instant>,
    unfocused_since: Option<Instant>,
    trimmed: bool,

    status: Status,
    demo: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let settings = settings::Settings::load();
        let mut app = Self {
            shared: Shared::new(),
            engine: None,
            idle_since: None,
            cue_until: None,
            devices: audio::list_output_devices(),
            selected_device: None,
            auto_device_name: None,
            apo: apo::load(),
            apo_checked: false,
            apo_installed: false,
            apo_endpoints: Vec::new(),
            default_id: None,
            last_apply: Instant::now(),
            apo_watch: Arc::new(Mutex::new(None)),
            watching: Arc::new(AtomicBool::new(false)),
            show_setup: false,
            setup_prompted: false,
            setup_msg: None,
            setup_targets: Vec::new(),
            auto_setup_at: None,
            auto_failed: false,
            auto_done: false,
            eq_dirty: false,
            bal_dirty: false,
            settings,
            hotkey: None,
            hotkey_hits: Arc::new(AtomicU32::new(0)),
            capturing_key: false,
            hotkey_check_at: None,
            swap_flash: None,
            unfocused_since: None,
            trimmed: false,
            status: Status::None,
            demo: false,
        };
        app.resolve_output();
        app.setup_demo();
        if !app.demo {
            app.start_watch(cc.egui_ctx.clone());
            let hits = app.hotkey_hits.clone();
            let ctx = cc.egui_ctx.clone();
            app.hotkey = Some(hotkey::Hotkey::spawn(app.settings.hotkey_vk, move || {
                hits.fetch_add(1, Ordering::Relaxed);
                ctx.request_repaint();
            }));
            if !app.hotkey.as_ref().is_some_and(|h| h.ok()) {
                app.status = Status::HotkeyBusy(app.settings.hotkey_vk);
            }
        }
        app
    }

    fn tr(&self) -> &'static Tr {
        self.settings.lang.t()
    }

    fn li(&self) -> usize {
        match self.settings.lang {
            Lang::Pt => 0,
            Lang::En => 1,
        }
    }

    /// Modo de demonstração para prints: `--demo <modo> <preset> <inverter 0|1> <pt|en>`.
    /// Fica mudo, finge o Equalizer APO ativo e não grava nada no disco.
    fn setup_demo(&mut self) {
        let args: Vec<String> = std::env::args().collect();
        let Some(pos) = args.iter().position(|a| a == "--demo") else {
            return;
        };
        let arg = |i: usize| args.get(pos + i).map(String::as_str).unwrap_or("");
        let mode = match arg(1) {
            "left" => Mode::Left,
            "right" => Mode::Right,
            "center" => Mode::Center,
            "orbit" => Mode::Orbit,
            "sweep" => Mode::SweepLR,
            a => a.parse::<f32>().map(Mode::Fixed).unwrap_or(Mode::Fixed(315.0)),
        };
        let preset = arg(2).parse::<usize>().ok().filter(|i| *i < apo::PRESETS.len());
        self.demo = true;
        self.settings.lang = Lang::from_code(arg(4)).unwrap_or(Lang::En);
        self.settings.hotkey_vk = hotkey::DEFAULT_VK;
        self.apo = apo::ApoState {
            swap: arg(3) == "1",
            gains: preset.map(|i| apo::PRESETS[i].gains).unwrap_or([0.0; 10]),
            preset,
            bal: [3.0, 0.0],
        };
        self.apo_checked = true;
        self.apo_installed = true;
        self.apo_endpoints = vec![apo::Endpoint {
            guid: "demo".into(),
            connector: "Headphones".into(),
            device: "USB Headset".into(),
            form_factor: 3,
            apo: true,
        }];
        self.settings.output = "auto".into();
        self.auto_device_name = Some("Headphones (USB Headset)".into());
        self.status = Status::TestOut("Headphones (USB Headset)".into());
        let mut p = self.shared.params.lock().unwrap();
        p.mode = mode;
        p.source = Source::Footsteps;
        p.volume = 0.6;
        p.mute = true;
    }

    /// Automático = a saída padrão do Windows: é nela que os jogos e o Discord tocam.
    fn resolve_output(&mut self) {
        self.default_id = audio::default_output_id();
        self.selected_device = match self.settings.output.as_str() {
            "auto" | "default" => None,
            id => self.devices.iter().find(|d| d.id == id).map(|d| d.id.clone()),
        };
        if !self.demo {
            let def = self.default_id.clone();
            self.auto_device_name = def.and_then(|id| self.devices.iter().find(|d| d.id == id).map(|d| d.name.clone()));
        }
    }

    /// GUID da saída que está em uso (a escolhida no teste, ou a padrão do Windows).
    fn output_guid(&self) -> Option<String> {
        self.selected_device.as_deref().or(self.default_id.as_deref()).and_then(apo::guid_of)
    }

    fn output_endpoint(&self) -> Option<&apo::Endpoint> {
        let g = self.output_guid()?;
        self.apo_endpoints.iter().find(|e| e.guid == g)
    }

    /// Lê de novo (rápido, direto no registro) onde o Equalizer APO está ativo.
    fn refresh_apo(&mut self) {
        if self.demo {
            return;
        }
        self.apo_installed = apo::is_installed();
        self.apo_endpoints = if self.apo_installed { apo::endpoints() } else { Vec::new() };
        self.apo_checked = true;
    }

    fn params(&self) -> audio::Params {
        *self.shared.params.lock().unwrap()
    }

    fn set_mode(&self, mode: Mode) {
        self.shared.params.lock().unwrap().mode = mode;
    }

    /// Pronto = o Equalizer APO está ativo na saída em uso (senão nada muda no que você ouve).
    fn apo_ready(&self) -> bool {
        if !self.apo_installed {
            return false;
        }
        match self.output_endpoint() {
            Some(e) => e.apo,
            None => self.apo_endpoints.iter().any(|e| e.apo),
        }
    }

    fn apo_labels(&self) -> String {
        let v: Vec<String> = self.apo_endpoints.iter().filter(|e| e.apo).map(apo::Endpoint::label).collect();
        v.join(", ")
    }

    /// Verifica o Equalizer APO numa thread enquanto a ativação está aberta.
    fn start_watch(&self, ctx: egui::Context) {
        if self.watching.swap(true, Ordering::Relaxed) {
            return;
        }
        let slot = self.apo_watch.clone();
        let watching = self.watching.clone();
        std::thread::spawn(move || {
            loop {
                let installed = apo::is_installed();
                let eps = if installed { apo::endpoints() } else { Vec::new() };
                *slot.lock().unwrap() = Some((installed, eps));
                ctx.request_repaint();
                std::thread::sleep(Duration::from_secs(2));
                if !watching.load(Ordering::Relaxed) {
                    break;
                }
            }
            watching.store(false, Ordering::Relaxed);
        });
    }

    fn apply_apo(&mut self, ok: Status, ctx: &egui::Context) {
        if self.demo {
            self.status = ok;
            return;
        }
        match apo::apply(&self.apo) {
            Ok(()) if self.apo_ready() => self.status = ok,
            Ok(()) => {
                self.status = if self.apo_installed { Status::Pending } else { Status::NotInstalled };
                if !self.setup_prompted {
                    self.open_setup(ctx);
                }
            }
            Err(e) => self.status = Status::Error(self.apo_err(e)),
        }
    }

    fn apo_err(&self, e: apo::ApoErr) -> String {
        let tr = self.tr();
        match e {
            apo::ApoErr::Write(m) => format!("{}: {m}", tr.err_write),
            apo::ApoErr::Denied => tr.err_denied.into(),
            apo::ApoErr::NoSelector => tr.err_no_selector.into(),
            apo::ApoErr::Elevation(c) => format!("{} ({c}).", tr.err_elevation),
        }
    }

    fn open_setup(&mut self, ctx: &egui::Context) {
        self.show_setup = true;
        self.setup_prompted = true;
        if self.auto_setup_at.is_none() {
            self.setup_msg = None;
            self.auto_failed = false;
            self.refresh_apo();
            let g = self.output_guid();
            self.setup_targets = apo::setup_targets(&self.apo_endpoints, g.as_deref());
        }
        self.start_watch(ctx.clone());
    }

    fn toggle_swap(&mut self, ctx: &egui::Context) {
        self.apo.swap = !self.apo.swap;
        self.swap_flash = Some(Instant::now());
        let st = if self.apo.swap { Status::SwapOn } else { Status::SwapOff };
        self.apply_apo(st, ctx);
    }

    fn open_engine(&mut self) {
        let engine = audio::Engine::new(self.shared.clone(), self.selected_device.as_deref());
        match &engine.error {
            Some(e) => {
                self.status = Status::Error(format!("{}: {e}", self.tr().err_audio));
                self.set_mode(Mode::Off);
                self.engine = None;
            }
            None => {
                if !self.demo && !matches!(self.params().mode, Mode::Cue(_)) {
                    self.status = Status::TestOut(engine.device_name.clone());
                }
                self.engine = Some(engine);
            }
        }
    }

    fn status_line(&self) -> (String, Color32) {
        let tr = self.tr();
        match &self.status {
            Status::None => (String::new(), GOOD),
            Status::TestOut(d) => (format!("{}: {d}", tr.st_test_out), GOOD),
            Status::SwapOn => (tr.st_swap_on.into(), GOOD),
            Status::SwapOff => (tr.st_swap_off.into(), GOOD),
            Status::Preset(i) => (format!("{}: {}", tr.st_preset, apo::PRESETS[*i].name[self.li()]), GOOD),
            Status::Eq => (tr.st_eq.into(), GOOD),
            Status::EqReset => (tr.st_eq_reset.into(), GOOD),
            Status::Balance => (tr.st_balance.into(), GOOD),
            Status::Pending => (tr.st_pending.into(), WARN),
            Status::NotInstalled => (tr.st_not_installed.into(), WARN),
            Status::Restarting => (tr.st_restarting.into(), GOOD),
            Status::HotkeySet(vk) => (format!("{}: {}", tr.st_hotkey, hotkey::name(*vk)), GOOD),
            Status::HotkeyBusy(vk) => (format!("{} {}", hotkey::name(*vk), tr.hotkey_busy), WARN),
            Status::Error(e) => (e.clone(), RIGHT_COL),
        }
    }
}

impl eframe::App for App {
    /// Roda também com a janela minimizada (quando o atalho pede um repaint).
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // atalho global
        let hits = self.hotkey_hits.swap(0, Ordering::Relaxed);
        if hits % 2 == 1 {
            self.toggle_swap(ctx);
            if self.settings.cue && self.params().mode == Mode::Off {
                self.set_mode(Mode::Cue(self.apo.swap));
                self.cue_until = Some(Instant::now() + Duration::from_millis(350));
            }
        }
        if let Some(t) = self.hotkey_check_at {
            if Instant::now() >= t {
                self.hotkey_check_at = None;
                if let Some(h) = &self.hotkey {
                    self.status = if h.ok() { Status::HotkeySet(h.vk()) } else { Status::HotkeyBusy(h.vk()) };
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
        }

        // resultado da verificação do Equalizer APO
        let watched = self.apo_watch.lock().unwrap().take();
        if let Some((installed, eps)) = watched {
            let was_ready = self.apo_ready();
            let first = !self.apo_checked;
            self.apo_checked = true;
            self.apo_installed = installed;
            self.apo_endpoints = eps;
            if self.apo_ready() && !was_ready && !first {
                // acabou de ser ativado: grava a configuração atual para já valer
                self.apply_apo(Status::None, ctx);
            }
            if first && !self.apo_ready() {
                self.open_setup(ctx);
            } else if !self.show_setup {
                self.watching.store(false, Ordering::Relaxed);
            }
        }

        // ativação automática rodando como administrador
        if let Some(at) = self.auto_setup_at {
            match apo::auto_setup_result() {
                Some(true) => {
                    self.auto_setup_at = None;
                    self.auto_done = true;
                    self.start_watch(ctx.clone());
                }
                Some(false) => {
                    self.auto_setup_at = None;
                    self.auto_failed = true;
                }
                None if at.elapsed() > Duration::from_secs(90) => {
                    self.auto_setup_at = None;
                    self.auto_failed = true;
                }
                None => ctx.request_repaint_after(Duration::from_secs(1)),
            }
        }

        // bipe do atalho
        if self.cue_until.is_some_and(|t| Instant::now() >= t) {
            self.cue_until = None;
            if matches!(self.params().mode, Mode::Cue(_)) {
                self.set_mode(Mode::Off);
            }
        } else if self.cue_until.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        // a saída de áudio só existe enquanto algo toca
        if self.params().mode != Mode::Off {
            self.idle_since = None;
            if self.engine.is_none() {
                self.open_engine();
            }
        } else if self.engine.is_some() {
            let since = *self.idle_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= AUDIO_LINGER {
                self.engine = None;
                self.idle_since = None;
            } else {
                ctx.request_repaint_after(AUDIO_LINGER);
            }
        }

        // Em segundo plano (durante a partida) devolve ao Windows a memória que não está em uso.
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        if focused {
            if self.unfocused_since.is_some() || self.trimmed {
                // voltou para o app: a saída padrão do Windows pode ter mudado
                let was_ready = self.apo_ready();
                self.resolve_output();
                self.refresh_apo();
                if self.apo_ready() && !was_ready {
                    self.apply_apo(Status::None, ctx);
                }
            }
            self.unfocused_since = None;
            self.trimmed = false;
        } else if !self.trimmed && self.engine.is_none() {
            let since = *self.unfocused_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_millis(1500) {
                trim_memory();
                self.trimmed = true;
            } else {
                ctx.request_repaint_after(Duration::from_millis(1600));
            }
        }

        // EQ e volume por lado valem enquanto você arrasta (no máximo ~8 gravações por segundo)
        if self.eq_dirty || self.bal_dirty {
            let dragging = ctx.input(|i| i.pointer.any_down());
            if !dragging || self.last_apply.elapsed() >= Duration::from_millis(120) {
                let st = if self.bal_dirty { Status::Balance } else { Status::Eq };
                self.eq_dirty = false;
                self.bal_dirty = false;
                self.last_apply = Instant::now();
                self.apply_apo(st, ctx);
            } else {
                ctx.request_repaint_after(Duration::from_millis(125));
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = self.params();
        let playing = !matches!(p.mode, Mode::Off | Mode::Cue(_));
        if playing {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        if self.capturing_key {
            self.capture_key(&ctx);
        }
        if self.show_setup {
            self.setup_window(&ctx);
        }
        let tr = self.tr();
        let li = self.li();

        egui::Panel::bottom("status").resizable(false).show(ui, |ui| {
            ui.add_space(4.0);
            let (text, col) = self.status_line();
            ui.label(RichText::new(text).color(col));
            ui.add_space(2.0);
        });

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                self.header(ui, tr);
                self.apo_bar(ui, tr);
                ui.add_space(8.0);

                let swap_on = self.apo.swap;
                let swap_active = swap_on && self.apo_ready();

                ui.columns(2, |cols| {
                    let ui = &mut cols[0];
                    card(ui, tr.side_test, |ui| {
                        if swap_on {
                            let (txt, col) =
                                if swap_active { (tr.swap_note_on, GOOD) } else { (tr.swap_note_pending, WARN) };
                            egui::Frame::new()
                                .fill(Color32::from_gray(36))
                                .inner_margin(6.0)
                                .corner_radius(4.0)
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(RichText::new(txt).color(col));
                                });
                            ui.add_space(4.0);
                        }
                        ui.horizontal(|ui| {
                            let mut src = p.source;
                            ui.selectable_value(&mut src, Source::Pulses, tr.noise);
                            ui.selectable_value(&mut src, Source::Footsteps, tr.footsteps);
                            ui.selectable_value(&mut src, Source::Beep, tr.beep);
                            if src != p.source {
                                self.shared.params.lock().unwrap().source = src;
                            }
                            ui.add_space(12.0);
                            ui.label(tr.volume);
                            let mut vol = p.volume;
                            if ui.add(egui::Slider::new(&mut vol, 0.0..=1.0).show_value(false)).changed() {
                                self.shared.params.lock().unwrap().volume = vol;
                            }
                        });
                        ui.add_space(6.0);
                        let w = (ui.available_width() - 16.0) / 3.0;
                        let (lt, rt) = if swap_active { (tr.left_swapped, tr.right_swapped) } else { (tr.left, tr.right) };
                        ui.horizontal(|ui| {
                            for (txt, m, col) in
                                [(lt, Mode::Left, LEFT_COL), (tr.center, Mode::Center, ACCENT), (rt, Mode::Right, RIGHT_COL)]
                            {
                                if big_button(ui, txt, p.mode == m, col, w).clicked() {
                                    self.set_mode(if p.mode == m { Mode::Off } else { m });
                                }
                            }
                        });
                        ui.add_space(6.0);
                        let levels = if !playing {
                            (0.0, 0.0)
                        } else if self.demo {
                            demo_levels(p.mode, self.shared.angle())
                        } else {
                            self.shared.levels()
                        };
                        level_meters(ui, levels, swap_active, tr);
                    });

                    card(ui, tr.spatial_test, |ui| {
                        let w = (ui.available_width() - 16.0) / 3.0;
                        ui.horizontal(|ui| {
                            if big_button(ui, tr.sweep, p.mode == Mode::SweepLR, ACCENT, w).clicked() {
                                self.set_mode(if p.mode == Mode::SweepLR { Mode::Off } else { Mode::SweepLR });
                            }
                            if big_button(ui, tr.orbit, p.mode == Mode::Orbit, ACCENT, w).clicked() {
                                self.set_mode(if p.mode == Mode::Orbit { Mode::Off } else { Mode::Orbit });
                            }
                            if big_button(ui, tr.stop, false, ACCENT, w).clicked() {
                                self.set_mode(Mode::Off);
                            }
                        });
                        ui.add_space(6.0);
                        ui.vertical_centered(|ui| {
                            if let Some(angle) = radar(ui, &self.shared, playing, swap_active, tr) {
                                self.set_mode(Mode::Fixed(angle));
                            }
                        });
                    });

                    let ui = &mut cols[1];
                    card(ui, tr.swap, |ui| {
                        if self.swap_widget(ui, tr) {
                            self.toggle_swap(&ctx);
                        }
                        ui.add_space(4.0);
                        if ui.checkbox(&mut self.settings.cue, tr.cue).changed() {
                            self.settings.save();
                        }
                    });

                    card(ui, tr.eq, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (i, preset) in apo::PRESETS.iter().enumerate() {
                                let active = self.apo.preset == Some(i);
                                let rt = RichText::new(preset.name[li]).size(14.0);
                                let btn = if active {
                                    egui::Button::new(rt.color(Color32::BLACK).strong()).fill(ACCENT)
                                } else {
                                    egui::Button::new(rt)
                                };
                                if ui.add(btn.min_size(Vec2::new(0.0, 30.0))).on_hover_text(preset.desc[li]).clicked() {
                                    self.apo.gains = preset.gains;
                                    self.apo.preset = Some(i);
                                    self.apply_apo(Status::Preset(i), &ctx);
                                }
                            }
                        });
                        ui.add_space(8.0);
                        self.eq_sliders(ui);
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let reset = egui::Button::new(RichText::new(tr.reset_eq).size(15.0).strong())
                                .min_size(Vec2::new(150.0, 32.0));
                            if ui.add(reset).clicked() {
                                self.apo.gains = [0.0; 10];
                                self.apo.preset = None;
                                self.eq_dirty = false;
                                self.apply_apo(Status::EqReset, &ctx);
                            }
                            // atalhos do Equalizer APO, discretos, no mesmo rodapé do cartão
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let small = |t: &str| egui::Button::new(RichText::new(t).size(12.0)).frame(false);
                                if ui.add(small(tr.open_folder)).clicked() {
                                    apo::open_config_folder();
                                }
                                if self.apo_installed && ui.add(small(tr.open_selector)).clicked() {
                                    if let Err(e) = apo::open_configurator() {
                                        self.status = Status::Error(self.apo_err(e));
                                    }
                                }
                            });
                        });
                    });
                });
                self.balance_card(ui, tr, swap_active, &ctx);
            });
        });
    }
}

impl App {
    /// Volume extra de cada lado. Segue o conteúdo: com a inversão valendo,
    /// o controle "esquerdo" mexe no ouvido direito (onde o esquerdo toca).
    fn balance_card(&mut self, ui: &mut egui::Ui, tr: &'static Tr, swap_active: bool, ctx: &egui::Context) {
        card(ui, tr.balance, |ui| {
            let (ln, rn) = if swap_active {
                (tr.bal_left_swapped, tr.bal_right_swapped)
            } else {
                (tr.bal_left, tr.bal_right)
            };
            let slider_w = ((ui.available_width() - 620.0) / 2.0).max(100.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().slider_width = slider_w;
                for (i, name, col) in [(0, ln, LEFT_COL), (1, rn, RIGHT_COL)] {
                    ui.add_sized([150.0, 20.0], egui::Label::new(RichText::new(name).strong().color(col)));
                    let resp = ui.add(
                        egui::Slider::new(&mut self.apo.bal[i], -12.0..=6.0)
                            .step_by(0.5)
                            .custom_formatter(|v, _| format!("{v:+.1} dB")),
                    );
                    if resp.changed() {
                        self.bal_dirty = true;
                    }
                    ui.add_space(8.0);
                }
                let even = egui::Button::new(RichText::new(tr.bal_even).strong()).min_size(Vec2::new(80.0, 26.0));
                if ui.add_enabled(self.apo.bal != [0.0; 2], even).clicked() {
                    self.apo.bal = [0.0; 2];
                    self.bal_dirty = false;
                    self.apply_apo(Status::Balance, ctx);
                }
            });
        });
    }

    fn header(&mut self, ui: &mut egui::Ui, tr: &'static Tr) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("FONE FPS").size(26.0).strong().color(ACCENT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // idioma
                for lang in [Lang::En, Lang::Pt] {
                    let label = if lang == Lang::En { "EN" } else { "PT" };
                    if ui.selectable_label(self.settings.lang == lang, label).clicked() && self.settings.lang != lang {
                        self.settings.lang = lang;
                        self.settings.save();
                    }
                }
                ui.add_space(10.0);

                // atalho
                let key_text = if self.capturing_key {
                    RichText::new(tr.press_key).color(Color32::BLACK)
                } else {
                    RichText::new(format!("{}: {}", tr.hotkey, hotkey::name(self.settings.hotkey_vk)))
                };
                let mut btn = egui::Button::new(key_text.strong());
                if self.capturing_key {
                    btn = btn.fill(ACCENT);
                }
                if ui.add(btn.min_size(Vec2::new(110.0, 24.0))).clicked() {
                    if self.capturing_key {
                        self.stop_capture(None);
                    } else {
                        self.capturing_key = true;
                        if let Some(h) = &self.hotkey {
                            h.set(0); // pausa o atalho atual para a tecla chegar até aqui
                        }
                    }
                }
                ui.add_space(10.0);

                // saída do teste
                let current = match self.settings.output.as_str() {
                    "auto" | "default" => match &self.auto_device_name {
                        Some(n) => format!("{}: {n}", tr.auto_output),
                        None => format!("{}: {}", tr.auto_output, tr.windows_default),
                    },
                    id => self
                        .devices
                        .iter()
                        .find(|d| d.id == id)
                        .map(|d| d.name.clone())
                        .unwrap_or_else(|| tr.windows_default.to_string()),
                };
                let before = self.settings.output.clone();
                let combo = egui::ComboBox::from_id_salt("device")
                    .selected_text(current)
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.settings.output, "auto".to_string(), tr.auto_output);
                        for d in &self.devices {
                            ui.selectable_value(&mut self.settings.output, d.id.clone(), &d.name);
                        }
                    });
                if combo.response.clicked() {
                    // atualiza a lista ao abrir (fone conectado depois de abrir o app)
                    self.devices = audio::list_output_devices();
                    self.resolve_output();
                    self.refresh_apo();
                }
                if before != self.settings.output {
                    self.settings.save();
                    self.resolve_output();
                    self.refresh_apo();
                    self.engine = None; // reabre na nova saída (na hora, se um teste estiver tocando)
                }
                ui.label(tr.output);
            });
        });
    }

    fn capture_key(&mut self, ctx: &egui::Context) {
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            if let egui::Event::Key { key, pressed: true, .. } = ev {
                if key == egui::Key::Escape {
                    self.stop_capture(None);
                    return;
                }
                if let Some(k) = hotkey::KEYS.iter().find(|k| k.0 == key) {
                    self.stop_capture(Some(k.1));
                    return;
                }
            }
        }
    }

    fn stop_capture(&mut self, vk: Option<u32>) {
        self.capturing_key = false;
        if let Some(vk) = vk {
            self.settings.hotkey_vk = vk;
            self.settings.save();
        }
        if let Some(h) = &self.hotkey {
            h.set(self.settings.hotkey_vk);
            self.hotkey_check_at = Some(Instant::now() + Duration::from_millis(80));
        }
    }

    fn apo_bar(&mut self, ui: &mut egui::Ui, tr: &'static Tr) {
        if !self.apo_checked {
            return;
        }
        ui.add_space(2.0);
        if self.apo_ready() {
            ui.label(
                RichText::new(format!("{}: {}", tr.apo_active, self.apo_labels()))
                    .color(GOOD)
                    .size(12.0),
            );
            return;
        }
        egui::Frame::new()
            .fill(Color32::from_rgb(60, 45, 10))
            .inner_margin(8.0)
            .corner_radius(6.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let dev = self.output_endpoint().map(apo::Endpoint::label).unwrap_or_default();
                    let msg = if self.apo_installed { tr.apo_inactive.replace("{dev}", &dev) } else { tr.apo_missing.to_string() };
                    ui.label(RichText::new(msg).color(WARN));
                    let btn = if self.apo_installed { tr.set_up } else { tr.download };
                    if ui.button(btn).clicked() {
                        let ctx = ui.ctx().clone();
                        self.open_setup(&ctx);
                    }
                });
            });
    }

    /// Fone desenhado: as conchas E e D trocam de lugar com animação ao inverter.
    /// Devolve true quando clicado.
    fn swap_widget(&mut self, ui: &mut egui::Ui, tr: &'static Tr) -> bool {
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 122.0), Sense::click());
        let swapped = self.apo.swap;
        let t = ui.ctx().animate_bool_with_time(egui::Id::unique("swap_anim"), swapped, 0.45);
        let e = t * t * (3.0 - 2.0 * t); // suavizado
        let painter = ui.painter_at(rect);

        let bg = mix(Color32::from_gray(32), Color32::from_rgb(22, 58, 34), e);
        let bg = if resp.hovered() { mix(bg, Color32::from_gray(60), 0.25) } else { bg };
        painter.rect_filled(rect, 10.0, bg);
        let border = mix(Color32::from_gray(70), GOOD, e);
        painter.rect_stroke(rect, 10.0, Stroke::new(1.5, border), StrokeKind::Inside);

        // brilho rápido logo após inverter
        if let Some(at) = self.swap_flash {
            let k = 1.0 - at.elapsed().as_secs_f32() / 0.6;
            if k > 0.0 {
                let col = if swapped { GOOD } else { Color32::from_gray(200) };
                painter.rect_stroke(
                    rect.shrink(1.0),
                    10.0,
                    Stroke::new(1.0 + 5.0 * k, col.gamma_multiply(k)),
                    StrokeKind::Inside,
                );
                ui.ctx().request_repaint();
            } else {
                self.swap_flash = None;
            }
        }

        // fone: arco + duas conchas que trocam de lado passando uma por cima da outra
        let gx = rect.left() + 95.0;
        let gy = rect.center().y + 12.0;
        let d = 50.0;
        let arc: Vec<Pos2> = (0..=24)
            .map(|i| {
                let a = PI * i as f32 / 24.0;
                Pos2::new(gx - d * a.cos(), gy - 12.0 - 46.0 * a.sin())
            })
            .collect();
        painter.add(Shape::line(arc, Stroke::new(5.0, Color32::from_gray(150))));
        let lift = (PI * e).sin() * 22.0;
        let cups = [
            (gx - d + 2.0 * d * e, gy - lift, LEFT_COL, tr.l),
            (gx + d - 2.0 * d * e, gy + lift, RIGHT_COL, tr.r),
        ];
        for (x, y, col, letter) in cups {
            let cup = Rect::from_center_size(Pos2::new(x, y), Vec2::new(32.0, 46.0));
            painter.rect_filled(cup, CornerRadius::same(12), col);
            painter.text(cup.center(), Align2::CENTER_CENTER, letter, FontId::proportional(20.0), Color32::BLACK);
        }

        // texto
        let tx = rect.left() + 190.0;
        let state = if swapped { tr.swapped } else { tr.normal };
        let col = if swapped { GOOD } else { Color32::from_gray(210) };
        painter.text(Pos2::new(tx, rect.center().y - 14.0), Align2::LEFT_CENTER, state, FontId::proportional(28.0), col);
        let key = hotkey::name(self.settings.hotkey_vk);
        let hint = if swapped { tr.click_to_undo } else { tr.click_to_swap }.replace("{key}", key);
        painter.text(
            Pos2::new(tx, rect.center().y + 20.0),
            Align2::LEFT_CENTER,
            hint,
            FontId::proportional(14.0),
            Color32::from_gray(150),
        );

        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp.clicked()
    }

    fn eq_sliders(&mut self, ui: &mut egui::Ui) {
        let band_w = (ui.available_width() / 10.0).floor();
        ui.spacing_mut().slider_width = 150.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for i in 0..10 {
                ui.allocate_ui(Vec2::new(band_w, 210.0), |ui| {
                    ui.vertical_centered(|ui| {
                        let g = self.apo.gains[i];
                        let col = if g > 0.05 {
                            GOOD
                        } else if g < -0.05 {
                            LEFT_COL
                        } else {
                            Color32::GRAY
                        };
                        ui.label(RichText::new(format!("{g:+.0}")).size(12.0).color(col));
                        let resp = ui.add(
                            egui::Slider::new(&mut self.apo.gains[i], -12.0..=12.0)
                                .vertical()
                                .step_by(0.5)
                                .show_value(false),
                        );
                        if resp.changed() {
                            self.apo.preset = None;
                            self.eq_dirty = true;
                        }
                        let f = apo::BANDS[i];
                        let name = if f >= 1000 { format!("{}k", f / 1000) } else { f.to_string() };
                        ui.label(RichText::new(name).size(12.0).weak());
                    });
                });
            }
        });
    }

    /// Ativação guiada do Equalizer APO.
    fn setup_window(&mut self, ctx: &egui::Context) {
        let tr = self.tr();
        let ready = self.apo_ready();
        egui::Modal::new(egui::Id::unique("apo_setup")).show(ctx, |ui| {
            ui.set_width(540.0);
            let primary = |text: &str, col: Color32| {
                egui::Button::new(RichText::new(text).size(16.0).strong().color(Color32::BLACK))
                    .fill(col)
                    .min_size(Vec2::new(170.0, 36.0))
            };
            if !self.apo_installed {
                ui.label(RichText::new(tr.m_install_title).size(20.0).strong().color(ACCENT));
                ui.add_space(6.0);
                ui.label(tr.m_install_body);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.add(primary(tr.download, ACCENT)).clicked() {
                        apo::open_url(apo::DOWNLOAD_URL);
                    }
                    if ui.button(tr.later).clicked() {
                        self.close_setup();
                    }
                });
            } else if !ready {
                ui.label(RichText::new(tr.m_setup_title).size(20.0).strong().color(ACCENT));
                ui.add_space(6.0);
                ui.label(tr.m_setup_body);
                ui.add_space(8.0);
                let has_targets = !self.setup_targets.is_empty();
                if !has_targets {
                    ui.label(RichText::new(tr.m_no_headset).color(WARN));
                } else {
                    let names: Vec<String> = self.setup_targets.iter().map(apo::Endpoint::label).collect();
                    ui.label(RichText::new(format!("{}: {}", tr.m_found, names.join(", "))).strong());
                }
                ui.add_space(10.0);
                let running = self.auto_setup_at.is_some();
                ui.horizontal(|ui| {
                    if has_targets && !running && ui.add(primary(tr.set_up, ACCENT)).clicked() {
                        match apo::auto_setup(&self.setup_targets) {
                            Ok(()) => {
                                self.auto_setup_at = Some(Instant::now());
                                self.setup_msg = None;
                            }
                            Err(e) => self.setup_msg = Some((self.apo_err(e), RIGHT_COL)),
                        }
                    }
                    let manual_first = !has_targets || self.auto_failed;
                    let manual = if manual_first { ui.add(primary(tr.m_manual, ACCENT)) } else { ui.button(tr.m_manual) };
                    if manual.clicked() {
                        self.setup_msg = Some(match apo::open_configurator() {
                            Ok(()) => (tr.m_opened.into(), GOOD),
                            Err(e) => (self.apo_err(e), RIGHT_COL),
                        });
                    }
                    if ui.button(tr.later).clicked() {
                        self.close_setup();
                    }
                });
                if running {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(tr.m_running).weak());
                    });
                } else if self.auto_failed {
                    ui.add_space(6.0);
                    ui.label(RichText::new(tr.m_failed).color(WARN));
                }
            } else {
                ui.label(RichText::new(tr.m_done_title).size(20.0).strong().color(GOOD));
                ui.add_space(6.0);
                ui.label(format!("{}: {}", tr.m_done_on, self.apo_labels()));
                ui.add_space(4.0);
                ui.label(if self.auto_done { tr.m_done_auto } else { tr.m_done_body });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if !self.auto_done && ui.add(primary(tr.m_restart_audio, GOOD)).clicked() {
                        match apo::restart_audio_service() {
                            Ok(()) => {
                                self.engine = None;
                                self.status = Status::Restarting;
                                self.close_setup();
                            }
                            Err(e) => self.setup_msg = Some((self.apo_err(e), RIGHT_COL)),
                        }
                    }
                    if ui.button(tr.close).clicked() {
                        self.close_setup();
                    }
                });
            }
            if let Some((msg, col)) = &self.setup_msg {
                ui.add_space(6.0);
                ui.label(RichText::new(msg).color(*col));
            }
        });
    }

    fn close_setup(&mut self) {
        self.show_setup = false;
        self.watching.store(false, Ordering::Relaxed);
    }
}

/// Tira do working set as páginas que não estão em uso (voltam sozinhas se precisar).
fn trim_memory() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32EmptyWorkingSet(process: isize) -> i32;
    }
    unsafe {
        K32EmptyWorkingSet(GetCurrentProcess());
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

fn card(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::group(ui.style())
        .fill(Color32::from_gray(24))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(17.0).strong().color(ACCENT));
            ui.add_space(6.0);
            add(ui);
        });
    ui.add_space(10.0);
}

fn big_button(ui: &mut egui::Ui, text: &str, active: bool, color: Color32, width: f32) -> egui::Response {
    let rt = RichText::new(text).size(16.0).strong();
    let btn = if active { egui::Button::new(rt.color(Color32::BLACK)).fill(color) } else { egui::Button::new(rt) };
    ui.add(btn.min_size(Vec2::new(width, 52.0)))
}

/// Níveis simulados para o modo de demonstração (que fica mudo).
fn demo_levels(mode: Mode, angle: f32) -> (f32, f32) {
    match mode {
        Mode::Left => (0.36, 0.0),
        Mode::Right => (0.0, 0.36),
        Mode::Center => (0.3, 0.3),
        _ => {
            let lat = angle.to_radians().sin();
            (0.3 * (1.0 - 0.45 * lat.max(0.0)), 0.3 * (1.0 + 0.45 * lat.min(0.0)))
        }
    }
}

/// Barras por ouvido. Com a inversão valendo, o canal E do app sai no ouvido D.
fn level_meters(ui: &mut egui::Ui, (l, r): (f32, f32), swapped: bool, tr: &Tr) {
    let (ear_l, ear_r) = if swapped { (r, l) } else { (l, r) };
    for (name, lvl, col) in [(tr.ear_l, ear_l, LEFT_COL), (tr.ear_r, ear_r, RIGHT_COL)] {
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 14.0], egui::Label::new(RichText::new(name).strong().color(col)));
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 12.0), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, 3.0, Color32::from_gray(40));
            let v = (lvl * 2.2).clamp(0.0, 1.0);
            let mut fill = rect;
            fill.set_width(rect.width() * v);
            painter.rect_filled(fill, 3.0, col);
        });
    }
}

/// Radar 360°. Devolve o ângulo clicado (graus), se houver.
/// Com `swapped`, mostra (e recebe cliques) onde o som é ouvido de fato.
fn radar(ui: &mut egui::Ui, shared: &Shared, playing: bool, swapped: bool, tr: &Tr) -> Option<f32> {
    let mirror = |a: f32| if swapped { (360.0 - a).rem_euclid(360.0) } else { a };
    let size = Vec2::splat(250.0);
    let (resp, painter) = ui.allocate_painter(size, Sense::click());
    let c = resp.rect.center();
    let r = size.x * 0.40;
    let grid = Stroke::new(1.0, Color32::from_gray(70));

    painter.circle_filled(c, r, Color32::from_gray(18));
    painter.circle_stroke(c, r, Stroke::new(1.5, Color32::from_gray(90)));
    painter.circle_stroke(c, r * 0.5, grid);
    painter.line_segment([c - Vec2::new(r, 0.0), c + Vec2::new(r, 0.0)], grid);
    painter.line_segment([c - Vec2::new(0.0, r), c + Vec2::new(0.0, r)], grid);

    let font = FontId::proportional(13.0);
    let txt = Color32::from_gray(190);
    painter.text(c + Vec2::new(0.0, -r - 12.0), Align2::CENTER_CENTER, tr.front, font.clone(), txt);
    painter.text(c + Vec2::new(0.0, r + 12.0), Align2::CENTER_CENTER, tr.back, font.clone(), txt);
    painter.text(c + Vec2::new(-r - 14.0, 0.0), Align2::CENTER_CENTER, tr.l, font.clone(), LEFT_COL);
    painter.text(c + Vec2::new(r + 14.0, 0.0), Align2::CENTER_CENTER, tr.r, font, RIGHT_COL);

    painter.circle_filled(c, 15.0, Color32::from_gray(150));
    painter.circle_filled(c + Vec2::new(-16.0, 0.0), 5.0, LEFT_COL);
    painter.circle_filled(c + Vec2::new(16.0, 0.0), 5.0, RIGHT_COL);
    painter.circle_filled(c + Vec2::new(0.0, -15.0), 3.0, Color32::from_gray(150));

    if playing {
        let a = mirror(shared.angle()).to_radians();
        let pos = c + Vec2::new(a.sin() * r * 0.85, -a.cos() * r * 0.85);
        painter.circle_filled(pos, 13.0, ACCENT.gamma_multiply(0.35));
        painter.circle_filled(pos, 8.0, ACCENT);
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text(tr.radar_hint);
    if resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let d = p - c;
            if d.length() > 4.0 {
                return Some(mirror(d.x.atan2(-d.y).to_degrees().rem_euclid(360.0)));
            }
        }
    }
    None
}
