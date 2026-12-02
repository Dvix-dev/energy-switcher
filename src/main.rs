#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod config;
mod power;
mod processes;
mod scheduler;
mod theme;
mod tray;

use std::ffi::c_void;
use std::ptr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use egui::RichText;

const ICON_RGBA: &[u8] = include_bytes!("../assets/icon_256.rgba");

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if run_cli(&args) {
        return Ok(());
    }
    let start_hidden = args.iter().any(|arg| arg == "--hidden");

    // Una sola instancia por sesion: si ya hay una abierta (aunque este oculta en la
    // bandeja), se le pide que muestre su ventana en lugar de arrancar otra copia.
    let _instance = match single_instance_guard() {
        Some(handle) => handle,
        None => return Ok(()),
    };

    let cfg = config::Config::load();
    autostart::sync(cfg.start_with_windows);

    let shared = Arc::new(Mutex::new(scheduler::Shared::new(cfg.clone())));
    scheduler::spawn(Arc::clone(&shared));
    tray::spawn();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([452.0, 610.0])
            .with_min_inner_size([404.0, 520.0])
            .with_title("Energy Switcher")
            .with_visible(!start_hidden)
            .with_icon(egui::IconData {
                rgba: ICON_RGBA.to_vec(),
                width: 256,
                height: 256,
            }),
        ..Default::default()
    };

    eframe::run_native(
        "Energy Switcher",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(App::new(cc, cfg, shared, start_hidden)))
        }),
    )
}

