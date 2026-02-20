pub mod actions;
pub mod app;
pub mod event;
pub mod views;

use app::{
    App, BenchPhase, FormatPendingAction, FormatPhase, MediaPhase, RepairPendingAction,
    RepairPhase, Tab,
};
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::Frame;
use std::time::Duration;

pub fn run_tui(devices: Vec<crate::device::types::DiskDevice>) -> std::io::Result<()> {
    let mut terminal = ratatui::init();
    let mut app = App::new(devices);

    // Auto-load SMART se há device selecionado
    if app.selected_device().is_some() {
        load_smart(&mut app);
    }

    loop {
        // Processa mensagens de background
        app.process_messages();

        // Processa acoes pendentes de repair (nao pode spawnar thread dentro de process_messages)
        match std::mem::replace(&mut app.repair_pending, RepairPendingAction::None) {
            RepairPendingAction::None => {}
            RepairPendingAction::StartDiagnose { path, fstype } => {
                app.repair_phase = RepairPhase::Diagnosing;
                actions::spawn_repair_diagnose(path, fstype, app.task_tx.clone());
            }
        }

        // Processa TODAS as acoes pendentes de format (fila)
        while let Some(action) = app.format_pending.pop_front() {
            match action {
                FormatPendingAction::CountSource { index, path } => {
                    actions::spawn_format_count_source(
                        index,
                        std::path::PathBuf::from(&path),
                        app.task_tx.clone(),
                    );
                }
                FormatPendingAction::StartCopy {
                    sources,
                    mount_point,
                } => {
                    app.format_phase = FormatPhase::Copying;
                    app.format_copy_files = (0, 0);
                    app.format_copy_bytes = (0, 0);
                    app.format_copy_current.clear();
                    app.format_copy_source_idx = 0;
                    app.format_copy_speed = 0.0;
                    app.format_copy_elapsed = 0.0;
                    app.format_error = None;
                    let total_sources = sources.len();
                    app.status = format!("Copiando {} fonte(s)...", total_sources);
                    actions::spawn_format_copy(
                        sources,
                        std::path::PathBuf::from(&mount_point),
                        app.task_tx.clone(),
                    );
                }
            }
        }

        // Renderiza
        terminal.draw(|frame| draw(frame, &app))?;

        // Poll de eventos (100ms timeout = ~10 FPS)
        if let Some(ev) = event::poll_event(Duration::from_millis(100))? {
            if let Some(key) = event::as_key_event(&ev) {
                handle_key(key, &mut app);
            }
        }

        if !app.running {
            break;
        }
    }

    ratatui::restore();
    Ok(())
}

fn draw(frame: &mut Frame, app: &App) {
    views::draw_app(frame, app);
}

