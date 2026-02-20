use crate::error::Result;
use crate::smart::backend::SmartBackend;
use crate::smart::smartctl::SmartctlBackend;
use colored::Colorize;
use std::path::Path;
use tokio::signal;

pub async fn monitor_temperature(device_path: &Path, interval_secs: u64) -> Result<()> {
    let backend = SmartctlBackend::new()?;
    let device = device_path.display().to_string();

    println!(
        "{} Monitorando temperatura de {} (Ctrl+C para parar)\n",
        "TEMP".bold().cyan(),
        device.bold()
    );

    let mut history: Vec<(String, i64)> = Vec::new();

    loop {
        tokio::select! {
            _ = signal::ctrl_c() => {
                println!("\n{}", "Monitor encerrado.".dimmed());
                if !history.is_empty() {
                    print_summary(&history);
                }
                return Ok(());
            }
            _ = tokio::time::sleep(std::time::Duration::from_secs(interval_secs)) => {
                match backend.get_temperature(&device) {
                    Ok(Some(temp)) => {
                        let timestamp = chrono::Local::now().format("%H:%M:%S").to_string();
                        let temp_colored = colorize_temp(temp);
                        let bar = temp_bar(temp);
                        println!("  [{timestamp}] {temp_colored}  {bar}");
                        history.push((timestamp, temp));
                    }
                    Ok(None) => {
                        println!("  {} Temperatura não disponível", "?".yellow());
                    }
                    Err(e) => {
                        println!("  {} Erro: {e}", "!".red());
                    }
                }
            }
        }
    }
}

fn colorize_temp(temp: i64) -> String {
    let label = format!("{temp}°C");
    if temp >= 55 {
        label.red().bold().to_string()
    } else if temp >= 45 {
        label.yellow().to_string()
    } else {
        label.green().to_string()
    }
}

fn temp_bar(temp: i64) -> String {
    let blocks = ((temp as f64 / 70.0) * 30.0).min(30.0) as usize;
    let bar: String = (0..30)
        .map(|i| {
            if i < blocks {
                if temp >= 55 {
                    "█".red().to_string()
                } else if temp >= 45 {
                    "█".yellow().to_string()
                } else {
                    "█".green().to_string()
                }
            } else {
                "░".dimmed().to_string()
            }
        })
        .collect();
    format!("[{bar}]")
}

fn print_summary(history: &[(String, i64)]) {
    let temps: Vec<i64> = history.iter().map(|(_, t)| *t).collect();
    let min = temps.iter().min().unwrap_or(&0);
    let max = temps.iter().max().unwrap_or(&0);
    let avg = temps.iter().sum::<i64>() as f64 / temps.len() as f64;

    println!("\n{}", "--- Resumo ---".bold());
    println!("  Leituras: {}", temps.len());
    println!("  Min: {}°C  Max: {}°C  Média: {:.1}°C", min, max, avg);
}