const ERROR_ALREADY_EXISTS: u32 = 183;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Toma el mutex con nombre que identifica a la instancia en marcha. Devuelve `None`
/// cuando ya habia otra: en ese caso le pide que muestre su ventana y esta copia sale.
fn single_instance_guard() -> Option<isize> {
    let name = wide("Local\\EnergySwitcher.SingleInstance");
    let mutex = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
    if mutex == 0 {
        // Sin mutex (caso raro) la app funciona igual que antes.
        return Some(0);
    }
    if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        return Some(mutex);
    }
    // La otra instancia puede estar todavia creando su icono de bandeja.
    let mut woken = false;
    for attempt in 0..30 {
        if tray::wake_existing_instance() {
            woken = true;
            break;
        }
        if attempt < 29 {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    unsafe { CloseHandle(mutex as *mut c_void) };

    // Si el aviso no llego (por ejemplo, la otra copia corre como administrador y
    // esta no), no se sale en silencio: se explica que ya hay una instancia viva.
    if !woken {
        notify_already_running();
    }
    None
}

const MB_ICONINFORMATION: u32 = 0x40;
const MB_TOPMOST: u32 = 0x40000;
const MB_SETFOREGROUND: u32 = 0x10000;

fn notify_already_running() {
    let text = wide(
        "Energy Switcher ya se está ejecutando, pero no he podido mostrar su ventana.\n\n\
         Pasa cuando la copia que ya está abierta tiene permisos distintos a esta, \
         normalmente porque se lanzó como administrador.\n\n\
         Abre el icono de Energy Switcher en la bandeja del sistema, o ejecuta esta \
         versión con los mismos permisos.",
    );
    let title = wide("Energy Switcher");
    unsafe {
        MessageBoxW(
            0,
            text.as_ptr(),
            title.as_ptr(),
            MB_ICONINFORMATION | MB_TOPMOST | MB_SETFOREGROUND,
        );
    }
}

/// Diagnostico rapido sin abrir la ventana: `--plans`, `--active`, `--processes`, `--set <guid>`.
fn run_cli(args: &[String]) -> bool {
    match args.first().map(|s| s.as_str()) {
        Some("--plans") => {
            for plan in power::list_plans() {
                println!("{:<40} {}", plan.guid.to_string(), plan.name);
            }
            true
        }
        Some("--active") => {
            match power::active_plan() {
                Some(guid) => println!("{}  {}", guid, power::plan_name(&guid).unwrap_or_default()),
                None => println!("(desconocido)"),
            }
            true
        }
        Some("--set") => {
            match args.get(1).and_then(|raw| power::Guid::parse(raw)) {
                Some(guid) => match power::set_active_plan(&guid) {
                    Ok(()) => println!("ok {guid}"),
                    Err(code) => println!("error {code}"),
                },
                None => println!("uso: --set <guid>"),
            }
            true
        }
        Some("--processes") => {
            let mut names = processes::snapshot();
            names.sort();
            names.dedup();
            println!("{} procesos", names.len());
            for name in names.iter().take(20) {
                println!("{}", name);
            }
            true
        }
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Energy,
    Automation,
    Settings,
}

struct App {
    config: config::Config,
    plans: Vec<power::PowerPlan>,
    active: Option<power::Guid>,
    shared: Arc<Mutex<scheduler::Shared>>,
    rev: u64,
    pushed_rev: u64,
    dirty_since: Option<Instant>,
    last_poll: Instant,
    last_scan: Instant,
    notice: Option<(String, Instant)>,
    tab: Tab,
    icon: egui::TextureHandle,
    quitting: bool,
    /// `--hidden`: la ventana debe quedar oculta en la bandeja desde el arranque.
    hide_on_first_frame: bool,
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        config: config::Config,
        shared: Arc<Mutex<scheduler::Shared>>,
        start_hidden: bool,
    ) -> Self {
        let icon = cc.egui_ctx.load_texture(
            "app-icon",
            egui::ColorImage::from_rgba_unmultiplied([256, 256], ICON_RGBA),
            egui::TextureOptions::LINEAR,
        );
        Self {
            config,
            plans: power::list_plans(),
            active: power::active_plan(),
            shared,
            rev: 0,
            pushed_rev: 0,
            dirty_since: None,
            last_poll: Instant::now(),
            last_scan: Instant::now(),
            notice: None,
            tab: Tab::Energy,
            icon,
            quitting: false,
            hide_on_first_frame: start_hidden,
        }
    }

    fn name_of(&self, guid: power::Guid) -> String {
        self.plans
            .iter()
            .find(|p| p.guid == guid)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| guid.to_string())
    }

    fn status_text(&self) -> String {
        if let Some((message, _)) = &self.notice {
            return message.clone();
        }
        self.shared
            .lock()
            .map(|shared| shared.status.clone())
            .unwrap_or_default()
    }

    fn apply(&mut self, plan: power::Guid) {
        match power::set_active_plan(&plan) {
            Ok(()) => {
                self.active = Some(plan);
                let name = self.name_of(plan);
                self.notice = Some((format!("Plan cambiado a {name}"), Instant::now()));
            }
            Err(code) => {
                self.notice = Some((
                    format!("No se pudo cambiar el plan (codigo {code})"),
                    Instant::now(),
                ));
            }
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.config.save();
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // `ViewportBuilder::with_visible(false)` no basta: el backend muestra la
        // ventana al crear el contexto, asi que `--hidden` se aplica aqui, ocultando
        // tambien el handle de Windows para que no aparezca ni un instante.
        if self.hide_on_first_frame {
            self.hide_on_first_frame = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            tray::hide_main_window();
        }

        // Otra instancia (o el icono de bandeja) pidio mostrar la ventana oculta.
        if tray::take_wake_request() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        if tray::quit_requested() && !self.quitting {
            self.quitting = true;
            self.config.save();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            if self.config.close_to_tray {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                tray::hide_main_window();
                self.notice = Some((
                    "Energy Switcher sigue en la bandeja del sistema".to_string(),
                    Instant::now(),
                ));
            }
        }

        if self.last_poll.elapsed() >= Duration::from_millis(250) {
            self.last_poll = Instant::now();
            self.active = power::active_plan();
        }
        if self.last_scan.elapsed() >= Duration::from_secs(3) {
            self.last_scan = Instant::now();
            let plans = power::list_plans();
            if !plans.is_empty() {
                self.plans = plans;
            }
        }
        if self.rev != self.pushed_rev {
            if let Ok(mut shared) = self.shared.lock() {
                shared.config = self.config.clone();
                shared.rev = shared.rev.wrapping_add(1);
            }
            self.pushed_rev = self.rev;
            self.dirty_since = Some(Instant::now());
        }
        if let Some(since) = self.dirty_since {
            if since.elapsed() >= Duration::from_millis(600) {
                self.config.save();
                self.dirty_since = None;
            }
        }
        if let Some((_, at)) = &self.notice {
            if at.elapsed() >= Duration::from_secs(5) {
                self.notice = None;
            }
        }

        let active_name = self
            .active
            .map(|guid| self.name_of(guid))
            .unwrap_or_else(|| "Desconocido".to_string());
        let status = self.status_text();

        egui::TopBottomPanel::bottom("footer")
            .frame(
                egui::Frame::none()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin {
                        left: 18.0,
                        right: 18.0,
                        top: 6.0,
                        bottom: 10.0,
                    }),
            )
            .show(ctx, |ui| footer(ui, &status));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin {
                        left: 16.0,
                        right: 16.0,
                        top: 16.0,
                        bottom: 2.0,
                    }),
            )
            .show(ctx, |ui| {
                header(ui, &self.icon, &active_name);
                ui.add_space(13.0);
                tabs(ui, &mut self.tab);
                ui.add_space(12.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.tab {
                        Tab::Energy => {
                            if let Some(plan) = plan_card(ui, &self.plans, self.active) {
                                self.apply(plan);
                            }
                        }
                        Tab::Automation => {
                            if rules_card(ui, &mut self.config, &self.plans) {
                                self.rev += 1;
                            }
                        }
                        Tab::Settings => {
                            if settings_tab(ui, &mut self.config) {
                                self.rev += 1;
                            }
                        }
                    });
            });

        // Repintado lento cuando no hay interaccion: el coste en reposo es minimo.
        ctx.request_repaint_after(Duration::from_millis(1000));
    }
}

