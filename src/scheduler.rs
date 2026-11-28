//! Vigila los procesos en un hilo aparte y aplica el plan que corresponda.

use crate::config::Config;
use crate::power::{self, Guid};
use crate::processes;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Intervalo de sondeo: barato y suficiente para abrir/cerrar un juego.
const POLL: Duration = Duration::from_millis(1500);

pub struct Shared {
    pub config: Config,
    /// Se incrementa cuando la interfaz edita la configuracion.
    pub rev: u64,
    pub status: String,
}

impl Shared {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            rev: 0,
            status: "Automatizacion activa".to_string(),
        }
    }
}

/// Primera regla habilitada que coincide; si ninguna lo hace, el plan por defecto.
fn decide(config: &Config, running: &HashSet<String>) -> Option<Guid> {
    for rule in &config.rules {
        if !rule.enabled {
            continue;
        }
        let key = processes::normalize(&rule.process);
        if key.is_empty() {
            continue;
        }
        if running.contains(&key) == rule.when_present {
            if let Some(plan) = Guid::parse(&rule.plan) {
                return Some(plan);
            }
        }
    }
    config.default_plan.as_deref().and_then(Guid::parse)
}

pub fn spawn(shared: Arc<Mutex<Shared>>) {
    thread::spawn(move || {
        // Solo se actua cuando el objetivo cambia, para no pelear con el usuario
        // si cambia el plan a mano mientras una regla sigue activa.
        let mut last_target: Option<Option<Guid>> = None;
        let mut last_rev = u64::MAX;

        loop {
            thread::sleep(POLL);

            // "Salir" desde la bandeja: guarda y termina aunque la ventana este oculta.
            if crate::tray::quit_requested() {
                if let Ok(guard) = shared.lock() {
                    guard.config.save();
                }
                std::process::exit(0);
            }

            let (config, rev) = match shared.lock() {
                Ok(guard) => (guard.config.clone(), guard.rev),
                Err(_) => continue,
            };
            if rev != last_rev {
                last_rev = rev;
                last_target = None;
            }

            // Sin reglas por proceso no hace falta enumerar nada: coste cero en reposo.
            let has_rules = config
                .rules
                .iter()
                .any(|rule| rule.enabled && !processes::normalize(&rule.process).is_empty());
            let running = if has_rules {
                match processes::running_set() {
                    Some(set) => set,
                    None => continue,
                }
            } else {
                HashSet::new()
            };
            let target = decide(&config, &running);
            if last_target.as_ref() == Some(&target) {
                continue;
            }
            last_target = Some(target);

            let Some(plan) = target else { continue };
            if power::active_plan() == Some(plan) {
                continue;
            }

            let message = match power::set_active_plan(&plan) {
                Ok(()) => {
                    let name = power::plan_name(&plan).unwrap_or_else(|| "plan".to_string());
                    format!("Plan aplicado: {name}")
                }
                Err(code) => format!("No se pudo aplicar el plan (codigo {code})"),
            };
            if let Ok(mut guard) = shared.lock() {
                guard.status = message;
            }
        }
    });
}
