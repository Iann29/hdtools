use crate::bench::random::bench_random;
use crate::bench::sequential::bench_sequential;
use crate::device::types::Partition;
use crate::error::HdError;
use crate::media::types::MediaScanResult;
use crate::scan::reader::{get_device_size, open_direct, read_at, AlignedBuffer};
use crate::scan::types::{BadBlock, SlowBlock, SLOW_BLOCK_THRESHOLD_MS};
use crate::smart::backend::SmartBackend;
use crate::smart::smartctl::SmartctlBackend;
use crate::tui::app::TaskMessage;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Instant;

/// Carrega dados SMART em background
pub fn spawn_smart(device_path: String, tx: mpsc::Sender<TaskMessage>) {
    std::thread::spawn(move || {
        let backend = match SmartctlBackend::new() {
            Ok(b) => b,
            Err(e) => {
                let _ = tx.send(TaskMessage::SmartError(e.to_string()));
                return;
            }
        };
        match backend.get_smart_data(&device_path) {
            Ok(data) => {
                let _ = tx.send(TaskMessage::SmartLoaded(data));
            }
            Err(e) => {
                let _ = tx.send(TaskMessage::SmartError(e.to_string()));
            }
        }
    });
}

/// Surface scan em background com progresso
pub fn spawn_scan(device_path: String, tx: mpsc::Sender<TaskMessage>) {
    std::thread::spawn(move || {
        let path = PathBuf::from(&device_path);
        let total = match get_device_size(&path) {
            Ok(s) => s,
            Err(e) => {
                let _ = tx.send(TaskMessage::ScanError(e.to_string()));
                return;
            }
        };

        let file = match open_direct(&path) {
            Ok(f) => f,
            Err(e) => {
                let _ = tx.send(TaskMessage::ScanError(e.to_string()));
                return;
            }
        };

        let block_size: u64 = 1024 * 1024; // 1 MiB
        let sector_size: u64 = 4096;
        let mut buf = AlignedBuffer::new(block_size as usize);
        let mut offset: u64 = 0;
        let mut bad_blocks = Vec::new();
        let mut slow_blocks = Vec::new();
        let start = Instant::now();
        let mut last_progress = Instant::now();

        while offset < total {
            let remaining = total - offset;
            let to_read = if remaining < block_size {
                let aligned = (remaining / sector_size) * sector_size;
                if aligned == 0 {
                    break;
                }
                aligned
            } else {
                block_size
            };

            if buf.len() != to_read as usize {
                buf = AlignedBuffer::new(to_read as usize);
            }

            let block_start = Instant::now();
            match read_at(&file, &mut buf, offset) {
                Ok(_) => {
                    let elapsed_ms = block_start.elapsed().as_millis() as u64;
                    if elapsed_ms > SLOW_BLOCK_THRESHOLD_MS {
                        let sb = SlowBlock {
                            offset,
                            size: to_read,
                            read_time_ms: elapsed_ms,
                        };
                        let _ = tx.send(TaskMessage::ScanSlowBlock(sb.clone()));
                        slow_blocks.push(sb);
                    }
                }
                Err(e) => {
                    // Drill down em setores de 4K
                    let mut sector_buf = AlignedBuffer::new(sector_size as usize);
                    let mut so = offset;
                    let end = offset + to_read;
                    while so < end {
                        if read_at(&file, &mut sector_buf, so).is_err() {
                            let bb = BadBlock {
                                offset: so,
                                size: sector_size,
                                error: format!("Setor defeituoso: {e}"),
                            };
                            let _ = tx.send(TaskMessage::ScanBadBlock(bb.clone()));
                            bad_blocks.push(bb);
                        }
                        so += sector_size;
                    }
                }
            }

            offset += to_read;

            // Envia progresso a cada 100ms
            if last_progress.elapsed().as_millis() > 100 {
                let _ = tx.send(TaskMessage::ScanProgress {
                    bytes_read: offset,
                    total,
                });
                last_progress = Instant::now();
            }
        }

        let elapsed = start.elapsed().as_secs_f64();
        let avg_speed = if elapsed > 0.0 {
            offset as f64 / 1_048_576.0 / elapsed
        } else {
            0.0
        };

        let _ = tx.send(TaskMessage::ScanProgress {
            bytes_read: total,
            total,
        });
        let _ = tx.send(TaskMessage::ScanComplete {
            bad_blocks,
            slow_blocks,
            elapsed_secs: elapsed,
            avg_speed,
        });
    });
}

