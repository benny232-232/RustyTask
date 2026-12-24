use std::io::Write;
use std::thread;
use std::time::Duration;
use sysinfo::{Components, CpuRefreshKind, MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, System};

pub struct ProcInfo {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub memory: u64,
}

pub struct Snapshot {
    pub cpu_name: String,
    pub cpu_usage: f32,
    pub cpu_freq_mhz: u64,
    pub cores: Vec<f32>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub uptime_secs: u64,
    pub temps: Vec<(String, f32)>,
    pub temps_error: Option<String>,
    pub processes: Vec<ProcInfo>,
    pub process_count: usize,
}

fn fr(value: f64, decimals: usize) -> String {
    format!("{:.*}", decimals, value).replace('.', ",")
}

fn percent(rate: f32) -> String {
    format!("{} %", fr(rate as f64, 1))
}

fn mem_go(bytes: u64) -> String {
    format!("{} Go", fr(bytes as f64 / 1_073_741_824.0, 1))
}

fn mem_mo(bytes: u64) -> String {
    format!("{} Mo", fr(bytes as f64 / 1_048_576.0, 1))
}

fn bar(rate: f32, width: usize) -> String {
    let clamped = rate.clamp(0.0, 100.0);
    let filled = (((clamped / 100.0) * width as f32).round() as usize).min(width);
    format!("[{}{}]", "#".repeat(filled), "-".repeat(width - filled))
}

pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    format!("{} j {:02}:{:02}:{:02}", days, hours, minutes, seconds)
}

pub fn collect(
    system: &System,
    components: Option<&Components>,
    temps_error: Option<String>,
    uptime_secs: u64,
) -> Snapshot {
    let cpus = system.cpus();
    let logical = cpus.len().max(1);

    let cpu_name = cpus
        .first()
        .map(|c| c.brand().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Processeur inconnu".to_string());

    let freqs: Vec<u64> = cpus.iter().map(|c| c.frequency()).filter(|f| *f > 0).collect();
    let cpu_freq_mhz = if freqs.is_empty() {
        0
    } else {
        freqs.iter().sum::<u64>() / freqs.len() as u64
    };

    let cores: Vec<f32> = cpus.iter().map(|c| c.usage()).collect();

    let mut processes: Vec<ProcInfo> = system
        .processes()
        .iter()
        .map(|(pid, p)| ProcInfo {
            pid: pid.as_u32(),
            name: p.name().to_string_lossy().into_owned(),
            // sysinfo donne 100 % pour un cœur plein ; on ramène à la part
            // de la capacité totale, comme le gestionnaire des tâches.
            cpu: p.cpu_usage() / logical as f32,
            memory: p.memory(),
        })
        .collect();

    processes.sort_by(|a, b| {
        b.cpu
            .partial_cmp(&a.cpu)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.memory.cmp(&a.memory))
            .then(a.pid.cmp(&b.pid))
    });

    let temps: Vec<(String, f32)> = components
        .map(|list| {
            list.iter()
                .filter_map(|c| c.temperature().map(|t| (c.label().to_string(), t)))
                .collect()
        })
        .unwrap_or_default();

    Snapshot {
        cpu_name,
        cpu_usage: system.global_cpu_usage(),
        cpu_freq_mhz,
        cores,
        mem_used: system.used_memory(),
        mem_total: system.total_memory(),
        uptime_secs,
        temps,
        temps_error,
        process_count: processes.len(),
        processes,
    }
}

pub fn render(s: &Snapshot, top: usize) -> String {
    let mut out = String::new();
    let width = 32;

    out.push_str("== RustyTask - Moniteur systeme ==\n");
    out.push_str(&format!(
        "En service depuis : {}\n\n",
        format_uptime(s.uptime_secs)
    ));

    out.push_str(&format!("Processeur : {}\n", s.cpu_name));
    let freq = if s.cpu_freq_mhz > 0 {
        format!("{} GHz", fr(s.cpu_freq_mhz as f64 / 1000.0, 2))
    } else {
        "frequence inconnue".to_string()
    };
    out.push_str(&format!(
        "Utilisation : {}    {}    Processeurs logiques : {}\n",
        percent(s.cpu_usage),
        freq,
        s.cores.len()
    ));
    out.push_str(&format!(
        "{} {}\n",
        bar(s.cpu_usage, width),
        percent(s.cpu_usage)
    ));

    if !s.cores.is_empty() {
        out.push_str("Par coeur :\n");
        for (i, core) in s.cores.iter().enumerate() {
            out.push_str(&format!(
                "  Coeur {:>2} : {} {}\n",
                i,
                bar(*core, 12),
                percent(*core)
            ));
        }
    }
    out.push('\n');

    let mem_rate = if s.mem_total > 0 {
        (s.mem_used as f64 / s.mem_total as f64 * 100.0) as f32
    } else {
        0.0
    };
    out.push_str(&format!(
        "Memoire : {} / {} ({})\n",
        mem_go(s.mem_used),
        mem_go(s.mem_total),
        percent(mem_rate)
    ));
    out.push_str(&format!(
        "{} {}\n\n",
        bar(mem_rate, width),
        percent(mem_rate)
    ));

    out.push_str("Temperatures :\n");
    if !s.temps.is_empty() {
        for (label, temp) in &s.temps {
            out.push_str(&format!("  {} : {} C\n", label, fr(*temp as f64, 1)));
        }
    } else if let Some(err) = &s.temps_error {
        out.push_str(&format!("  Indisponible ({})\n", err));
    } else {
        out.push_str("  Aucun capteur accessible.\n");
        out.push_str(
            "  Sur Windows, ces capteurs demandent souvent les droits administrateur,\n",
        );
        out.push_str("  et certains PC n'exposent aucun capteur de temperature.\n");
    }
    out.push('\n');

    let shown = top.min(s.processes.len());
    out.push_str(&format!(
        "Processus les plus actifs ({} sur {}) :\n",
        shown, s.process_count
    ));
    out.push_str("   PID     CPU %     Memoire  Nom\n");
    for p in s.processes.iter().take(top) {
        out.push_str(&format!(
            "{:>6} {:>8} {:>11}  {}\n",
            p.pid,
            percent(p.cpu),
            mem_mo(p.memory),
            p.name
        ));
    }
    out
}

