use clap::Parser;
use colored::Colorize;
use hdtools::bench::random::bench_random;
use hdtools::bench::sequential::bench_sequential;
use hdtools::bench::types::BenchResult;
use hdtools::cli::{Cli, Command};
use hdtools::device::info::{
    get_device_info, list_all_devices, list_external_devices, resolve_device,
};
use hdtools::output::formatter;
use hdtools::report::generator::generate_report;
use hdtools::scan::surface::surface_scan;
use hdtools::smart::backend::SmartBackend;
use hdtools::smart::smartctl::SmartctlBackend;
use hdtools::temp::monitor::monitor_temperature;
use std::path::{Path, PathBuf};
use std::process;

fn main() {
    let cli = Cli::parse();

    if let Err(e) = run(cli) {
        eprintln!("{} {e}", "Erro:".red().bold());
        process::exit(1);
    }
}

fn run(cli: Cli) -> hdtools::error::Result<()> {
    match cli.command {
        // Sem subcomando -> lança TUI
        None => {
            let devices = list_external_devices()?;
            hdtools::tui::run_tui(devices)
                .map_err(|e| hdtools::error::HdError::Other(e.to_string()))
        }
        Some(cmd) => match cmd {
            Command::Info { device, all } => cmd_info(device, all),
            Command::Smart { device } => cmd_smart(&resolve_device(&device)?),
            Command::Scan { device, block_size } => cmd_scan(&resolve_device(&device)?, block_size),
            Command::Bench { device, duration } => cmd_bench(&resolve_device(&device)?, duration),
            Command::Temp { device, interval } => cmd_temp(&resolve_device(&device)?, interval),
            Command::Report { device, output } => cmd_report(&resolve_device(&device)?, output),
        },
    }
}

fn cmd_info(device: Option<PathBuf>, all: bool) -> hdtools::error::Result<()> {
    match device {
        Some(path) => {
            let resolved = resolve_device(&path)?;
            let name = resolved
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| {
                    hdtools::error::HdError::InvalidDevice(path.display().to_string())
                })?;
            let dev = get_device_info(name)?;
            formatter::print_device_info(&dev);
        }
        None => {
            let devices = if all {
                list_all_devices()?
            } else {
                list_external_devices()?
            };

            if devices.is_empty() {
                if all {
                    println!("{}", "Nenhum dispositivo encontrado.".yellow());
                } else {
                    println!(
                        "{}",
                        "Nenhum disco externo encontrado. Use --all para listar todos.".yellow()
                    );
                }
            } else {
                let label = if all {
                    "disco(s)"
                } else {
                    "disco(s) externo(s)"
                };
                println!(
                    "\n{} {} encontrado(s):\n",
                    devices.len().to_string().bold(),
                    label
                );
                for dev in &devices {
                    formatter::print_device_info(dev);
                }
            }
        }
    }
    Ok(())
}

fn cmd_smart(device: &Path) -> hdtools::error::Result<()> {
    let backend = SmartctlBackend::new()?;
    let data = backend.get_smart_data(&device.display().to_string())?;
    formatter::print_smart_data(&data);
    formatter::print_smart_attributes(&data);
    Ok(())
}

fn cmd_scan(device: &Path, block_size_kib: u64) -> hdtools::error::Result<()> {
    println!(
        "\n{} Surface scan de {} (block size: {} KiB)\n",
        "SCAN".bold().cyan(),
        device.display().to_string().bold(),
        block_size_kib
    );
    let result = surface_scan(device, block_size_kib)?;
    formatter::print_scan_result(&result);
    Ok(())
}

fn cmd_bench(device: &Path, duration_secs: u64) -> hdtools::error::Result<()> {
    println!(
        "\n{} Benchmark de {} ({}s por teste)\n",
        "BENCH".bold().cyan(),
        device.display().to_string().bold(),
        duration_secs
    );

    println!("{}", "--- Leitura Sequencial ---".bold());
    let sequential = bench_sequential(device, duration_secs)?;

    println!("\n{}", "--- Leitura Aleatória 4K ---".bold());
    let random = bench_random(device, duration_secs)?;

    let result = BenchResult {
        device: device.display().to_string(),
        sequential,
        random,
    };
    formatter::print_bench_result(&result);
    Ok(())
}

fn cmd_temp(device: &Path, interval_secs: u64) -> hdtools::error::Result<()> {
    let rt = tokio::runtime::Runtime::new()
        .map_err(|e| hdtools::error::HdError::Other(e.to_string()))?;
    rt.block_on(monitor_temperature(device, interval_secs))
}

fn cmd_report(device: &Path, output: Option<PathBuf>) -> hdtools::error::Result<()> {
    generate_report(device, output.as_deref())
}