fn header(ui: &mut egui::Ui, icon: &egui::TextureHandle, active_name: &str) {
    ui.horizontal(|ui| {
        ui.add(egui::Image::new((icon.id(), egui::vec2(38.0, 38.0))));
        ui.add_space(10.0);
        ui.vertical(|ui| {
            ui.add_space(1.0);
            ui.label(
                RichText::new("Energy Switcher")
                    .size(18.0)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.label(
                RichText::new(format!("Plan activo · {active_name}"))
                    .size(11.5)
                    .color(theme::MUTED),
            );
        });
    });
}

fn tabs(ui: &mut egui::Ui, current: &mut Tab) {
    let items = [
        (Tab::Energy, "Energía"),
        (Tab::Automation, "Automatización"),
        (Tab::Settings, "Ajustes"),
    ];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (tab, label) in items {
            let selected = *current == tab;
            let button = egui::Button::new(
                RichText::new(label).size(12.5).color(if selected {
                    theme::ON_ACCENT
                } else {
                    theme::MUTED
                }),
            )
            .fill(if selected { theme::ACCENT } else { theme::ROW })
            .rounding(egui::Rounding::same(8.0))
            .stroke(if selected {
                egui::Stroke::NONE
            } else {
                egui::Stroke::new(1.0_f32, theme::STROKE)
            })
            .min_size(egui::vec2(0.0, 29.0));
            if ui.add(button).clicked() {
                *current = tab;
            }
        }
    });
}

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::none()
        .fill(theme::CARD)
        .rounding(egui::Rounding::same(12.0))
        .stroke(egui::Stroke::new(1.0_f32, theme::STROKE))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(10.5).strong().color(theme::MUTED));
}

fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(12.5)
                .strong()
                .color(theme::ON_ACCENT),
        )
        .fill(theme::ACCENT)
        .rounding(egui::Rounding::same(8.0))
        .stroke(egui::Stroke::NONE),
    )
}

fn plan_card(
    ui: &mut egui::Ui,
    plans: &[power::PowerPlan],
    active: Option<power::Guid>,
) -> Option<power::Guid> {
    let mut chosen = None;
    card(ui, |ui| {
        section_label(ui, "PLAN DE ENERGÍA");
        ui.add_space(6.0);

        let current = active
            .and_then(|guid| plans.iter().find(|p| p.guid == guid).map(|p| p.name.clone()))
            .unwrap_or_else(|| "Selecciona un plan".to_string());

        egui::ComboBox::from_id_salt("plan_picker")
            .width(ui.available_width())
            .selected_text(RichText::new(current).size(14.0))
            .show_ui(ui, |ui| {
                for plan in plans {
                    let is_active = active == Some(plan.guid);
                    if ui.selectable_label(is_active, plan.name.as_str()).clicked() {
                        chosen = Some(plan.guid);
                    }
                }
            });

        ui.add_space(10.0);
        if primary_button(ui, "Crear o administrar planes").clicked() {
            open_power_settings();
        }
    });
    chosen
}

