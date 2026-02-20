use super::types::FullReport;
use crate::bench::random::bench_random;
use crate::bench::sequential::bench_sequential;
use crate::bench::types::BenchResult;
use crate::device::info::get_device_info;
use crate::error::Result;
use crate::output::formatter;
use crate::scan::surface::surface_scan;
use crate::smart::backend::SmartBackend;
use crate::smart::smartctl::SmartctlBackend;
use colored::Colorize;
use std::path::Path;

pub fn generate_report(device_path: &Path, output_file: Option<&Path>) -> Result<()> {
    let device_name = device_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown");

    println!(
        "\n{} Gerando relatório completo para {} ...\n",
        "REPORT".bold().magenta(),
        device_path.display().to_string().bold()
    );

    // 1. Device Info
    println!(
        "{}",
        "[ 1/4 ] Coletando informações do dispositivo...".dimmed()
    );
    let device = get_device_info(device_name)?;
    formatter::print_device_info(&device);

    // 2. SMART
    println!("\n{}", "[ 2/4 ] Lendo dados SMART...".dimmed());
    let backend = SmartctlBackend::new()?;
    let smart = backend.get_smart_data(&device_path.display().to_string())?;
    formatter::print_smart_data(&smart);
    formatter::print_smart_attributes(&smart);

    // 3. Surface Scan (usa 1 MiB blocks)
    println!("\n{}", "[ 3/4 ] Executando surface scan...".dimmed());
    let scan = surface_scan(device_path, 1024)?;
    formatter::print_scan_result(&scan);

    // 4. Benchmark (15s cada para report, mais curto que bench standalone)
    println!("\n{}", "[ 4/4 ] Executando benchmark...".dimmed());
    let sequential = bench_sequential(device_path, 15)?;
    let random = bench_random(device_path, 15)?;
    let bench = BenchResult {
        device: device_path.display().to_string(),
        sequential,
        random,
    };
    formatter::print_bench_result(&bench);

    // Gera JSON se output foi especificado
    if let Some(out_path) = output_file {
        let report = FullReport {
            timestamp: chrono::Local::now().to_rfc3339(),
            device,
            smart,
            scan,
            bench,
        };

        let json = serde_json::to_string_pretty(&report)?;
        std::fs::write(out_path, &json)?;
        println!(
            "\n{} Relatório salvo em: {}",
            "OK".green().bold(),
            out_path.display().to_string().bold()
        );
    }

    println!("\n{}", "Relatório concluído.".green().bold());
    Ok(())
}