fn handle_key(key: crossterm::event::KeyEvent, app: &mut App) {
    // Verifica se estamos em modo de input de texto (format confirm/source)
    let format_text_input = app.tab == Tab::Format
        && matches!(
            app.format_phase,
            FormatPhase::Confirm | FormatPhase::SelectSource
        );

    // Bloqueia 'q' durante operacoes destrutivas/longas (copia, formatacao)
    let blocking_operation = app.media_phase == MediaPhase::Copying
        || matches!(
            app.format_phase,
            FormatPhase::Formatting | FormatPhase::Copying
        );

    // Global: q ou Ctrl+C para sair (exceto durante input de texto ou operacao ativa)
    if !format_text_input && !blocking_operation {
        if key.code == KeyCode::Char('q')
            || (key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL))
        {
            app.running = false;
            return;
        }
    } else if blocking_operation {
        // Durante operacoes ativas, apenas Ctrl+C forca saida
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            app.log("Saida forcada durante operacao ativa!".to_string());
            app.running = false;
            return;
        }
    } else if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
        // Ctrl+C sempre sai, mesmo em input de texto
        app.running = false;
        return;
    }

    // Durante input de texto, nao intercepta navegacao global
    if format_text_input {
        handle_format_key(key, app);
        return;
    }

    // Tab navigation: ←/→ ou Tab/BackTab
    // Na aba Media com ScanDone, Tab alterna categoria ao inves de mudar aba
    let media_intercepts_tab = app.tab == Tab::Media && app.media_phase == MediaPhase::ScanDone;
    match key.code {
        KeyCode::Right => {
            app.tab = app.tab.next();
            on_tab_change(app);
            return;
        }
        KeyCode::Tab if !media_intercepts_tab => {
            app.tab = app.tab.next();
            on_tab_change(app);
            return;
        }
        KeyCode::Left | KeyCode::BackTab => {
            app.tab = app.tab.prev();
            on_tab_change(app);
            return;
        }
        // Atalhos numéricos
        KeyCode::Char('1') => {
            app.tab = Tab::Dashboard;
            on_tab_change(app);
            return;
        }
        KeyCode::Char('2') => {
            app.tab = Tab::Smart;
            on_tab_change(app);
            return;
        }
        KeyCode::Char('3') => {
            app.tab = Tab::Scan;
            on_tab_change(app);
            return;
        }
        KeyCode::Char('4') => {
            app.tab = Tab::Bench;
            on_tab_change(app);
            return;
        }
        KeyCode::Char('5') => {
            app.tab = Tab::Temp;
            on_tab_change(app);
            return;
        }
        KeyCode::Char('6') => {
            app.tab = Tab::Report;
            on_tab_change(app);
            return;
        }
        KeyCode::Char('7') => {
            app.tab = Tab::Media;
            on_tab_change(app);
            return;
        }
        KeyCode::Char('8') => {
            app.tab = Tab::Repair;
            on_tab_change(app);
            return;
        }
        KeyCode::Char('9') => {
            app.tab = Tab::Format;
            on_tab_change(app);
            return;
        }
        KeyCode::Char('0') => {
            app.tab = Tab::Logs;
            on_tab_change(app);
            return;
        }
        _ => {}
    }

    // Tab-specific keys
    match app.tab {
        Tab::Dashboard => handle_dashboard_key(key, app),
        Tab::Smart => handle_smart_key(key, app),
        Tab::Scan => handle_scan_key(key, app),
        Tab::Bench => handle_bench_key(key, app),
        Tab::Temp => handle_temp_key(key, app),
        Tab::Report => handle_report_key(key, app),
        Tab::Media => handle_media_key(key, app),
        Tab::Repair => handle_repair_key(key, app),
        Tab::Format => handle_format_key(key, app),
        Tab::Logs => handle_logs_key(key, app),
    }
}

fn on_tab_change(app: &mut App) {
    match app.tab {
        Tab::Smart => {
            if app.smart_data.is_none() && !app.smart_loading {
                load_smart(app);
            }
        }
        Tab::Temp => {
            if !app.temp_running {
                start_temp(app);
            }
        }
        Tab::Repair => {
            app.refresh_repair_partitions();
        }
        _ => {}
    }
}

fn handle_dashboard_key(key: crossterm::event::KeyEvent, app: &mut App) {
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => {
            if app.selected_device > 0 {
                app.selected_device -= 1;
                // Reset SMART quando muda device
                app.smart_data = None;
                app.smart_error = None;
            }
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if app.selected_device + 1 < app.devices.len() {
                app.selected_device += 1;
                app.smart_data = None;
                app.smart_error = None;
            }
        }
        KeyCode::Char('r') => {
            // Reload devices
            if let Ok(devs) = crate::device::info::list_external_devices() {
                app.devices = devs;
                app.selected_device = 0;
                app.smart_data = None;
                let plural = if app.devices.len() == 1 {
                    "disco encontrado"
                } else {
                    "discos encontrados"
                };
                app.status = format!("{} {}", app.devices.len(), plural);
            }
        }
        _ => {}
    }
}

fn handle_smart_key(key: crossterm::event::KeyEvent, app: &mut App) {
    match key.code {
        KeyCode::Char('r') => load_smart(app),
        KeyCode::Up | KeyCode::Char('k') => {
            app.smart_scroll = app.smart_scroll.saturating_sub(1);
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.smart_scroll += 1;
        }
        _ => {}
    }
}

fn handle_scan_key(key: crossterm::event::KeyEvent, app: &mut App) {
    match key.code {
        KeyCode::Enter => {
            if !app.scan_running {
                start_scan(app);
            }
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.scan_scroll = app.scan_scroll.saturating_sub(1);
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.scan_scroll += 1;
        }
        _ => {}
    }
}

fn handle_bench_key(key: crossterm::event::KeyEvent, app: &mut App) {
    if key.code == KeyCode::Enter && !app.bench_running {
        start_bench(app);
    }
}

fn handle_temp_key(key: crossterm::event::KeyEvent, app: &mut App) {
    // Temp é automático
    if key.code == KeyCode::Char('r') && !app.temp_running {
        start_temp(app);
    }
}