fn open_power_settings() {
    let _ = std::process::Command::new("control.exe")
        .arg("powercfg.cpl")
        .spawn();
}

fn plan_label(plans: &[power::PowerPlan], guid: &str) -> String {
    let parsed = power::Guid::parse(guid);
    plans
        .iter()
        .find(|p| Some(p.guid) == parsed)
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "Elegir plan".to_string())
}

fn rules_card(ui: &mut egui::Ui, config: &mut config::Config, plans: &[power::PowerPlan]) -> bool {
    let mut changed = false;

    card(ui, |ui| {
        section_label(ui, "REGLAS POR PROCESO");
        ui.add_space(4.0);
        ui.label(
            RichText::new("Aplica un plan cuando un proceso se abre o se cierra.")
                .size(11.5)
                .color(theme::MUTED),
        );
        ui.add_space(10.0);

        if config.rules.is_empty() {
            ui.label(
                RichText::new("Todavía no hay reglas.")
                    .size(12.0)
                    .color(theme::MUTED),
            );
            ui.add_space(6.0);
        }

        let mut remove: Option<usize> = None;

        for index in 0..config.rules.len() {
            let rule = &config.rules[index];
            let mut enabled = rule.enabled;
            let mut process = rule.process.clone();
            let mut when_present = rule.when_present;
            let mut plan = rule.plan.clone();
            let mut row_changed = false;
            let mut row_remove = false;

            egui::Frame::none()
                .fill(theme::ROW)
                .rounding(egui::Rounding::same(10.0))
                .stroke(egui::Stroke::new(1.0_f32, theme::STROKE))
                .inner_margin(egui::Margin::same(10.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());

                    ui.horizontal(|ui| {
                        if ui
                            .checkbox(&mut enabled, "")
                            .on_hover_text("Activar o desactivar la regla")
                            .changed()
                        {
                            row_changed = true;
                        }
                        let width = (ui.available_width() - 70.0).max(90.0);
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut process)
                                    .hint_text("proceso, ej. chrome.exe")
                                    .desired_width(width),
                            )
                            .changed()
                        {
                            row_changed = true;
                        }
                        if ui
                            .add(egui::Button::new(RichText::new("Quitar").size(11.5)).frame(false))
                            .clicked()
                        {
                            row_remove = true;
                        }
                    });

                    ui.add_space(3.0);

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Si el proceso").size(11.5).color(theme::MUTED));
                        egui::ComboBox::from_id_salt(("when", index))
                            .width(102.0)
                            .selected_text(
                                RichText::new(if when_present {
                                    "está abierto"
                                } else {
                                    "no está abierto"
                                })
                                .size(12.0),
                            )
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(when_present, "está abierto").clicked() {
                                    when_present = true;
                                    row_changed = true;
                                }
                                if ui
                                    .selectable_label(!when_present, "no está abierto")
                                    .clicked()
                                {
                                    when_present = false;
                                    row_changed = true;
                                }
                            });
                        ui.label(RichText::new("→ usar").size(11.5).color(theme::MUTED));
                        let label = plan_label(plans, &plan);
                        egui::ComboBox::from_id_salt(("plan", index))
                            .width(ui.available_width().max(90.0))
                            .selected_text(RichText::new(label).size(12.0))
                            .show_ui(ui, |ui| {
                                for candidate in plans {
                                    let selected = power::Guid::parse(&plan) == Some(candidate.guid);
                                    if ui
                                        .selectable_label(selected, candidate.name.as_str())
                                        .clicked()
                                    {
                                        plan = candidate.guid.to_string();
                                        row_changed = true;
                                    }
                                }
                            });
                    });
                });

            ui.add_space(7.0);

            if row_changed {
                let target = &mut config.rules[index];
                target.enabled = enabled;
                target.process = process;
                target.when_present = when_present;
                target.plan = plan;
                changed = true;
            }
            if row_remove {
                remove = Some(index);
            }
        }

        if let Some(index) = remove {
            config.rules.remove(index);
            changed = true;
        }

        if ui
            .add(
                egui::Button::new(RichText::new("+  Añadir regla").size(12.5))
                    .min_size(egui::vec2(ui.available_width(), 30.0)),
            )
            .clicked()
        {
            let plan = plans
                .first()
                .map(|p| p.guid.to_string())
                .unwrap_or_default();
            config.rules.push(config::Rule::empty(plan));
            changed = true;
        }

        ui.add_space(12.0);
        ui.label(
            RichText::new("Cuando ninguna regla coincide")
                .size(11.5)
                .color(theme::MUTED),
        );
        let default_label = match &config.default_plan {
            Some(guid) => plan_label(plans, guid),
            None => "Sin cambios".to_string(),
        };
        egui::ComboBox::from_id_salt("default_plan")
            .width(ui.available_width())
            .selected_text(RichText::new(default_label).size(12.5))
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(config.default_plan.is_none(), "Sin cambios")
                    .clicked()
                {
                    config.default_plan = None;
                    changed = true;
                }
                for candidate in plans {
                    let selected = config.default_plan.as_deref().and_then(power::Guid::parse)
                        == Some(candidate.guid);
                    if ui
                        .selectable_label(selected, candidate.name.as_str())
                        .clicked()
                    {
                        config.default_plan = Some(candidate.guid.to_string());
                        changed = true;
                    }
                }
            });
    });

    changed
}