/// Benchmark em background (sequencial + random)
pub fn spawn_bench(device_path: String, duration_secs: u64, tx: mpsc::Sender<TaskMessage>) {
    std::thread::spawn(move || {
        let path = PathBuf::from(&device_path);

        // Fase 1: Sequencial com progresso customizado
        // Usamos a mesma lógica do bench::sequential mas com progresso via channel
        match run_seq_bench_with_progress(&path, duration_secs, &tx) {
            Ok(result) => {
                let _ = tx.send(TaskMessage::BenchSeqComplete(result));
            }
            Err(e) => {
                let _ = tx.send(TaskMessage::BenchError(e.to_string()));
                return;
            }
        }

        // Fase 2: Random com progresso
        match run_rand_bench_with_progress(&path, duration_secs, &tx) {
            Ok(result) => {
                let _ = tx.send(TaskMessage::BenchRandComplete(result));
            }
            Err(e) => {
                let _ = tx.send(TaskMessage::BenchError(e.to_string()));
            }
        }
    });
}

fn run_seq_bench_with_progress(
    path: &Path,
    duration_secs: u64,
    tx: &mpsc::Sender<TaskMessage>,
) -> crate::error::Result<crate::bench::types::SequentialResult> {
    use crate::scan::reader::{get_device_size, open_direct, read_at, AlignedBuffer};
    use std::time::Duration;

    if duration_secs == 0 {
        return Err(HdError::Other(
            "duração inválida: use um valor maior que 0 segundo".into(),
        ));
    }

    let device_size = get_device_size(path)?;
    if device_size < 4096 {
        return Err(HdError::Other(format!(
            "dispositivo muito pequeno para benchmark sequencial ({} bytes)",
            device_size
        )));
    }

    let file = open_direct(path)?;
    let max_block_size: u64 = 1024 * 1024;
    let block_size = max_block_size.min((device_size / 4096) * 4096);
    let mut buf = AlignedBuffer::new(block_size as usize);
    let max_dur = Duration::from_secs(duration_secs);

    let mut offset: u64 = 0;
    let mut total_read: u64 = 0;
    let start = Instant::now();
    let mut last_report = Instant::now();

    loop {
        let elapsed = start.elapsed();
        if elapsed >= max_dur {
            break;
        }
        if offset + block_size > device_size {
            offset = 0;
        }
        if let Ok(n) = read_at(&file, &mut buf, offset) {
            total_read += n as u64;
            offset += block_size;
        } else {
            offset += block_size;
        }

        if last_report.elapsed().as_millis() > 200 {
            let throughput = total_read as f64 / 1_048_576.0 / elapsed.as_secs_f64().max(0.001);
            let _ = tx.send(TaskMessage::BenchSeqProgress {
                throughput,
                elapsed_secs: elapsed.as_secs_f64(),
                total_secs: duration_secs as f64,
            });
            last_report = Instant::now();
        }
    }

    let elapsed = start.elapsed();
    let throughput = total_read as f64 / 1_048_576.0 / elapsed.as_secs_f64().max(f64::EPSILON);

    Ok(crate::bench::types::SequentialResult {
        throughput_mbps: throughput,
        total_read,
        elapsed,
    })
}