fn handle_report_key(key: crossterm::event::KeyEvent, app: &mut App) {
    if key.code == KeyCode::Enter && !app.report_running {
        start_report(app);
    }
}

fn handle_media_key(key: crossterm::event::KeyEvent, app: &mut App) {
    match app.media_phase {
        MediaPhase::Idle => match key.code {
            KeyCode::Enter => start_media_scan(app),
            KeyCode::Char('d') => {
                app.media_include_docs = !app.media_include_docs;
            }
            _ => {}
        },
        MediaPhase::Scanning => {}
        MediaPhase::ScanDone => match key.code {
            KeyCode::Enter => start_media_copy(app),
            KeyCode::Char('o') => open_media_folder(app),
            KeyCode::Char('g') => open_gallery(app),
            KeyCode::Tab => {
                let has_docs = app
                    .media_scan_result
                    .as_ref()
                    .map(|r| !r.documents.is_empty())
                    .unwrap_or(false);
                let num_cats = if has_docs { 4 } else { 3 };
                app.media_selected_type = (app.media_selected_type + 1) % num_cats;
                app.media_scroll = 0;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                app.media_scroll = app.media_scroll.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                app.media_scroll += 1;
            }
            KeyCode::Char('r') => app.reset_media(),
            _ => {}
        },
        MediaPhase::Copying => {}
        MediaPhase::CopyDone => match key.code {
            KeyCode::Char('g') => open_gallery(app),
            KeyCode::Char('o') => open_media_folder(app),
            KeyCode::Char('r') => app.reset_media(),
            _ => {}
        },
    }
}

fn start_media_scan(app: &mut App) {
    if let Some(dev) = app.selected_device() {
        let partitions = dev.partitions.clone();
        let include_docs = app.media_include_docs;
        let dev_name = dev.model.clone();
        let num_parts = partitions.len();
        app.reset_media();
        app.media_include_docs = include_docs; // preserva preferencia apos reset
        app.media_phase = MediaPhase::Scanning;
        app.status = "Escaneando midias nas particoes...".into();
        app.log(format!(
            "[media-scan] Iniciando scan em {} ({} particoes, docs={})",
            dev_name, num_parts, include_docs
        ));
        actions::spawn_media_scan(partitions, include_docs, app.task_tx.clone());
    }
}

fn start_media_copy(app: &mut App) {
    let result = match &app.media_scan_result {
        Some(r) => r.clone(),
        None => return,
    };

    let dev = match app.selected_device() {
        Some(d) => d,
        None => {
            app.media_error = Some("Nenhum disco selecionado".into());
            return;
        }
    };

    // Usa modelo+serial do disco para pasta unica (NUNCA nome do mountpoint!)
    let disk_folder = media_disk_folder(dev);
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let dest = format!("{home}/Documents/hdtools-midias/{disk_folder}");

    let total = result.total_files();
    app.log(format!(
        "[media-copy] Disco: {} (serial: {})",
        dev.model, dev.serial
    ));
    app.log(format!(
        "[media-copy] Iniciando copia de {} arquivos para {}",
        total, &dest
    ));
    app.log(format!(
        "[media-copy] {} imagens, {} videos, {} audios, {} documentos",
        result.images.len(),
        result.videos.len(),
        result.audios.len(),
        result.documents.len()
    ));

    app.media_dest_path = Some(dest.clone());
    app.media_phase = MediaPhase::Copying;
    app.media_copy_progress = (0, total);
    app.status = "Copiando midias...".into();
    actions::spawn_media_copy(result, std::path::PathBuf::from(&dest), app.task_tx.clone());
}

/// Gera nome de pasta unico baseado no modelo e serial do disco
fn media_disk_folder(dev: &crate::device::types::DiskDevice) -> String {
    let model = if !dev.model.is_empty() {
        sanitize_path_component(&dev.model)
    } else {
        dev.name.clone()
    };
    if !dev.serial.is_empty() {
        format!("{}_{}", model, sanitize_path_component(&dev.serial))
    } else {
        model
    }
}

/// Remove caracteres especiais de um componente de caminho
fn sanitize_path_component(s: &str) -> String {
    let result: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    // Remove underscores duplicados e nas extremidades
    let mut clean = String::with_capacity(result.len());
    let mut prev_underscore = true; // trata inicio como underscore para trim
    for c in result.chars() {
        if c == '_' {
            if !prev_underscore {
                clean.push('_');
            }
            prev_underscore = true;
        } else {
            clean.push(c);
            prev_underscore = false;
        }
    }
    clean.trim_matches('_').to_string()
}

