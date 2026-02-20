use crate::bench::types::BenchResult;
use crate::device::types::DiskDevice;
use crate::scan::types::ScanResult;
use crate::smart::types::{HealthStatus, SmartData};
use bytesize::ByteSize;
use colored::Colorize;

pub fn print_device_info(dev: &DiskDevice) {
    let header = match &dev.alias {
        Some(alias) => format!("=== {} ({}) ===", alias.to_uppercase(), dev.path),
        None => format!("=== {} ===", dev.path),
    };
    println!("\n{}", header.bold().cyan());
    println!("  Modelo:       {}", dev.model.bold());
    println!("  Serial:       {}", dev.serial);
    println!("  Firmware:     {}", dev.firmware);
    println!("  Tamanho:      {}", dev.size);
    println!(
        "  Block (L/P):  {} / {}",
        dev.logical_block_size, dev.physical_block_size
    );
    println!(
        "  Tipo:         {}",
        if dev.rotational {
            "HDD (rotacional)"
        } else {
            "SSD"
        }
    );
    println!("  Transporte:   {}", dev.transport);

    if !dev.partitions.is_empty() {
        println!("  Partições:");
        for p in &dev.partitions {
            let mount = p.mountpoint.as_deref().unwrap_or("não montada");
            let fs = p.fstype.as_deref().unwrap_or("?");
            println!(
                "    {} {} [{}] → {}",
                p.name.bold(),
                p.size,
                fs,
                mount.dimmed()
            );
        }
    }
}

pub fn print_smart_data(data: &SmartData) {
    println!("\n{}", "=== SMART ===".bold().cyan());
    println!("  Modelo:    {}", data.device_model.bold());
    println!("  Serial:    {}", data.serial_number);
    println!("  Firmware:  {}", data.firmware_version);

    let status = if data.smart_status_passed {
        "PASSED".green().bold()
    } else {
        "FAILED".red().bold()
    };
    println!("  Status:    {status}");

    if let Some(t) = data.temperature {
        println!("  Temp:      {}°C", t);
    }
    if let Some(h) = data.power_on_hours {
        let days = h / 24;
        println!("  Power-On:  {} horas ({} dias)", h, days);
    }
    if let Some(c) = data.power_cycle_count {
        println!("  Ciclos:    {}", c);
    }

    let health_colored = match data.health {
        HealthStatus::Good => format!("{} ({})", data.health, data.health_score)
            .green()
            .bold(),
        HealthStatus::Warning => format!("{} ({})", data.health, data.health_score)
            .yellow()
            .bold(),
        HealthStatus::Critical => format!("{} ({})", data.health, data.health_score)
            .red()
            .bold(),
        HealthStatus::Unknown => format!("{} ({})", data.health, data.health_score).dimmed(),
    };
    println!("  Saúde:     {health_colored}");
}

pub fn print_smart_attributes(data: &SmartData) {
    use crate::output::table::smart_table;
    let table = smart_table(&data.attributes);
    println!("\n{table}");
}

pub fn print_scan_result(result: &ScanResult) {
    println!("\n{}", "=== Surface Scan ===".bold().cyan());
    println!("  Dispositivo:  {}", result.device.bold());
    println!("  Tamanho:      {}", result.total_size);
    println!("  Escaneado:    {}", result.scanned_size);
    println!("  Tempo:        {:.1}s", result.elapsed.as_secs_f64());
    println!("  Velocidade:   {:.1} MB/s", result.avg_speed);

    if result.bad_blocks.is_empty() {
        println!("  Bad blocks:   {} Nenhum", "✓".green().bold());
    } else {
        println!(
            "  Bad blocks:   {} {}",
            "✗".red().bold(),
            format!("{} encontrado(s)", result.bad_blocks.len()).red()
        );
        for bb in &result.bad_blocks {
            println!(
                "    {} offset={} size={} ({})",
                "BAD".red().bold(),
                format_offset(bb.offset),
                ByteSize::b(bb.size),
                bb.error.dimmed()
            );
        }
    }

    if !result.slow_blocks.is_empty() {
        println!(
            "  Blocos lentos: {} {}",
            "!".yellow().bold(),
            format!("{} encontrado(s)", result.slow_blocks.len()).yellow()
        );
        for sb in result.slow_blocks.iter().take(10) {
            println!(
                "    {} offset={} ({}ms)",
                "SLOW".yellow(),
                format_offset(sb.offset),
                sb.read_time_ms
            );
        }
        if result.slow_blocks.len() > 10 {
            println!("    ... e mais {}", result.slow_blocks.len() - 10);
        }
    }
}

pub fn print_bench_result(result: &BenchResult) {
    println!("\n{}", "=== Benchmark ===".bold().cyan());
    println!("  Dispositivo: {}\n", result.device.bold());

    println!("  {}", "Leitura Sequencial:".bold());
    println!(
        "    Throughput: {:.1} MB/s",
        result.sequential.throughput_mbps
    );
    println!(
        "    Total lido: {}",
        ByteSize::b(result.sequential.total_read)
    );
    println!(
        "    Duração:    {:.1}s",
        result.sequential.elapsed.as_secs_f64()
    );

    println!("\n  {}", "Leitura Aleatória 4K:".bold());
    println!("    IOPS:       {:.0}", result.random.iops);
    println!("    Operações:  {}", result.random.total_ops);
    println!(
        "    Duração:    {:.1}s",
        result.random.elapsed.as_secs_f64()
    );
    println!("    Latência:");
    println!("      Média:  {:.0} µs", result.random.latency_avg_us);
    println!("      p50:    {:.0} µs", result.random.latency_p50_us);
    println!("      p95:    {:.0} µs", result.random.latency_p95_us);
    println!("      p99:    {:.0} µs", result.random.latency_p99_us);
}

fn format_offset(offset: u64) -> String {
    if offset >= 1_073_741_824 {
        format!("{:.2} GiB", offset as f64 / 1_073_741_824.0)
    } else if offset >= 1_048_576 {
        format!("{:.2} MiB", offset as f64 / 1_048_576.0)
    } else {
        format!("{} B", offset)
    }
}