fn run_rand_bench_with_progress(
    path: &Path,
    duration_secs: u64,
    tx: &mpsc::Sender<TaskMessage>,
) -> crate::error::Result<crate::bench::types::RandomResult> {
    use crate::scan::reader::{get_device_size, open_direct, read_at, AlignedBuffer};
    use rand::Rng;
    use std::time::Duration;

    if duration_secs == 0 {
        return Err(HdError::Other(
            "duração inválida: use um valor maior que 0 segundo".into(),
        ));
    }

    let device_size = get_device_size(path)?;
    let file = open_direct(path)?;
    let block_size: u64 = 4096;
    let mut buf = AlignedBuffer::new(block_size as usize);
    let mut rng = rand::rng();
    let max_blocks = device_size / block_size;
    if max_blocks == 0 {
        return Err(HdError::Other(format!(
            "dispositivo muito pequeno para benchmark random 4K ({} bytes)",
            device_size
        )));
    }

    let max_dur = Duration::from_secs(duration_secs);

    const MAX_LATENCY_SAMPLES: usize = 200_000;
    let mut latencies: Vec<u64> = Vec::with_capacity(MAX_LATENCY_SAMPLES);
    let mut successful_reads: u64 = 0;
    let mut total_ops: u64 = 0;
    let start = Instant::now();
    let mut last_report = Instant::now();

    loop {
        let elapsed = start.elapsed();
        if elapsed >= max_dur {
            break;
        }

        let block_idx: u64 = rng.random_range(0..max_blocks);
        let offset = block_idx * block_size;

        let op_start = Instant::now();
        if read_at(&file, &mut buf, offset).is_ok() {
            let lat = op_start.elapsed().as_micros() as u64;
            successful_reads += 1;
            if latencies.len() < MAX_LATENCY_SAMPLES {
                latencies.push(lat);
            } else {
                let replace_at = rng.random_range(0..successful_reads);
                if replace_at < MAX_LATENCY_SAMPLES as u64 {
                    latencies[replace_at as usize] = lat;
                }
            }
        }
        total_ops += 1;

        if last_report.elapsed().as_millis() > 200 {
            let iops = total_ops as f64 / elapsed.as_secs_f64();
            let _ = tx.send(TaskMessage::BenchRandProgress {
                iops,
                elapsed_secs: elapsed.as_secs_f64(),
                total_secs: duration_secs as f64,
            });
            last_report = Instant::now();
        }
    }

    let elapsed = start.elapsed();
    let iops = total_ops as f64 / elapsed.as_secs_f64().max(f64::EPSILON);
    latencies.sort_unstable();
    let len = latencies.len();

    let (avg, p50, p95, p99) = if len > 0 {
        let avg = latencies.iter().sum::<u64>() as f64 / len as f64;
        let p50 = latencies[len * 50 / 100] as f64;
        let p95 = latencies[len * 95 / 100] as f64;
        let p99 = latencies[len * 99 / 100] as f64;
        (avg, p50, p95, p99)
    } else {
        (0.0, 0.0, 0.0, 0.0)
    };

    Ok(crate::bench::types::RandomResult {
        iops,
        total_ops,
        elapsed,
        latency_avg_us: avg,
        latency_p50_us: p50,
        latency_p95_us: p95,
        latency_p99_us: p99,
    })
}

