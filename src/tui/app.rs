use crate::bench::types::{RandomResult, SequentialResult};
use crate::device::types::DiskDevice;
use crate::format::types::{CopySource, FormatResult, FormatStep};
use crate::media::types::MediaScanResult;
use crate::repair::types::{DiagnosisResult, RepairPartitionInfo, RepairResult};
use crate::scan::types::{BadBlock, SlowBlock};
use crate::smart::types::SmartData;
use std::collections::VecDeque;
use std::sync::mpsc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Dashboard,
    Smart,
    Scan,
    Bench,
    Temp,
    Report,
    Media,
    Repair,
    Format,
    Logs,
}

impl Tab {
    pub const ALL: [Tab; 10] = [
        Tab::Dashboard,
        Tab::Smart,
        Tab::Scan,
        Tab::Bench,
        Tab::Temp,
        Tab::Report,
        Tab::Media,
        Tab::Repair,
        Tab::Format,
        Tab::Logs,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Tab::Dashboard => "Discos",
            Tab::Smart => "Saude",
            Tab::Scan => "Verificar",
            Tab::Bench => "Velocidade",
            Tab::Temp => "Temperatura",
            Tab::Report => "Relatorio",
            Tab::Media => "Midias",
            Tab::Repair => "Reparar",
            Tab::Format => "Formatar",
            Tab::Logs => "Logs",
        }
    }

    pub fn index(&self) -> usize {
        Tab::ALL.iter().position(|t| t == self).unwrap_or(0)
    }

    pub fn from_index(i: usize) -> Tab {
        Tab::ALL.get(i).copied().unwrap_or(Tab::Dashboard)
    }

    pub fn next(&self) -> Tab {
        let i = (self.index() + 1) % Tab::ALL.len();
        Tab::from_index(i)
    }

    pub fn prev(&self) -> Tab {
        let i = if self.index() == 0 {
            Tab::ALL.len() - 1
        } else {
            self.index() - 1
        };
        Tab::from_index(i)
    }
}

/// Mensagens enviadas por threads de background para o main loop
pub enum TaskMessage {
    // SMART
    SmartLoaded(SmartData),
    SmartError(String),

    // Scan
    ScanProgress {
        bytes_read: u64,
        total: u64,
    },
    ScanBadBlock(BadBlock),
    ScanSlowBlock(SlowBlock),
    ScanComplete {
        bad_blocks: Vec<BadBlock>,
        slow_blocks: Vec<SlowBlock>,
        elapsed_secs: f64,
        avg_speed: f64,
    },
    ScanError(String),

    // Bench
    BenchSeqProgress {
        throughput: f64,
        elapsed_secs: f64,
        total_secs: f64,
    },
    BenchSeqComplete(SequentialResult),
    BenchRandProgress {
        iops: f64,
        elapsed_secs: f64,
        total_secs: f64,
    },
    BenchRandComplete(RandomResult),
    BenchError(String),

    // Temp
    TempReading {
        temp: i64,
        timestamp: String,
    },
    TempError(String),

    // Report
    ReportProgress(String),
    ReportComplete(String),
    ReportError(String),

    // Media
    MediaScanProgress {
        files_found: u64,
        current_path: String,
    },
    MediaScanComplete(MediaScanResult),
    MediaScanError(String),
    MediaCopyProgress {
        files_copied: usize,
        files_total: usize,
        current_file: String,
    },
    MediaCopyComplete {
        skipped: usize,
    },
    MediaCopyError(String),

    // Log
    LogEntry(String),

    // Repair
    RepairUnmountDone,
    RepairUnmountError(String),
    RepairDiagComplete(DiagnosisResult),
    RepairDiagError(String),
    RepairFixComplete(RepairResult),
    RepairFixError(String),