fn open_media_folder(app: &mut App) {
    let path = if let Some(ref p) = app.media_dest_path {
        p.clone()
    } else if let Some(ref result) = app.media_scan_result {
        if let Some(ref mp) = result.first_mountpoint {
            mp.clone()
        } else {
            app.media_error = Some("Nenhum caminho disponivel".into());
            return;
        }
    } else {
        app.media_error = Some("Nenhum caminho disponivel".into());
        return;
    };

    match std::process::Command::new("xdg-open")
        .arg(&path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Ok(_) => {
            app.status = format!("Pasta aberta: {path}");
        }
        Err(e) => {
            app.media_error = Some(format!("Erro ao abrir pasta: {e}"));
            app.status = format!("Erro ao abrir pasta: {e}");
        }
    }
}

fn open_gallery(app: &mut App) {
    let path = match &app.media_dest_path {
        Some(p) => p.clone(),
        None => {
            // Reconstroi path a partir do device selecionado
            if let Some(dev) = app.selected_device() {
                let disk_folder = media_disk_folder(dev);
                let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
                format!("{home}/Documents/hdtools-midias/{disk_folder}")
            } else {
                app.media_error = Some("Nenhum disco selecionado".into());
                return;
            }
        }
    };

    match std::process::Command::new("hdtools-gallery")
        .arg(&path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Ok(_) => {
            app.status = format!("Galeria aberta: {path}");
        }
        Err(e) => {
            app.media_error = Some(format!("Erro ao abrir galeria: {e}"));
            app.status = format!("Erro ao abrir galeria: {e}");
        }
    }
}

fn load_smart(app: &mut App) {
    if let Some(path) = app.selected_device_path() {
        app.smart_loading = true;
        app.smart_error = None;
        app.status = "Verificando saude do disco...".into();
        actions::spawn_smart(path, app.task_tx.clone());
    }
}

fn start_scan(app: &mut App) {
    if let Some(path) = app.selected_device_path() {
        app.reset_scan();
        app.scan_running = true;
        app.status = "Iniciando verificacao de superficie...".into();
        actions::spawn_scan(path, app.task_tx.clone());
    }
}

fn start_bench(app: &mut App) {
    if let Some(path) = app.selected_device_path() {
        app.reset_bench();
        app.bench_running = true;
        app.bench_phase = BenchPhase::Sequential;
        app.status = "Iniciando teste de velocidade...".into();
        actions::spawn_bench(path, 30, app.task_tx.clone());
    }
}

fn start_temp(app: &mut App) {
    if let Some(path) = app.selected_device_path() {
        app.temp_running = true;
        app.temp_history.clear();
        app.temp_error = None;
        app.status = "Monitorando temperatura do disco...".into();
        actions::spawn_temp(path, app.task_tx.clone());
    }
}

fn start_report(app: &mut App) {
    if let Some(path) = app.selected_device_path() {
        app.report_running = true;
        app.report_log.clear();
        app.report_result = None;
        let output = format!(
            "hdtools-report-{}.json",
            chrono::Local::now().format("%Y%m%d-%H%M%S")
        );
        app.status = format!("Gerando relatorio ({output})...");
        actions::spawn_report(path, output, app.task_tx.clone());
    }
}

fn handle_repair_key(key: crossterm::event::KeyEvent, app: &mut App) {
    match app.repair_phase {
        RepairPhase::Idle => match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                if app.repair_selected_partition > 0 {
                    app.repair_selected_partition -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if app.repair_selected_partition + 1 < app.repair_partitions.len() {
                    app.repair_selected_partition += 1;
                }
            }
            KeyCode::Enter => start_repair_flow(app),
            KeyCode::Char('r') => app.refresh_repair_partitions(),
            _ => {}
        },
        RepairPhase::Unmounting | RepairPhase::Diagnosing | RepairPhase::Repairing => {}
        RepairPhase::DiagDone => match key.code {
            KeyCode::Char('s') if app.repair_confirm_visible => start_actual_repair(app),
            KeyCode::Char('n') if app.repair_confirm_visible => {
                app.repair_confirm_visible = false;
                app.status = "Reparo cancelado".into();
            }
            KeyCode::Char('r') => {
                app.reset_repair();
                app.refresh_repair_partitions();
            }
            KeyCode::Up | KeyCode::Char('k') => {
                app.repair_scroll = app.repair_scroll.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                app.repair_scroll += 1;
            }
            _ => {}
        },
        RepairPhase::RepairDone => match key.code {
            KeyCode::Char('r') => {
                app.reset_repair();
                app.refresh_repair_partitions();
            }
            KeyCode::Up | KeyCode::Char('k') => {
                app.repair_scroll = app.repair_scroll.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                app.repair_scroll += 1;
            }
            _ => {}
        },
    }
}