/// Monitor de temperatura em background
pub fn spawn_temp(device_path: String, tx: mpsc::Sender<TaskMessage>) {
    std::thread::spawn(move || {
        let backend = match SmartctlBackend::new() {
            Ok(b) => b,
            Err(e) => {
                let _ = tx.send(TaskMessage::TempError(e.to_string()));
                return;
            }
        };

        loop {
            match backend.get_temperature(&device_path) {
                Ok(Some(temp)) => {
                    let timestamp = chrono::Local::now().format("%H:%M:%S").to_string();
                    let _ = tx.send(TaskMessage::TempReading { temp, timestamp });
                }
                Ok(None) => {
                    let _ = tx.send(TaskMessage::TempError("N/A".into()));
                }
                Err(e) => {
                    let _ = tx.send(TaskMessage::TempError(e.to_string()));
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
    });
}

/// Gera relatório JSON em background
pub fn spawn_report(device_path: String, output_path: String, tx: mpsc::Sender<TaskMessage>) {
    std::thread::spawn(move || {
        let path = PathBuf::from(&device_path);
        let device_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown");

        let _ = tx.send(TaskMessage::ReportProgress(
            "Coletando info do dispositivo...".into(),
        ));
        let device = match crate::device::info::get_device_info(device_name) {
            Ok(d) => d,
            Err(e) => {
                let _ = tx.send(TaskMessage::ReportError(e.to_string()));
                return;
            }
        };

        let _ = tx.send(TaskMessage::ReportProgress("Lendo SMART...".into()));
        let backend = match SmartctlBackend::new() {
            Ok(b) => b,
            Err(e) => {
                let _ = tx.send(TaskMessage::ReportError(e.to_string()));
                return;
            }
        };
        let smart = match backend.get_smart_data(&device_path) {
            Ok(d) => d,
            Err(e) => {
                let _ = tx.send(TaskMessage::ReportError(e.to_string()));
                return;
            }
        };

        let _ = tx.send(TaskMessage::ReportProgress(
            "Surface scan (pode demorar)...".into(),
        ));
        let scan = match crate::scan::surface::surface_scan(&path, 1024) {
            Ok(r) => r,
            Err(e) => {
                let _ = tx.send(TaskMessage::ReportError(e.to_string()));
                return;
            }
        };

        let _ = tx.send(TaskMessage::ReportProgress(
            "Benchmark sequencial...".into(),
        ));
        let sequential = match bench_sequential(&path, 15) {
            Ok(r) => r,
            Err(e) => {
                let _ = tx.send(TaskMessage::ReportError(e.to_string()));
                return;
            }
        };

        let _ = tx.send(TaskMessage::ReportProgress("Benchmark random...".into()));
        let random = match bench_random(&path, 15) {
            Ok(r) => r,
            Err(e) => {
                let _ = tx.send(TaskMessage::ReportError(e.to_string()));
                return;
            }
        };

        let bench = crate::bench::types::BenchResult {
            device: device_path.clone(),
            sequential,
            random,
        };

        let report = crate::report::types::FullReport {
            timestamp: chrono::Local::now().to_rfc3339(),
            device,
            smart,
            scan,
            bench,
        };

        match serde_json::to_string_pretty(&report) {
            Ok(json) => {
                if let Err(e) = std::fs::write(&output_path, &json) {
                    let _ = tx.send(TaskMessage::ReportError(e.to_string()));
                    return;
                }
                let _ = tx.send(TaskMessage::ReportComplete(output_path));
            }
            Err(e) => {
                let _ = tx.send(TaskMessage::ReportError(e.to_string()));
            }
        }
    });
}

/// Scan de midias nas particoes em background
pub fn spawn_media_scan(
    partitions: Vec<Partition>,
    include_docs: bool,
    tx: mpsc::Sender<TaskMessage>,
) {
    std::thread::spawn(move || {
        let (scan_tx, scan_rx) = mpsc::channel();

        let partitions_clone = partitions.clone();
        let scan_handle = std::thread::spawn(move || {
            crate::media::scanner::scan_partitions(&partitions_clone, include_docs, scan_tx);
        });

        // Repassa mensagens do scanner para o canal principal
        for msg in scan_rx {
            match msg {
                crate::media::scanner::ScanProgress::FilesFound {
                    count,
                    current_path,
                } => {
                    let _ = tx.send(TaskMessage::MediaScanProgress {
                        files_found: count,
                        current_path,
                    });
                }
                crate::media::scanner::ScanProgress::Complete(result) => {
                    let _ = tx.send(TaskMessage::MediaScanComplete(result));
                }
                crate::media::scanner::ScanProgress::Error(e) => {
                    let _ = tx.send(TaskMessage::MediaScanError(e));
                }
                crate::media::scanner::ScanProgress::Log(msg) => {
                    let _ = tx.send(TaskMessage::LogEntry(format!("[media] {}", msg)));
                }
            }
        }

        let _ = scan_handle.join();
    });
}

/// Desmonta particao em background
pub fn spawn_repair_unmount(path: String, tx: mpsc::Sender<TaskMessage>) {
    std::thread::spawn(
        move || match crate::repair::executor::unmount_partition(&path) {
            Ok(()) => {
                let _ = tx.send(TaskMessage::RepairUnmountDone);
            }
            Err(e) => {
                let _ = tx.send(TaskMessage::RepairUnmountError(e));
            }
        },
    );
}

/// Diagnostico (dry-run) em background
pub fn spawn_repair_diagnose(path: String, fstype: String, tx: mpsc::Sender<TaskMessage>) {
    std::thread::spawn(move || {
        let Some((tool, args)) = crate::repair::executor::build_diagnose_args(&fstype, &path)
        else {
            let _ = tx.send(TaskMessage::RepairDiagError(format!(
                "Filesystem '{}' nao suportado para diagnostico",
                fstype
            )));
            return;
        };

        match crate::repair::executor::run_privileged(&tool, &args) {
            Ok((exit_code, output)) => {
                let output_lines = crate::repair::executor::parse_output_lines(&output);
                let has_errors = exit_code != 0;
                let summary = if has_errors {
                    format!("Problemas encontrados (exit code {})", exit_code)
                } else {
                    "Nenhum problema encontrado".into()
                };

                let _ = tx.send(TaskMessage::RepairDiagComplete(
                    crate::repair::types::DiagnosisResult {
                        partition: path,
                        fstype,
                        tool_used: tool,
                        exit_code,
                        output_lines,
                        has_errors,
                        summary,
                    },
                ));
            }
            Err(e) => {
                let _ = tx.send(TaskMessage::RepairDiagError(e));
            }
        }
    });
}

/// Reparo real em background
pub fn spawn_repair_fix(path: String, fstype: String, tx: mpsc::Sender<TaskMessage>) {
    std::thread::spawn(move || {
        let Some((tool, args)) = crate::repair::executor::build_repair_args(&fstype, &path) else {
            let _ = tx.send(TaskMessage::RepairFixError(format!(
                "Filesystem '{}' nao suportado para reparo",
                fstype
            )));
            return;
        };

        match crate::repair::executor::run_privileged(&tool, &args) {
            Ok((exit_code, output)) => {
                let output_lines = crate::repair::executor::parse_output_lines(&output);
                let success = exit_code == 0
                    || (exit_code == 1
                        && (fstype == "ext2" || fstype == "ext3" || fstype == "ext4"));
                let summary = if success {
                    "Reparo concluido com sucesso!".into()
                } else {
                    format!("Reparo finalizado com erros (exit code {})", exit_code)
                };

                let _ = tx.send(TaskMessage::RepairFixComplete(
                    crate::repair::types::RepairResult {
                        partition: path,
                        fstype,
                        tool_used: tool,
                        exit_code,
                        output_lines,
                        success,
                        summary,
                    },
                ));
            }
            Err(e) => {
                let _ = tx.send(TaskMessage::RepairFixError(e));
            }
        }
    });
}

/// Formata disco em background: unmount -> wipefs -> parted -> mkfs -> mount
pub fn spawn_format(
    disk_path: String,
    fs: crate::format::types::FormatFs,
    partitions: Vec<(String, Option<String>)>,
    tx: mpsc::Sender<TaskMessage>,
) {
    std::thread::spawn(move || {
        match crate::format::executor::format_disk(&disk_path, fs, &partitions, &tx) {
            Ok(result) => {
                let partition_path = result.partition_path.clone();
                let _ = tx.send(TaskMessage::FormatComplete(result));

                // Tenta montar a particao recem-formatada
                match crate::format::executor::mount_new_partition(&partition_path) {
                    Ok(mp) => {
                        let _ = tx.send(TaskMessage::FormatMountDone(mp));
                    }
                    Err(e) => {
                        let _ = tx.send(TaskMessage::FormatMountError(e));
                    }
                }
            }
            Err(e) => {
                let _ = tx.send(TaskMessage::FormatError(e));
            }
        }
    });
}

/// Conta arquivos e bytes de um source em background
pub fn spawn_format_count_source(index: usize, path: PathBuf, tx: mpsc::Sender<TaskMessage>) {
    std::thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::format::copier::count_source(&path)
        }));
        match result {
            Ok((files, bytes)) => {
                let _ = tx.send(TaskMessage::FormatSourceCounted {
                    index,
                    files,
                    bytes,
                });
            }
            Err(_) => {
                // Envia contagem zerada para nao travar a UI
                let _ = tx.send(TaskMessage::FormatSourceCounted {
                    index,
                    files: 0,
                    bytes: 0,
                });
            }
        }
    });
}