    // Format
    FormatStepProgress(FormatStep),
    FormatComplete(FormatResult),
    FormatError(String),
    FormatMountDone(String),
    FormatMountError(String),
    FormatSourceCounted {
        index: usize,
        files: usize,
        bytes: u64,
    },
    FormatCopyProgress {
        source_index: usize,
        files_copied: usize,
        files_total: usize,
        bytes_copied: u64,
        bytes_total: u64,
        bytes_per_sec: f64,
        current_file: String,
    },
    FormatCopyComplete {
        elapsed_secs: f64,
    },
    FormatCopyError(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchPhase {
    Idle,
    Sequential,
    Random,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaPhase {
    Idle,
    Scanning,
    ScanDone,
    Copying,
    CopyDone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepairPhase {
    Idle,
    Unmounting,
    Diagnosing,
    DiagDone,
    Repairing,
    RepairDone,
}

#[derive(Debug, Clone)]
pub enum RepairPendingAction {
    None,
    StartDiagnose { path: String, fstype: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatPhase {
    Idle,
    SelectFs,
    Confirm,
    Formatting,
    FormatDone,
    SelectSource,
    Copying,
    CopyDone,
}

#[derive(Debug, Clone)]
pub enum FormatPendingAction {
    StartCopy {
        sources: Vec<CopySource>,
        mount_point: String,
    },
    CountSource {
        index: usize,
        path: String,
    },
}

pub struct App {
    pub running: bool,
    pub tab: Tab,

    // Devices
    pub devices: Vec<DiskDevice>,
    pub selected_device: usize,

    // SMART
    pub smart_data: Option<SmartData>,
    pub smart_loading: bool,
    pub smart_error: Option<String>,
    pub smart_scroll: usize,

    // Scan
    pub scan_running: bool,
    pub scan_bytes_read: u64,
    pub scan_total: u64,
    pub scan_bad_blocks: Vec<BadBlock>,
    pub scan_slow_blocks: Vec<SlowBlock>,
    pub scan_result_msg: Option<String>,
    pub scan_elapsed: f64,
    pub scan_speed: f64,
    pub scan_scroll: usize,

    // Bench
    pub bench_running: bool,
    pub bench_phase: BenchPhase,
    pub bench_seq_throughput: f64,
    pub bench_seq_progress: f64,
    pub bench_rand_iops: f64,
    pub bench_rand_progress: f64,
    pub bench_seq_result: Option<SequentialResult>,
    pub bench_rand_result: Option<RandomResult>,
    pub bench_error: Option<String>,

    // Temp
    pub temp_running: bool,
    pub temp_history: Vec<(String, f64)>,
    pub temp_current: Option<i64>,
    pub temp_error: Option<String>,

    // Report
    pub report_running: bool,
    pub report_log: Vec<String>,
    pub report_result: Option<String>,

    // Media
    pub media_phase: MediaPhase,
    pub media_scan_files_found: u64,
    pub media_scan_current: String,
    pub media_scan_result: Option<MediaScanResult>,
    pub media_copy_progress: (usize, usize),
    pub media_copy_current: String,
    pub media_dest_path: Option<String>,
    pub media_error: Option<String>,
    pub media_scroll: usize,
    pub media_selected_type: usize,
    pub media_include_docs: bool,

    // Logs
    pub log_entries: Vec<String>,
    pub logs_scroll: usize,
    pub logs_copied: bool,

    // Repair
    pub repair_phase: RepairPhase,
    pub repair_partitions: Vec<RepairPartitionInfo>,
    pub repair_selected_partition: usize,
    pub repair_diagnosis: Option<DiagnosisResult>,
    pub repair_result: Option<RepairResult>,
    pub repair_error: Option<String>,
    pub repair_scroll: usize,
    pub repair_confirm_visible: bool,
    pub repair_pending: RepairPendingAction,

    // Format
    pub format_phase: FormatPhase,
    pub format_selected_fs: usize,
    pub format_confirm_count: u8,
    pub format_confirm_input: String,
    pub format_result: Option<FormatResult>,
    pub format_error: Option<String>,
    pub format_step_log: Vec<FormatStep>,
    pub format_source_input: String,
    pub format_sources: Vec<CopySource>,
    pub format_copy_files: (usize, usize),
    pub format_copy_bytes: (u64, u64),
    pub format_copy_current: String,
    pub format_copy_source_idx: usize,
    pub format_copy_speed: f64,
    pub format_copy_elapsed: f64,
    pub format_mount_point: Option<String>,
    pub format_pending: VecDeque<FormatPendingAction>,
    pub format_scroll: usize,

    // Background channel
    pub task_tx: mpsc::Sender<TaskMessage>,
    pub task_rx: mpsc::Receiver<TaskMessage>,

    // Status
    pub status: String,
}

impl App {
    pub fn new(devices: Vec<DiskDevice>) -> Self {
        let (task_tx, task_rx) = mpsc::channel();
        let status = if devices.is_empty() {
            "Nenhum disco externo encontrado. Conecte um disco e pressione 'r'.".to_string()
        } else {
            let plural = if devices.len() == 1 {
                "disco encontrado"
            } else {
                "discos encontrados"
            };
            format!("{} {}", devices.len(), plural)
        };

        App {
            running: true,
            tab: Tab::Dashboard,
            devices,
            selected_device: 0,
            smart_data: None,
            smart_loading: false,
            smart_error: None,
            smart_scroll: 0,
            scan_running: false,
            scan_bytes_read: 0,
            scan_total: 0,
            scan_bad_blocks: Vec::new(),
            scan_slow_blocks: Vec::new(),
            scan_result_msg: None,
            scan_elapsed: 0.0,
            scan_speed: 0.0,
            scan_scroll: 0,
            bench_running: false,
            bench_phase: BenchPhase::Idle,
            bench_seq_throughput: 0.0,
            bench_seq_progress: 0.0,
            bench_rand_iops: 0.0,
            bench_rand_progress: 0.0,
            bench_seq_result: None,
            bench_rand_result: None,
            bench_error: None,
            temp_running: false,
            temp_history: Vec::new(),
            temp_current: None,
            temp_error: None,
            report_running: false,
            report_log: Vec::new(),
            report_result: None,
            media_phase: MediaPhase::Idle,
            media_scan_files_found: 0,
            media_scan_current: String::new(),
            media_scan_result: None,
            media_copy_progress: (0, 0),
            media_copy_current: String::new(),
            media_dest_path: None,
            media_error: None,
            media_scroll: 0,
            media_selected_type: 0,
            media_include_docs: false,
            log_entries: Vec::new(),
            logs_scroll: 0,
            logs_copied: false,
            repair_phase: RepairPhase::Idle,
            repair_partitions: Vec::new(),
            repair_selected_partition: 0,
            repair_diagnosis: None,
            repair_result: None,
            repair_error: None,
            repair_scroll: 0,
            repair_confirm_visible: false,
            repair_pending: RepairPendingAction::None,
            format_phase: FormatPhase::Idle,
            format_selected_fs: 0,
            format_confirm_count: 0,
            format_confirm_input: String::new(),
            format_result: None,
            format_error: None,
            format_step_log: Vec::new(),
            format_source_input: String::new(),
            format_sources: Vec::new(),
            format_copy_files: (0, 0),
            format_copy_bytes: (0, 0),
            format_copy_current: String::new(),
            format_copy_source_idx: 0,
            format_copy_speed: 0.0,
            format_copy_elapsed: 0.0,
            format_mount_point: None,
            format_pending: VecDeque::new(),
            format_scroll: 0,
            task_tx,
            task_rx,
            status,
        }
    }

    pub fn selected_device(&self) -> Option<&DiskDevice> {
        self.devices.get(self.selected_device)
    }

    pub fn selected_device_path(&self) -> Option<String> {
        self.selected_device().map(|d| d.path.clone())
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        let timestamp = chrono::Local::now().format("%H:%M:%S%.3f").to_string();
        self.log_entries
            .push(format!("[{}] {}", timestamp, msg.into()));
    }

    pub fn process_messages(&mut self) {
        while let Ok(msg) = self.task_rx.try_recv() {
            match msg {
                TaskMessage::LogEntry(msg) => {
                    let timestamp = chrono::Local::now().format("%H:%M:%S%.3f").to_string();
                    self.log_entries.push(format!("[{}] {}", timestamp, msg));
                }
                TaskMessage::SmartLoaded(data) => {
                    self.smart_loading = false;
                    self.smart_error = None;
                    self.smart_data = Some(data);
                    self.status = "Dados de saude carregados".into();
                }
                TaskMessage::SmartError(e) => {
                    self.smart_loading = false;
                    self.smart_error = Some(e.clone());
                    self.status = format!("Erro ao ler saude: {e}");
                }
                TaskMessage::ScanProgress { bytes_read, total } => {
                    self.scan_bytes_read = bytes_read;
                    self.scan_total = total;
                }
                TaskMessage::ScanBadBlock(bb) => {
                    self.scan_bad_blocks.push(bb);
                }
                TaskMessage::ScanSlowBlock(sb) => {
                    self.scan_slow_blocks.push(sb);
                }
                TaskMessage::ScanComplete {
                    bad_blocks,
                    slow_blocks,
                    elapsed_secs,
                    avg_speed,
                } => {
                    self.scan_running = false;
                    self.scan_bad_blocks = bad_blocks;
                    self.scan_slow_blocks = slow_blocks;
                    self.scan_elapsed = elapsed_secs;
                    self.scan_speed = avg_speed;
                    let msg = if self.scan_bad_blocks.is_empty() {
                        format!("Verificacao completa - Disco OK ({:.1} MB/s)", avg_speed)
                    } else {
                        format!(
                            "Verificacao completa - {} defeito(s) encontrado(s)!",
                            self.scan_bad_blocks.len()
                        )
                    };
                    self.scan_result_msg = Some(msg.clone());
                    self.status = msg;
                }
                TaskMessage::ScanError(e) => {
                    self.scan_running = false;
                    self.scan_result_msg = Some(format!("Erro: {e}"));
                    self.status = format!("Erro na verificacao: {e}");
                }
                TaskMessage::BenchSeqProgress {
                    throughput,
                    elapsed_secs,
                    total_secs,
                } => {
                    self.bench_seq_throughput = throughput;
                    self.bench_seq_progress = (elapsed_secs / total_secs).min(1.0);
                }
                TaskMessage::BenchSeqComplete(result) => {
                    self.bench_seq_result = Some(result);
                    self.bench_phase = BenchPhase::Random;
                    self.status = "Leitura continua OK, testando leitura espalhada...".into();
                }
                TaskMessage::BenchRandProgress {
                    iops,
                    elapsed_secs,
                    total_secs,
                } => {
                    self.bench_rand_iops = iops;
                    self.bench_rand_progress = (elapsed_secs / total_secs).min(1.0);
                }
                TaskMessage::BenchRandComplete(result) => {
                    self.bench_rand_result = Some(result);
                    self.bench_phase = BenchPhase::Done;
                    self.bench_running = false;
                    self.status = "Teste de velocidade completo!".into();
                }
                TaskMessage::BenchError(e) => {
                    self.bench_running = false;
                    self.bench_phase = BenchPhase::Idle;
                    self.bench_error = Some(e.clone());
                    self.status = format!("Erro no teste: {e}");
                }
                TaskMessage::TempReading { temp, timestamp } => {
                    self.temp_current = Some(temp);
                    self.temp_history.push((timestamp, temp as f64));
                    // Mantém últimas 120 leituras
                    if self.temp_history.len() > 120 {
                        self.temp_history.remove(0);
                    }
                }
                TaskMessage::TempError(e) => {
                    self.temp_error = Some(e);
                }
                TaskMessage::ReportProgress(msg) => {
                    self.report_log.push(msg.clone());
                    self.status = msg;
                }
                TaskMessage::ReportComplete(path) => {
                    self.report_running = false;
                    self.report_result = Some(path.clone());
                    self.status = format!("Relatorio salvo: {path}");
                }
                TaskMessage::ReportError(e) => {
                    self.report_running = false;
                    self.status = format!("Erro no relatorio: {e}");
                }
                TaskMessage::MediaScanProgress {
                    files_found,
                    current_path,
                } => {
                    self.media_scan_files_found = files_found;
                    self.media_scan_current = current_path;
                    self.status = format!("{} midias encontradas", files_found);
                }
                TaskMessage::MediaScanComplete(result) => {
                    let total = result.total_files();
                    let docs_part = if !result.documents.is_empty() {
                        format!(", {} documentos", result.documents.len())
                    } else {
                        String::new()
                    };
                    let msg = format!(
                        "Scan completo: {} midias ({} imagens, {} videos, {} audios{})",
                        total,
                        result.images.len(),
                        result.videos.len(),
                        result.audios.len(),
                        docs_part,
                    );
                    self.log(format!("[media-scan] {}", msg));
                    if !result.skipped_unmounted.is_empty() {
                        self.log(format!(
                            "[media-scan] Particoes nao montadas: {:?}",
                            result.skipped_unmounted
                        ));
                    }
                    let total_size_mb = result.total_size as f64 / 1_048_576.0;
                    self.log(format!(
                        "[media-scan] Tamanho total: {:.1} MB",
                        total_size_mb
                    ));
                    self.status = msg;
                    self.media_scan_result = Some(result);
                    self.media_phase = MediaPhase::ScanDone;
                }
                TaskMessage::MediaScanError(e) => {
                    self.media_phase = MediaPhase::Idle;
                    self.media_error = Some(e.clone());
                    self.status = format!("Erro no scan de midia: {e}");
                }
                TaskMessage::MediaCopyProgress {
                    files_copied,
                    files_total,
                    current_file,
                } => {
                    self.media_copy_progress = (files_copied, files_total);
                    self.media_copy_current = current_file;
                }
                TaskMessage::MediaCopyComplete { skipped } => {
                    self.media_phase = MediaPhase::CopyDone;
                    let (copied, total) = self.media_copy_progress;
                    if skipped > 0 {
                        self.log(format!(
                            "[media-copy] Concluido: {}/{} copiados, {} pulados. Verifique logs acima para detalhes.",
                            copied, total, skipped
                        ));
                        self.status = format!("Copia concluida! ({skipped} arquivos falharam)");
                    } else {
                        self.log(format!(
                            "[media-copy] Concluido com sucesso: {}/{} arquivos copiados",
                            copied, total
                        ));
                        self.status = "Copia de midias concluida!".into();
                    }
                }
                TaskMessage::MediaCopyError(e) => {
                    self.media_phase = MediaPhase::ScanDone;
                    self.media_error = Some(e.clone());
                    self.log(format!("[media-copy] ERRO FATAL: {}", e));
                    self.status = format!("Erro na copia: {e}");
                }

                // Repair
                TaskMessage::RepairUnmountDone => {
                    self.status = "Particao desmontada. Iniciando diagnostico...".into();
                    // Atualiza mount status
                    if let Some(p) = self
                        .repair_partitions
                        .get_mut(self.repair_selected_partition)
                    {
                        p.mount_status = crate::repair::types::PartitionMountStatus::Unmounted;
                        self.repair_pending = RepairPendingAction::StartDiagnose {
                            path: p.path.clone(),
                            fstype: p.fstype.clone(),
                        };
                    }
                }
                TaskMessage::RepairUnmountError(e) => {
                    self.repair_phase = RepairPhase::Idle;
                    self.repair_error = Some(format!("Falha ao desmontar: {e}"));
                    self.status = format!("Erro ao desmontar: {e}");
                }
                TaskMessage::RepairDiagComplete(diag) => {
                    self.repair_phase = RepairPhase::DiagDone;
                    self.repair_confirm_visible = diag.has_errors;
                    let summary = diag.summary.clone();
                    self.repair_diagnosis = Some(diag);
                    self.status = summary;
                }
                TaskMessage::RepairDiagError(e) => {
                    self.repair_phase = RepairPhase::DiagDone;
                    self.repair_error = Some(e.clone());
                    self.status = format!("Erro no diagnostico: {e}");
                }
                TaskMessage::RepairFixComplete(result) => {
                    self.repair_phase = RepairPhase::RepairDone;
                    let summary = result.summary.clone();
                    self.repair_result = Some(result);
                    self.repair_scroll = 0;
                    self.status = summary;
                }
                TaskMessage::RepairFixError(e) => {
                    self.repair_phase = RepairPhase::RepairDone;
                    self.repair_error = Some(e.clone());
                    self.status = format!("Erro no reparo: {e}");
                }

                // Format
                TaskMessage::FormatStepProgress(step) => {
                    let icon = if step.success { "OK" } else { "FALHA" };
                    self.log(format!("[format] [{}] {}", icon, step.description));
                    if !step.output.is_empty() {
                        // Loga apenas primeiras linhas do output
                        for line in step.output.lines().take(5) {
                            let trimmed = line.trim();
                            if !trimmed.is_empty() {
                                self.log(format!("[format]   > {}", trimmed));
                            }
                        }
                    }
                    self.format_step_log.push(step);
                }
                TaskMessage::FormatComplete(result) => {
                    self.format_phase = FormatPhase::FormatDone;
                    let success = result.success;
                    self.log(format!(
                        "[format] Formatacao {}: {} -> {}",
                        if success { "concluida" } else { "FALHOU" },
                        result.disk_path,
                        result.filesystem.label()
                    ));
                    self.format_result = Some(result);
                    if success {
                        self.status = "Formatacao concluida! Montando particao...".into();
                    } else {
                        self.status = "Formatacao falhou!".into();
                    }
                }
                TaskMessage::FormatError(e) => {
                    self.format_phase = FormatPhase::FormatDone;
                    self.format_error = Some(e.clone());
                    self.log(format!("[format] ERRO: {}", e));
                    self.status = format!("Erro na formatacao: {e}");
                }
                TaskMessage::FormatMountDone(mount_point) => {
                    self.format_mount_point = Some(mount_point.clone());
                    self.log(format!("[format] Disco montado em {}", mount_point));
                    self.status = format!("Disco montado em {mount_point}");
                }
                TaskMessage::FormatMountError(e) => {
                    self.log(format!("[format] Aviso: falha ao montar: {}", e));
                    self.status = format!("Aviso: falha ao montar: {e}");
                }
                TaskMessage::FormatSourceCounted {
                    index,
                    files,
                    bytes,
                } => {
                    // Ignora mensagens que chegam fora da fase SelectSource
                    if self.format_phase == FormatPhase::SelectSource {
                        if let Some(source) = self.format_sources.get_mut(index) {
                            source.files = files;
                            source.bytes = bytes;
                            source.counted = true;
                        }
                    }
                }
                TaskMessage::FormatCopyProgress {
                    source_index,
                    files_copied,
                    files_total,
                    bytes_copied,
                    bytes_total,
                    bytes_per_sec,
                    current_file,
                } => {
                    self.format_copy_files = (files_copied, files_total);
                    self.format_copy_bytes = (bytes_copied, bytes_total);
                    self.format_copy_current = current_file;
                    self.format_copy_source_idx = source_index;
                    self.format_copy_speed = bytes_per_sec;
                }
                TaskMessage::FormatCopyComplete { elapsed_secs } => {
                    self.format_phase = FormatPhase::CopyDone;
                    self.format_copy_elapsed = elapsed_secs;
                    let (files, total) = self.format_copy_files;
                    let (bytes, _) = self.format_copy_bytes;
                    self.log(format!(
                        "[format-copy] Concluido: {}/{} arquivos, {:.1} MB em {:.1}s",
                        files,
                        total,
                        bytes as f64 / 1_048_576.0,
                        elapsed_secs
                    ));
                    self.status = format!("Copia concluida! {} arquivos copiados.", files);
                }
                TaskMessage::FormatCopyError(e) => {
                    self.format_phase = FormatPhase::CopyDone;
                    self.format_error = Some(e.clone());
                    self.log(format!("[format-copy] ERRO: {}", e));
                    self.status = format!("Erro na copia: {e}");
                }
            }
        }
    }

    pub fn reset_scan(&mut self) {
        self.scan_bytes_read = 0;
        self.scan_total = 0;
        self.scan_bad_blocks.clear();
        self.scan_slow_blocks.clear();
        self.scan_result_msg = None;
        self.scan_elapsed = 0.0;
        self.scan_speed = 0.0;
        self.scan_scroll = 0;
    }

    pub fn reset_media(&mut self) {
        // Desmonta particoes que montamos via udisksctl
        if let Some(ref result) = self.media_scan_result {
            if !result.auto_mounted.is_empty() {
                crate::media::scanner::cleanup_auto_mounts(&result.auto_mounted);
            }
        }
        self.media_phase = MediaPhase::Idle;
        self.media_scan_files_found = 0;
        self.media_scan_current.clear();
        self.media_scan_result = None;
        self.media_copy_progress = (0, 0);
        self.media_copy_current.clear();
        self.media_dest_path = None;
        self.media_error = None;
        self.media_scroll = 0;
        self.media_selected_type = 0;
    }

    pub fn reset_bench(&mut self) {
        self.bench_phase = BenchPhase::Idle;
        self.bench_seq_throughput = 0.0;
        self.bench_seq_progress = 0.0;
        self.bench_rand_iops = 0.0;
        self.bench_rand_progress = 0.0;
        self.bench_seq_result = None;
        self.bench_rand_result = None;
        self.bench_error = None;
    }

    pub fn reset_repair(&mut self) {
        self.repair_phase = RepairPhase::Idle;
        self.repair_diagnosis = None;
        self.repair_result = None;
        self.repair_error = None;
        self.repair_scroll = 0;
        self.repair_confirm_visible = false;
        self.repair_pending = RepairPendingAction::None;
    }

    pub fn reset_format(&mut self) {
        self.format_phase = FormatPhase::Idle;
        self.format_selected_fs = 0;
        self.format_confirm_count = 0;
        self.format_confirm_input.clear();
        self.format_result = None;
        self.format_error = None;
        self.format_step_log.clear();
        self.format_source_input.clear();
        self.format_sources.clear();
        self.format_copy_files = (0, 0);
        self.format_copy_bytes = (0, 0);
        self.format_copy_current.clear();
        self.format_copy_source_idx = 0;
        self.format_copy_speed = 0.0;
        self.format_copy_elapsed = 0.0;
        self.format_mount_point = None;
        self.format_pending.clear();
        self.format_scroll = 0;
    }

    pub fn refresh_repair_partitions(&mut self) {
        use crate::repair::executor::{is_tool_installed, refresh_mount_status, tool_for_fstype};
        use crate::repair::types::RepairPartitionInfo;

        self.repair_partitions.clear();
        self.repair_selected_partition = 0;

        let Some(dev) = self.devices.get(self.selected_device) else {
            return;
        };

        for part in &dev.partitions {
            let fstype = part.fstype.clone().unwrap_or_default();
            let tool = tool_for_fstype(&fstype);
            let tool_name = tool.unwrap_or("").to_string();
            let tool_available = tool.map(is_tool_installed).unwrap_or(false);
            let mount_status = refresh_mount_status(&part.path);

            self.repair_partitions.push(RepairPartitionInfo {
                name: part.name.clone(),
                path: part.path.clone(),
                size: part.size,
                fstype: if fstype.is_empty() {
                    "desconhecido".into()
                } else {
                    fstype
                },
                mount_status,
                tool_available,
                tool_name,
            });
        }
    }
}