fn start_repair_flow(app: &mut App) {
    let Some(part) = app
        .repair_partitions
        .get(app.repair_selected_partition)
        .cloned()
    else {
        return;
    };

    // Verifica fstype
    if part.fstype == "desconhecido" {
        app.repair_error =
            Some("Tipo de filesystem desconhecido. Nao e possivel diagnosticar.".into());
        return;
    }

    // Verifica ferramenta
    if !part.tool_available {
        app.repair_error = Some(format!(
            "Ferramenta '{}' nao instalada. Instale-a e tente novamente.",
            part.tool_name
        ));
        return;
    }

    app.repair_error = None;
    app.repair_diagnosis = None;
    app.repair_result = None;
    app.repair_scroll = 0;

    // Se montada, desmonta primeiro
    use crate::repair::types::PartitionMountStatus;
    match &part.mount_status {
        PartitionMountStatus::Mounted(_) => {
            app.repair_phase = RepairPhase::Unmounting;
            app.status = format!("Desmontando {}...", part.name);
            actions::spawn_repair_unmount(part.path.clone(), app.task_tx.clone());
        }
        _ => {
            // Ja desmontada, inicia diagnostico direto
            app.repair_phase = RepairPhase::Diagnosing;
            app.status = format!("Diagnosticando {}...", part.name);
            actions::spawn_repair_diagnose(
                part.path.clone(),
                part.fstype.clone(),
                app.task_tx.clone(),
            );
        }
    }
}

fn start_actual_repair(app: &mut App) {
    let Some(part) = app
        .repair_partitions
        .get(app.repair_selected_partition)
        .cloned()
    else {
        return;
    };

    app.repair_phase = RepairPhase::Repairing;
    app.repair_confirm_visible = false;
    app.repair_scroll = 0;
    app.status = format!("Reparando {}...", part.name);
    actions::spawn_repair_fix(part.path.clone(), part.fstype.clone(), app.task_tx.clone());
}