fn settings_tab(ui: &mut egui::Ui, config: &mut config::Config) -> bool {
    let mut changed = false;

    card(ui, |ui| {
        section_label(ui, "INICIO");
        ui.add_space(6.0);
        let mut autostart = config.start_with_windows;
        if ui
            .checkbox(
                &mut autostart,
                RichText::new("Iniciar con Windows").size(13.0),
            )
            .changed()
        {
            config.start_with_windows = autostart;
            autostart::set_enabled(autostart);
            changed = true;
        }
        ui.label(
            RichText::new("Arranca con el sistema directamente en la bandeja, sin abrir la ventana.")
                .size(11.0)
                .color(theme::MUTED),
        );
    });

    ui.add_space(12.0);

    card(ui, |ui| {
        section_label(ui, "AL CERRAR LA VENTANA");
        ui.add_space(6.0);
        let mut to_tray = config.close_to_tray;
        egui::ComboBox::from_id_salt("close_behavior")
            .width(ui.available_width())
            .selected_text(
                RichText::new(if to_tray {
                    "Minimizar a la bandeja del sistema"
                } else {
                    "Salir de la aplicación"
                })
                .size(13.0),
            )
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(to_tray, "Minimizar a la bandeja del sistema")
                    .clicked()
                {
                    to_tray = true;
                }
                if ui
                    .selectable_label(!to_tray, "Salir de la aplicación")
                    .clicked()
                {
                    to_tray = false;
                }
            });
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "En la bandeja el botón de cerrar solo oculta la ventana y la automatización sigue activa. Para cerrarla del todo: clic derecho en el icono → Salir.",
            )
            .size(11.0)
            .color(theme::MUTED),
        );
        if config.close_to_tray != to_tray {
            config.close_to_tray = to_tray;
            changed = true;
        }
    });

    ui.add_space(12.0);

    card(ui, |ui| {
        section_label(ui, "BANDEJA DEL SISTEMA");
        ui.add_space(6.0);
        ui.label(
            RichText::new("Clic izquierdo: abrir la ventana.  Clic derecho: Abrir / Salir.")
                .size(11.5)
                .color(theme::MUTED),
        );
    });

    changed
}

fn footer(ui: &mut egui::Ui, status: &str) {
    ui.add_space(2.0);
    ui.label(RichText::new(status).size(11.0).color(theme::MUTED));
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(hwnd: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(attributes: *const c_void, initial_owner: i32, name: *const u16) -> isize;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn GetLastError() -> u32;
}
