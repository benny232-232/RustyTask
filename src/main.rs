use std::io::{self, Write};

use rustytask::{Command, format_bytes, parse_command};
use sysinfo::{Pid, System};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut system = System::new_all()?;

    loop {
        system.refresh_all();
        display_dashboard(&system);

        print!("\n[r]efresh  [k]ill <pid>  [h]elp  [q]uit > ");
        io::stdout().flush()?;

        let mut input = String::new();
        if io::stdin().read_line(&mut input)? == 0 {
            break;
        }

        match parse_command(&input) {
            Ok(Command::Refresh) => {}
            Ok(Command::Help) => display_help(),
            Ok(Command::Quit) => break,
            Ok(Command::Kill(pid)) => terminate_process(&mut system, pid)?,
            Err(error) => println!("{error}"),
        }
    }

    Ok(())
}

fn display_dashboard(system: &System) {
    let name = System::name().unwrap_or_else(|_| "Unknown system".to_owned());
    let cpu_count = system.cpus().len();

    println!("\nRustyTask — {name}");
    println!(
        "CPU {cpu_count} cores · {:.1}% usage    Memory {} / {}",
        system.global_cpu_usage(),
        format_bytes(system.used_memory()),
        format_bytes(system.total_memory())
    );
    println!(
        "{:<8} {:<32} {:>8} {:>12}  {}",
        "PID", "PROCESS", "CPU %", "MEMORY", "STATUS"
    );
    println!("{}", "-".repeat(82));

    let mut processes = system.processes().iter().collect::<Vec<_>>();
    processes.sort_by(|(left_pid, left), (right_pid, right)| {
        right
            .memory()
            .cmp(&left.memory())
            .then_with(|| left_pid.cmp(right_pid))
    });

    for (pid, process) in processes {
        let name = process.name().to_string_lossy();
        println!(
            "{:<8} {:<32} {:>7.1}% {:>12}  {:?}",
            pid,
            truncate(&name, 32),
            process.cpu_usage(),
            format_bytes(process.memory()),
            process.status()
        );
    }
}

fn truncate(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let truncated = chars.by_ref().take(max_chars).collect::<String>();
    if chars.next().is_some() {
        truncated.chars().take(max_chars - 1).collect::<String>() + "…"
    } else {
        truncated
    }
}

fn terminate_process(system: &mut System, pid: u32) -> io::Result<()> {
    if pid == std::process::id() {
        println!("Refusing to terminate RustyTask itself.");
        return Ok(());
    }

    print!("Terminate process {pid}? [y/N] ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    if !matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        println!("Cancelled.");
        return Ok(());
    }

    match system.process(Pid::from_u32(pid)) {
        Some(process) if process.kill() => println!("Termination requested for process {pid}."),
        Some(_) => println!("Could not terminate process {pid}; permission may be required."),
        None => println!("Process {pid} was not found."),
    }
    Ok(())
}

fn display_help() {
    println!("Commands: Enter/r refresh, k <pid> terminate a process, h help, q quit.");
}