fn handle_format_key(key: crossterm::event::KeyEvent, app: &mut App) {
    match app.format_phase {
        FormatPhase::Idle => match key.code {
            KeyCode::Enter => {
                if app.selected_device().is_some() {
                    // Verifica ferramentas necessarias
                    if !crate::format::executor::is_wipefs_available() {
                        app.format_error = Some("wipefs nao instalado. Instale util-linux.".into());
                        return;
                    }
                    if !crate::format::executor::is_parted_available() {
                        app.format_error = Some("parted nao instalado. Instale parted.".into());
                        return;
                    }
                    app.format_error = None;
                    app.format_phase = FormatPhase::SelectFs;
                    app.format_selected_fs = 0;
                } else {
                    app.format_error = Some("Nenhum disco selecionado".into());
                }
            }
            KeyCode::Char('c') => {
                // Copiar arquivos direto (sem formatar) — usa primeira particao montada
                if let Some(dev) = app.selected_device() {
                    let mounted = dev.partitions.iter().find_map(|p| p.mountpoint.clone());
                    if let Some(mp) = mounted {
                        app.format_mount_point = Some(mp);
                        app.format_phase = FormatPhase::SelectSource;
                        app.format_source_input.clear();
                        app.format_error = None;
                    } else {
                        app.format_error =
                            Some("Nenhuma particao montada. Monte o disco primeiro.".into());
                    }
                } else {
                    app.format_error = Some("Nenhum disco selecionado".into());
                }
            }
            _ => {}
        },
        FormatPhase::SelectFs => match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                if app.format_selected_fs > 0 {
                    app.format_selected_fs -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if app.format_selected_fs + 1 < crate::format::types::FormatFs::ALL.len() {
                    app.format_selected_fs += 1;
                }
            }
            KeyCode::Enter => {
                let fs = crate::format::types::FormatFs::ALL[app.format_selected_fs];
                if !crate::format::executor::is_mkfs_available(&fs) {
                    app.format_error = Some(format!(
                        "{} nao instalado. Instale o pacote correspondente.",
                        fs.mkfs_tool()
                    ));
                    return;
                }
                app.format_error = None;
                app.format_phase = FormatPhase::Confirm;
                app.format_confirm_count = 0;
                app.format_confirm_input.clear();
            }
            KeyCode::Esc => {
                app.format_phase = FormatPhase::Idle;
                app.format_error = None;
            }
            _ => {}
        },
        FormatPhase::Confirm => match key.code {
            KeyCode::Char(c) => {
                app.format_confirm_input.push(c);
                app.format_error = None;
            }
            KeyCode::Backspace => {
                app.format_confirm_input.pop();
                app.format_error = None;
            }
            KeyCode::Enter => {
                let disk_name = app
                    .selected_device()
                    .map(|d| d.name.to_uppercase())
                    .unwrap_or_default();
                if app.format_confirm_input.trim().to_uppercase() == disk_name {
                    app.format_confirm_count += 1;
                    app.format_confirm_input.clear();
                    app.format_error = None;
                    if app.format_confirm_count >= 3 {
                        start_format(app);
                    }
                } else {
                    app.format_error = Some(format!(
                        "Nome incorreto! Digite \"{}\" exatamente.",
                        disk_name
                    ));
                    app.format_confirm_input.clear();
                }
            }
            KeyCode::Esc => {
                app.format_phase = FormatPhase::SelectFs;
                app.format_confirm_count = 0;
                app.format_confirm_input.clear();
                app.format_error = None;
            }
            _ => {}
        },
        FormatPhase::Formatting => {} // bloqueia input
        FormatPhase::FormatDone => match key.code {
            KeyCode::Char('c') => {
                // Verificar se formatacao foi sucesso e temos mount_point
                if app
                    .format_result
                    .as_ref()
                    .map(|r| r.success)
                    .unwrap_or(false)
                {
                    if app.format_mount_point.is_some() {
                        app.format_phase = FormatPhase::SelectSource;
                        app.format_source_input.clear();
                        app.format_error = None;
                    } else {
                        app.format_error =
                            Some("Disco nao esta montado. Nao e possivel copiar.".into());
                    }
                }
            }
            KeyCode::Char('r') => {
                app.reset_format();
            }
            _ => {}
        },
        FormatPhase::SelectSource => match key.code {
            KeyCode::Char(c) => {
                app.format_source_input.push(c);
                app.format_error = None;
            }
            KeyCode::Backspace => {
                app.format_source_input.pop();
                app.format_error = None;
            }
            KeyCode::Enter => {
                let raw_path = app.format_source_input.trim().to_string();
                if raw_path.is_empty() {
                    // Enter vazio = iniciar copia se ha fontes na fila
                    if app.format_sources.is_empty() {
                        app.format_error = Some("Adicione pelo menos uma pasta".into());
                        return;
                    }
                    let all_counted = app.format_sources.iter().all(|s| s.counted);
                    if !all_counted {
                        app.format_error = Some("Aguarde a contagem dos arquivos...".into());
                        return;
                    }
                    let total_files: usize = app.format_sources.iter().map(|s| s.files).sum();
                    if total_files == 0 {
                        app.format_error = Some("Nenhum arquivo encontrado nas pastas".into());
                        return;
                    }
                    let mount_point = app.format_mount_point.clone().unwrap_or_default();
                    app.format_pending
                        .push_back(FormatPendingAction::StartCopy {
                            sources: app.format_sources.clone(),
                            mount_point,
                        });
                    return;
                }
                // Expande ~ para HOME
                let expanded = if raw_path.starts_with('~') {
                    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
                    raw_path.replacen('~', &home, 1)
                } else {
                    raw_path
                };

                let path = std::path::Path::new(&expanded);
                if !path.exists() {
                    app.format_error = Some(format!("Caminho nao existe: {}", expanded));
                    return;
                }
                if !path.is_dir() {
                    app.format_error = Some("Caminho deve ser um diretorio".into());
                    return;
                }
                // Verifica duplicata
                if app.format_sources.iter().any(|s| s.path == expanded) {
                    app.format_error = Some("Pasta ja adicionada".into());
                    return;
                }

                let index = app.format_sources.len();
                app.format_sources.push(crate::format::types::CopySource {
                    path: expanded.clone(),
                    files: 0,
                    bytes: 0,
                    counted: false,
                });
                app.format_source_input.clear();
                app.format_error = None;
                // Contagem async
                app.format_pending
                    .push_back(FormatPendingAction::CountSource {
                        index,
                        path: expanded,
                    });
            }
            KeyCode::Delete => {
                if !app.format_source_input.is_empty() {
                    // Limpa input primeiro
                    app.format_source_input.clear();
                } else if !app.format_sources.is_empty() {
                    // Remove ultima fonte da fila
                    app.format_sources.pop();
                }
                app.format_error = None;
            }
            KeyCode::Esc => {
                if app.format_result.is_some() {
                    app.format_phase = FormatPhase::FormatDone;
                } else {
                    app.format_phase = FormatPhase::Idle;
                }
                app.format_source_input.clear();
                app.format_sources.clear();
                app.format_error = None;
            }
            _ => {}
        },
        FormatPhase::Copying => {} // bloqueia input
        FormatPhase::CopyDone => match key.code {
            KeyCode::Char('o') => open_formatted_disk(app),
            KeyCode::Char('r') => {
                app.reset_format();
            }
            _ => {}
        },
    }
}

