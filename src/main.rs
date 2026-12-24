use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

const DEFAULT_FILE: &str = "tasks.tsv";

struct Task {
    id: u32,
    done: bool,
    title: String,
}

fn store_path() -> PathBuf {
    match env::var("RUSTYTASK_FILE") {
        Ok(p) if !p.is_empty() => PathBuf::from(p),
        _ => PathBuf::from(DEFAULT_FILE),
    }
}

fn load(path: &PathBuf) -> Vec<Task> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut tasks = Vec::new();
    for line in text.lines() {
        let mut parts = line.splitn(3, '\t');
        let (Some(id), Some(done), Some(title)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let Ok(id) = id.parse::<u32>() else {
            continue;
        };
        tasks.push(Task {
            id,
            done: done == "1",
            title: title.to_string(),
        });
    }
    tasks
}

fn save(path: &PathBuf, tasks: &[Task]) -> Result<(), String> {
    let mut out = String::new();
    for t in tasks {
        let title = t.title.replace(['\t', '\n', '\r'], " ");
        out.push_str(&format!("{}\t{}\t{}\n", t.id, if t.done { 1 } else { 0 }, title));
    }
    fs::write(path, out).map_err(|e| format!("impossible d'écrire {}: {}", path.display(), e))
}

fn clean_title(args: &[String]) -> String {
    args.join(" ").replace(['\t', '\n', '\r'], " ").trim().to_string()
}

fn parse_id(arg: Option<&String>) -> Result<u32, String> {
    let raw = arg.ok_or_else(|| "identifiant manquant".to_string())?;
    raw.parse::<u32>()
        .map_err(|_| format!("identifiant invalide : {}", raw))
}

fn print_list(tasks: &[Task], status: &str) {
    let shown: Vec<&Task> = match status {
        "all" => tasks.iter().collect(),
        "done" => tasks.iter().filter(|t| t.done).collect(),
        _ => tasks.iter().filter(|t| !t.done).collect(),
    };
    if shown.is_empty() {
        println!("Aucune tâche.");
        return;
    }
    for t in shown {
        println!("{:>3} [{}] {}", t.id, if t.done { 'x' } else { ' ' }, t.title);
    }
}

fn print_help() {
    println!("rustytask - gestionnaire de tâches en ligne de commande");
    println!();
    println!("Usage :");
    println!("  rustytask add <titre>      ajoute une tâche");
    println!("  rustytask list [all|todo|done]  liste les tâches (par défaut : todo)");
    println!("  rustytask done <id>        marque une tâche comme terminée");
    println!("  rustytask undone <id>      remet une tâche à faire");
    println!("  rustytask remove <id>      supprime une tâche");
    println!("  rustytask clear            supprime les tâches terminées");
    println!("  rustytask help             affiche cette aide");
    println!();
    println!("Fichier de stockage : {} (modifiable avec RUSTYTASK_FILE).", DEFAULT_FILE);
}

fn run(args: &[String], path: &PathBuf) -> Result<(), String> {
    let Some(cmd) = args.first() else {
        print_help();
        return Ok(());
    };
    let mut tasks = load(path);

    match cmd.as_str() {
        "add" => {
            let title = clean_title(&args[1..]);
            if title.is_empty() {
                return Err("titre manquant".to_string());
            }
            let id = tasks.iter().map(|t| t.id).max().unwrap_or(0) + 1;
            tasks.push(Task { id, done: false, title: title.clone() });
            save(path, &tasks)?;
            println!("Tâche {} ajoutée : {}", id, title);
        }
        "list" => {
            let status = args.get(1).map(String::as_str).unwrap_or("todo");
            if !matches!(status, "all" | "todo" | "done") {
                return Err("filtre invalide (all, todo ou done)".to_string());
            }
            print_list(&tasks, status);
        }
        "done" | "undone" | "remove" => {
            let id = parse_id(args.get(1))?;
            let Some(pos) = tasks.iter().position(|t| t.id == id) else {
                return Err(format!("tâche {} introuvable", id));
            };
            match cmd.as_str() {
                "done" => {
                    tasks[pos].done = true;
                    save(path, &tasks)?;
                    println!("Tâche {} terminée.", id);
                }
                "undone" => {
                    tasks[pos].done = false;
                    save(path, &tasks)?;
                    println!("Tâche {} remise à faire.", id);
                }
                _ => {
                    tasks.remove(pos);
                    save(path, &tasks)?;
                    println!("Tâche {} supprimée.", id);
                }
            }
        }
        "clear" => {
            let before = tasks.len();
            tasks.retain(|t| !t.done);
            let removed = before - tasks.len();
            save(path, &tasks)?;
            println!("{} tâche(s) terminée(s) supprimée(s).", removed);
        }
        "help" | "-h" | "--help" => print_help(),
        other => return Err(format!("commande inconnue : {}", other)),
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let path = store_path();
    if let Err(err) = run(&args, &path) {
        eprintln!("Erreur : {}", err);
        process::exit(1);
    }
}