/// Copia multiplas fontes de volta ao disco formatado em background
pub fn spawn_format_copy(
    sources: Vec<crate::format::types::CopySource>,
    mount_point: PathBuf,
    tx: mpsc::Sender<TaskMessage>,
) {
    std::thread::spawn(move || {
        let total_files: usize = sources.iter().map(|s| s.files).sum();
        let total_bytes: u64 = sources.iter().map(|s| s.bytes).sum();
        let _ = tx.send(TaskMessage::LogEntry(format!(
            "[format-copy] Iniciando copia: {} fonte(s), {} arquivos, {:.1} MB -> {}",
            sources.len(),
            total_files,
            total_bytes as f64 / 1_048_576.0,
            mount_point.display()
        )));

        let (copy_tx, copy_rx) = mpsc::channel();

        let dest = mount_point.clone();
        let copy_handle = std::thread::spawn(move || {
            crate::format::copier::copy_sources(&sources, &dest, copy_tx);
        });

        for msg in copy_rx {
            match msg {
                crate::format::copier::FormatCopyProgress::Progress {
                    source_index,
                    files_copied,
                    files_total,
                    bytes_copied,
                    bytes_total,
                    bytes_per_sec,
                    current_file,
                } => {
                    let _ = tx.send(TaskMessage::FormatCopyProgress {
                        source_index,
                        files_copied,
                        files_total,
                        bytes_copied,
                        bytes_total,
                        bytes_per_sec,
                        current_file,
                    });
                }
                crate::format::copier::FormatCopyProgress::Complete { elapsed_secs } => {
                    let _ = tx.send(TaskMessage::LogEntry(format!(
                        "[format-copy] Copia concluida em {:.1}s",
                        elapsed_secs
                    )));
                    let _ = tx.send(TaskMessage::FormatCopyComplete { elapsed_secs });
                }
                crate::format::copier::FormatCopyProgress::Error(e) => {
                    let _ = tx.send(TaskMessage::LogEntry(format!("[format-copy] ERRO: {}", e)));
                    let _ = tx.send(TaskMessage::FormatCopyError(e));
                }
            }
        }

        let _ = copy_handle.join();
    });
}