fn start_format(app: &mut App) {
    let Some(dev) = app.selected_device().cloned() else {
        return;
    };

    let fs = crate::format::types::FormatFs::ALL[app.format_selected_fs];
    let disk_path = dev.path.clone();
    let partitions: Vec<(String, Option<String>)> = dev
        .partitions
        .iter()
        .map(|p| (p.path.clone(), p.mountpoint.clone()))
        .collect();

    app.format_phase = FormatPhase::Formatting;
    app.format_step_log.clear();
    app.format_result = None;
    app.format_error = None;
    app.format_mount_point = None;
    app.status = format!("Formatando {} como {}...", dev.name, fs.label());
    app.log(format!(
        "[format] Iniciando formatacao: {} ({}) como {} ({} particoes)",
        dev.name,
        dev.model,
        fs.label(),
        partitions.len()
    ));

    actions::spawn_format(disk_path, fs, partitions, app.task_tx.clone());
}

fn open_formatted_disk(app: &mut App) {
    let mp = match &app.format_mount_point {
        Some(mp) => mp.clone(),
        None => {
            app.format_error = Some("Disco nao esta montado".into());
            return;
        }
    };

    match std::process::Command::new("xdg-open")
        .arg(&mp)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Ok(_) => {
            app.status = format!("Disco aberto: {mp}");
        }
        Err(e) => {
            app.format_error = Some(format!("Erro ao abrir: {e}"));
        }
    }
}

fn handle_logs_key(key: crossterm::event::KeyEvent, app: &mut App) {
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => {
            app.logs_scroll = app.logs_scroll.saturating_sub(1);
            app.logs_copied = false;
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.logs_scroll += 1;
            app.logs_copied = false;
        }
        KeyCode::Char('c') => {
            copy_logs_to_clipboard(app);
        }
        KeyCode::Char('x') => {
            app.log_entries.clear();
            app.logs_scroll = 0;
            app.logs_copied = false;
            app.status = "Logs limpos".into();
        }
        KeyCode::Home => {
            app.logs_scroll = 0;
        }
        KeyCode::End => {
            app.logs_scroll = app.log_entries.len();
        }
        _ => {}
    }
}

fn copy_logs_to_clipboard(app: &mut App) {
    let content = views::logs::format_logs_for_llm(app);

    // Tenta wl-copy (Wayland), fallback xclip (X11)
    let result = std::process::Command::new("wl-copy")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            if let Some(ref mut stdin) = child.stdin {
                stdin.write_all(content.as_bytes())?;
            }
            child.wait()
        });

    if result.is_ok() {
        app.logs_copied = true;
        app.status = "Logs copiados para o clipboard!".into();
        return;
    }

    // Fallback xclip
    let result = std::process::Command::new("xclip")
        .args(["-selection", "clipboard"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            if let Some(ref mut stdin) = child.stdin {
                stdin.write_all(content.as_bytes())?;
            }
            child.wait()
        });

    if result.is_ok() {
        app.logs_copied = true;
        app.status = "Logs copiados para o clipboard!".into();
    } else {
        app.status = "Erro: instale wl-copy ou xclip para copiar".into();
    }
}