pub fn refresh_processes(system: &mut System) {
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );
}

pub fn run(args: &[String]) -> Result<(), String> {
    let mut once = false;
    let mut interval = 1.0_f64;
    let mut top = 10usize;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--once" => {
                once = true;
                i += 1;
            }
            "--interval" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "valeur manquante apres --interval".to_string())?;
                interval = value
                    .parse::<f64>()
                    .map_err(|_| format!("intervalle invalide : {}", value))?;
                if !(0.2..=60.0).contains(&interval) {
                    return Err("intervalle invalide : entre 0,2 et 60 secondes".to_string());
                }
                i += 2;
            }
            "--top" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "valeur manquante apres --top".to_string())?;
                top = value
                    .parse::<usize>()
                    .map_err(|_| format!("nombre de processus invalide : {}", value))?;
                if top == 0 || top > 200 {
                    return Err("nombre de processus invalide : entre 1 et 200".to_string());
                }
                i += 2;
            }
            other => return Err(format!("option invalide pour monitor : {}", other)),
        }
    }

    let mut system = System::new_all()
        .map_err(|e| format!("impossible de lire les informations systeme : {}", e))?;
    system.refresh_cpu_specifics(CpuRefreshKind::everything());
    system.refresh_memory_specifics(MemoryRefreshKind::everything());
    refresh_processes(&mut system);

    let (mut components, temps_error) = match Components::new_with_refreshed_list() {
        Ok(c) => (Some(c), None),
        Err(e) => (
            None,
            Some(format!("lecture des capteurs impossible : {}", e)),
        ),
    };

    let delay = Duration::from_secs_f64(interval.max(0.2));
    thread::sleep(delay);

    loop {
        system.refresh_cpu_specifics(CpuRefreshKind::everything());
        system.refresh_memory();
        refresh_processes(&mut system);
        if let Some(list) = components.as_mut() {
            list.refresh(false);
        }

        let snapshot = collect(
            &system,
            components.as_ref(),
            temps_error.clone(),
            System::uptime().unwrap_or(0),
        );
        let text = render(&snapshot, top);

        if once {
            print!("{}", text);
            return Ok(());
        }

        // Efface l'ecran et remet le curseur en haut a gauche.
        print!("\x1b[2J\x1b[H{}", text);
        println!();
        println!(
            "Actualisation toutes les {} s. Ctrl+C pour quitter.",
            fr(interval, 1)
        );
        let _ = std::io::stdout().flush();
        thread::sleep(delay);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot() -> Snapshot {
        Snapshot {
            cpu_name: "Test CPU".to_string(),
            cpu_usage: 13.0,
            cpu_freq_mhz: 3400,
            cores: vec![10.0, 20.0],
            mem_used: 10_737_418_240,
            mem_total: 16_106_127_360,
            uptime_secs: 86400 + 3661,
            temps: vec![("ACPI".to_string(), 54.0)],
            temps_error: None,
            processes: vec![
                ProcInfo {
                    pid: 10,
                    name: "gros".to_string(),
                    cpu: 2.5,
                    memory: 649 * 1_048_576,
                },
                ProcInfo {
                    pid: 20,
                    name: "petit".to_string(),
                    cpu: 0.5,
                    memory: 50 * 1_048_576,
                },
            ],
            process_count: 290,
        }
    }

    #[test]
    fn formats_helpers() {
        assert_eq!(fr(12.345, 1), "12,3");
        assert_eq!(bar(50.0, 10), "[#####-----]");
        assert_eq!(bar(0.0, 4), "[----]");
        assert_eq!(bar(120.0, 4), "[####]");
        assert_eq!(format_uptime(86400 + 3661), "1 j 01:01:01");
        assert_eq!(format_uptime(0), "0 j 00:00:00");
        assert_eq!(mem_go(16_106_127_360), "15,0 Go");
        assert_eq!(mem_mo(649 * 1_048_576), "649,0 Mo");
    }

    #[test]
    fn renders_snapshot() {
        let s = sample_snapshot();
        let text = render(&s, 1);
        assert!(text.contains("Test CPU"));
        assert!(text.contains("13,0 %"));
        assert!(text.contains("3,40 GHz"));
        assert!(text.contains("Coeur  0 : [#-----------] 10,0 %"));
        assert!(text.contains("Memoire : 10,0 Go / 15,0 Go"));
        assert!(text.contains("  ACPI : 54,0 C"));
        assert!(text.contains("Processus les plus actifs (1 sur 290)"));
        assert!(text.contains("gros"));
        assert!(!text.contains("petit"));
        assert!(text.contains("2,5 %"));
    }

    #[test]
    fn renders_empty_temperatures() {
        let mut s = sample_snapshot();
        s.temps.clear();
        let text = render(&s, 10);
        assert!(text.contains("Aucun capteur accessible"));
        s.temps_error = Some("refus d'acces".to_string());
        let text = render(&s, 10);
        assert!(text.contains("Indisponible (refus d'acces)"));
        assert!(text.contains("petit"));
    }
}