/// Copia de midias em background
pub fn spawn_media_copy(result: MediaScanResult, dest: PathBuf, tx: mpsc::Sender<TaskMessage>) {
    std::thread::spawn(move || {
        let (copy_tx, copy_rx) = mpsc::channel();

        let result_clone = result.clone();
        let dest_clone = dest.clone();
        let copy_handle = std::thread::spawn(move || {
            crate::media::copier::copy_media(&result_clone, &dest_clone, copy_tx);
        });

        for msg in copy_rx {
            match msg {
                crate::media::copier::CopyProgress::Progress {
                    files_copied,
                    files_total,
                    current_file,
                } => {
                    let _ = tx.send(TaskMessage::MediaCopyProgress {
                        files_copied,
                        files_total,
                        current_file,
                    });
                }
                crate::media::copier::CopyProgress::FileSkipped { file, error } => {
                    let _ = tx.send(TaskMessage::LogEntry(format!(
                        "[media-copy] PULADO: {} — {}",
                        file, error
                    )));
                }
                crate::media::copier::CopyProgress::Complete { skipped } => {
                    if skipped > 0 {
                        let _ = tx.send(TaskMessage::LogEntry(format!(
                            "[media-copy] Copia concluida com {} arquivo(s) pulado(s)",
                            skipped
                        )));
                    } else {
                        let _ = tx.send(TaskMessage::LogEntry(
                            "[media-copy] Copia concluida com sucesso, 0 erros".into(),
                        ));
                    }
                    let _ = tx.send(TaskMessage::MediaCopyComplete { skipped });
                }
                crate::media::copier::CopyProgress::Error(e) => {
                    let _ = tx.send(TaskMessage::LogEntry(format!(
                        "[media-copy] ERRO FATAL: {}",
                        e
                    )));
                    let _ = tx.send(TaskMessage::MediaCopyError(e));
                }
            }
        }

        let _ = copy_handle.join();
    });
}
