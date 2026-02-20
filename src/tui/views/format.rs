use crate::format::types::FormatFs;
use crate::tui::app::{App, FormatPhase};
use crate::tui::views::{styled_block, C_ACCENT, C_BG_SELECT, C_CRIT, C_DIM, C_GOOD, C_WARN};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Gauge, Paragraph};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    match app.format_phase {
        FormatPhase::Idle => draw_idle(frame, app, area),
        FormatPhase::SelectFs => draw_select_fs(frame, app, area),
        FormatPhase::Confirm => draw_confirm(frame, app, area),
        FormatPhase::Formatting => draw_formatting(frame, app, area),
        FormatPhase::FormatDone => draw_format_done(frame, app, area),
        FormatPhase::SelectSource => draw_select_source(frame, app, area),
        FormatPhase::Copying => draw_copying(frame, app, area),
        FormatPhase::CopyDone => draw_copy_done(frame, app, area),
    }
}

fn draw_idle(frame: &mut Frame, app: &App, area: Rect) {
    let Some(dev) = app.selected_device() else {
        let msg = Paragraph::new(
            "Nenhum disco selecionado.\nSelecione um disco na aba Discos e volte aqui.",
        )
        .alignment(Alignment::Center)
        .style(Style::default().fg(C_DIM))
        .block(styled_block("Formatar Disco"));
        frame.render_widget(msg, area);
        return;
    };

    let alias = dev.alias.as_deref().unwrap_or(&dev.name);
    let partitions_info = if dev.partitions.is_empty() {
        "Nenhuma particao".to_string()
    } else {
        format!("{} particao(oes)", dev.partitions.len())
    };

    let mut lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "  Disco: ",
                Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("/dev/{} ({})", dev.name, alias.to_uppercase()),
                Style::default().fg(Color::White),
            ),
        ]),
        Line::from(vec![
            Span::styled(
                "  Modelo: ",
                Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::styled(dev.model.trim(), Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::styled(
                "  Tamanho: ",
                Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{}", dev.size), Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::styled(
                "  Particoes: ",
                Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::styled(&partitions_info, Style::default().fg(Color::White)),
        ]),
        Line::from(""),
    ];

    // Partitions list
    for part in &dev.partitions {
        let fstype = part.fstype.as_deref().unwrap_or("?");
        let mp = part.mountpoint.as_deref().unwrap_or("desmontada");
        lines.push(Line::from(vec![
            Span::styled("    ", Style::default()),
            Span::styled(&part.name, Style::default().fg(Color::White)),
            Span::styled(
                format!("  {}  {}  {}", part.size, fstype, mp),
                Style::default().fg(C_DIM),
            ),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(vec![Span::styled(
        "  ATENCAO: A formatacao apagara TODOS os dados do disco!",
        Style::default().fg(C_WARN).add_modifier(Modifier::BOLD),
    )]));
    lines.push(Line::from(""));
    lines.push(Line::from(vec![Span::styled(
        "  Enter = formatar disco  c = copiar arquivos para o disco",
        Style::default().fg(C_DIM),
    )]));

    if let Some(ref err) = app.format_error {
        lines.push(Line::from(""));
        lines.push(Line::from(vec![Span::styled(
            format!("  Erro: {}", err),
            Style::default().fg(C_CRIT),
        )]));
    }

    let paragraph = Paragraph::new(lines).block(styled_block("Formatar Disco"));
    frame.render_widget(paragraph, area);
}

fn draw_select_fs(frame: &mut Frame, app: &App, area: Rect) {
    let mut lines = vec![
        Line::from(""),
        Line::from(vec![Span::styled(
            "  Selecione o sistema de arquivos:",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
    ];

    for (i, fs) in FormatFs::ALL.iter().enumerate() {
        let selected = i == app.format_selected_fs;
        let marker = if selected { " > " } else { "   " };
        let style = if selected {
            Style::default().fg(Color::White).bg(C_BG_SELECT)
        } else {
            Style::default().fg(Color::White)
        };
        let desc_style = if selected {
            Style::default().fg(C_DIM).bg(C_BG_SELECT)
        } else {
            Style::default().fg(C_DIM)
        };

        lines.push(Line::from(vec![
            Span::styled(marker, style),
            Span::styled(
                format!("{:<8}", fs.label()),
                if selected {
                    Style::default()
                        .fg(C_ACCENT)
                        .bg(C_BG_SELECT)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                },
            ),
            Span::styled(format!("  {}", fs.description()), desc_style),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(vec![Span::styled(
        "  Enter = confirmar  Esc = voltar",
        Style::default().fg(C_DIM),
    )]));

    if let Some(ref err) = app.format_error {
        lines.push(Line::from(""));
        lines.push(Line::from(vec![Span::styled(
            format!("  {}", err),
            Style::default().fg(C_CRIT),
        )]));
    }

    let paragraph =
        Paragraph::new(lines).block(styled_block("Formatar Disco — Sistema de Arquivos"));
    frame.render_widget(paragraph, area);
}

fn draw_confirm(frame: &mut Frame, app: &App, area: Rect) {
    let disk_name = app
        .selected_device()
        .map(|d| d.name.to_uppercase())
        .unwrap_or_default();

    let fs_label = FormatFs::ALL
        .get(app.format_selected_fs)
        .map(|f| f.label())
        .unwrap_or("?");

    let mut lines = vec![
        Line::from(""),
        Line::from(vec![Span::styled(
            "  *** PERIGO: OPERACAO IRREVERSIVEL ***",
            Style::default().fg(C_CRIT).add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        Line::from(vec![Span::styled(
            format!(
                "  Voce esta prestes a APAGAR COMPLETAMENTE o disco /dev/{} ",
                disk_name.to_lowercase()
            ),
            Style::default().fg(C_CRIT),
        )]),
        Line::from(vec![Span::styled(
            format!("  e formata-lo como {}.", fs_label),
            Style::default().fg(C_CRIT),
        )]),
        Line::from(""),
        Line::from(vec![Span::styled(
            "  TODOS os dados serao perdidos permanentemente!",
            Style::default().fg(C_CRIT).add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                format!(
                    "  Digite \"{}\" para confirmar ({}/3): ",
                    disk_name, app.format_confirm_count
                ),
                Style::default().fg(C_WARN).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                &app.format_confirm_input,
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("_", Style::default().fg(C_ACCENT)),
        ]),
        Line::from(""),
        Line::from(vec![Span::styled(
            "  Esc = cancelar",
            Style::default().fg(C_DIM),
        )]),
    ];

    if let Some(ref err) = app.format_error {
        lines.push(Line::from(""));
        lines.push(Line::from(vec![Span::styled(
            format!("  {}", err),
            Style::default().fg(C_CRIT),
        )]));
    }

    let paragraph = Paragraph::new(lines).block(styled_block("Formatar Disco — Confirmacao"));
    frame.render_widget(paragraph, area);
}

fn draw_formatting(frame: &mut Frame, app: &App, area: Rect) {
    let mut lines = vec![
        Line::from(""),
        Line::from(vec![Span::styled(
            "  Formatando disco... Nao desconecte!",
            Style::default().fg(C_WARN).add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
    ];

    for step in &app.format_step_log {
        let (icon, color) = if step.output.is_empty() && step.success {
            ("  ...", C_ACCENT) // em progresso
        } else if step.success {
            ("  OK ", C_GOOD)
        } else {
            ("  ERR", C_CRIT)
        };
        lines.push(Line::from(vec![
            Span::styled(icon, Style::default().fg(color)),
            Span::styled(
                format!("  {}", step.description),
                Style::default().fg(Color::White),
            ),
        ]));
    }

    let paragraph = Paragraph::new(lines).block(styled_block("Formatar Disco — Em Progresso"));
    frame.render_widget(paragraph, area);
}

fn draw_format_done(frame: &mut Frame, app: &App, area: Rect) {
    let mut lines = vec![Line::from("")];

    if let Some(ref result) = app.format_result {
        // Steps log
        for step in &result.steps_log {
            let (icon, color) = if step.success {
                ("  OK ", C_GOOD)
            } else {
                ("  ERR", C_CRIT)
            };
            lines.push(Line::from(vec![
                Span::styled(icon, Style::default().fg(color)),
                Span::styled(
                    format!("  {}", step.description),
                    Style::default().fg(Color::White),
                ),
            ]));
        }

        lines.push(Line::from(""));

        if result.success {
            lines.push(Line::from(vec![Span::styled(
                "  Formatacao concluida com sucesso!",
                Style::default().fg(C_GOOD).add_modifier(Modifier::BOLD),
            )]));
            lines.push(Line::from(vec![Span::styled(
                format!(
                    "  {} formatado como {} em {}",
                    result.disk_path,
                    result.filesystem.label(),
                    result.partition_path
                ),
                Style::default().fg(Color::White),
            )]));

            if let Some(ref mp) = app.format_mount_point {
                lines.push(Line::from(vec![Span::styled(
                    format!("  Montado em: {}", mp),
                    Style::default().fg(C_GOOD),
                )]));
            }

            lines.push(Line::from(""));
            lines.push(Line::from(vec![Span::styled(
                "  Deseja copiar arquivos de volta ao disco?",
                Style::default().fg(C_ACCENT),
            )]));
            lines.push(Line::from(vec![Span::styled(
                "  c = copiar arquivos  r = voltar",
                Style::default().fg(C_DIM),
            )]));
        } else {
            lines.push(Line::from(vec![Span::styled(
                "  Formatacao falhou!",
                Style::default().fg(C_CRIT).add_modifier(Modifier::BOLD),
            )]));
            lines.push(Line::from(vec![Span::styled(
                "  r = voltar",
                Style::default().fg(C_DIM),
            )]));
        }
    } else if let Some(ref err) = app.format_error {
        lines.push(Line::from(vec![Span::styled(
            format!("  Erro: {}", err),
            Style::default().fg(C_CRIT),
        )]));
        lines.push(Line::from(""));
        lines.push(Line::from(vec![Span::styled(
            "  r = voltar",
            Style::default().fg(C_DIM),
        )]));
    }

    let paragraph = Paragraph::new(lines).block(styled_block("Formatar Disco — Resultado"));
    frame.render_widget(paragraph, area);
}

fn draw_select_source(frame: &mut Frame, app: &App, area: Rect) {
    let mut lines = vec![
        Line::from(""),
        Line::from(vec![Span::styled(
            "  Adicione pastas para copiar ao disco (uma por vez):",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        )]),
        Line::from(vec![Span::styled(
            "  Exemplo: ~/Documents/hdtools-midias/sda1",
            Style::default().fg(C_DIM),
        )]),
        Line::from(""),
    ];

    // Fila de fontes adicionadas
    if !app.format_sources.is_empty() {
        lines.push(Line::from(vec![Span::styled(
            format!("  Fontes ({}):", app.format_sources.len()),
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        )]));
        let mut total_files = 0usize;
        let mut total_bytes = 0u64;
        for (i, source) in app.format_sources.iter().enumerate() {
            let short = short_path(&source.path, 50);
            let status = if source.counted {
                total_files += source.files;
                total_bytes += source.bytes;
                format!("{} arq, {}", source.files, bytesize::ByteSize(source.bytes))
            } else {
                "contando...".into()
            };
            lines.push(Line::from(vec![
                Span::styled(format!("  {}. ", i + 1), Style::default().fg(C_DIM)),
                Span::styled(short, Style::default().fg(Color::White)),
                Span::styled(format!("  ({})", status), Style::default().fg(C_DIM)),
            ]));
        }
        lines.push(Line::from(vec![
            Span::styled("  Total: ", Style::default().fg(C_ACCENT)),
            Span::styled(
                format!(
                    "{} arquivos, {}",
                    total_files,
                    bytesize::ByteSize(total_bytes)
                ),
                Style::default().fg(Color::White),
            ),
        ]));
        lines.push(Line::from(""));
    }

    // Input
    lines.push(Line::from(vec![
        Span::styled("  > ", Style::default().fg(C_ACCENT)),
        Span::styled(
            &app.format_source_input,
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("_", Style::default().fg(C_ACCENT)),
    ]));
    lines.push(Line::from(""));

    // Instrucoes
    if app.format_sources.is_empty() {
        lines.push(Line::from(vec![Span::styled(
            "  Enter = adicionar pasta  Esc = cancelar",
            Style::default().fg(C_DIM),
        )]));
    } else {
        lines.push(Line::from(vec![Span::styled(
            "  Enter = adicionar pasta  Enter (vazio) = iniciar copia  Del = remover ultima  Esc = cancelar",
            Style::default().fg(C_DIM),
        )]));
    }

    if let Some(ref mp) = app.format_mount_point {
        lines.push(Line::from(vec![
            Span::styled("  Destino: ", Style::default().fg(C_DIM)),
            Span::styled(mp.as_str(), Style::default().fg(Color::White)),
        ]));
    }

    if let Some(ref err) = app.format_error {
        lines.push(Line::from(""));
        lines.push(Line::from(vec![Span::styled(
            format!("  {}", err),
            Style::default().fg(C_CRIT),
        )]));
    }

    let paragraph = Paragraph::new(lines).block(styled_block("Formatar Disco — Copiar Arquivos"));
    frame.render_widget(paragraph, area);
}

/// Encurta path longo para exibicao
fn short_path(path: &str, max_len: usize) -> String {
    if path.len() <= max_len {
        return path.to_string();
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let display = if !home.is_empty() && path.starts_with(&home) {
        format!("~{}", &path[home.len()..])
    } else {
        path.to_string()
    };
    if display.len() <= max_len {
        return display;
    }
    format!("...{}", &display[display.len() - max_len + 3..])
}

fn draw_copying(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // titulo + fonte
            Constraint::Length(3), // gauge bytes
            Constraint::Length(3), // gauge arquivos
            Constraint::Length(3), // velocidade + ETA
            Constraint::Length(2), // arquivo atual
            Constraint::Min(0),    // padding
        ])
        .margin(1)
        .split(area);

    let block = styled_block("Formatar Disco — Copiando Arquivos");
    frame.render_widget(block, area);

    // Titulo com indicador de fonte (bounds check)
    let num_sources = app.format_sources.len();
    let source_label = if num_sources > 1 {
        let idx = (app.format_copy_source_idx + 1).min(num_sources);
        format!(" Copiando fonte {}/{} ...", idx, num_sources)
    } else {
        " Copiando arquivos para o disco...".into()
    };
    let title = Paragraph::new(Line::from(vec![Span::styled(
        source_label,
        Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
    )]));
    frame.render_widget(title, chunks[0]);

    // Gauge de bytes (principal) — clamp para evitar >100%
    let (bytes_copied, bytes_total) = app.format_copy_bytes;
    let bytes_ratio = if bytes_total > 0 {
        (bytes_copied as f64 / bytes_total as f64).min(1.0)
    } else {
        0.0
    };
    let bytes_gauge = Gauge::default()
        .gauge_style(Style::default().fg(C_ACCENT).bg(Color::DarkGray))
        .ratio(bytes_ratio)
        .label(format!(
            " {} / {} ({:.1}%)",
            bytesize::ByteSize(bytes_copied),
            bytesize::ByteSize(bytes_total),
            bytes_ratio * 100.0
        ));
    frame.render_widget(bytes_gauge, chunks[1]);

    // Gauge de arquivos — clamp para evitar >100%
    let (files_copied, files_total) = app.format_copy_files;
    let files_ratio = if files_total > 0 {
        (files_copied as f64 / files_total as f64).min(1.0)
    } else {
        0.0
    };
    let files_gauge = Gauge::default()
        .gauge_style(Style::default().fg(C_GOOD).bg(Color::DarkGray))
        .ratio(files_ratio)
        .label(format!(" Arquivos: {}/{}", files_copied, files_total));
    frame.render_widget(files_gauge, chunks[2]);

    // Velocidade + ETA (com guards contra NaN/Infinity)
    let speed = app.format_copy_speed;
    let speed_str = if !speed.is_finite() || speed <= 0.0 {
        "-- MB/s".into()
    } else if speed > 1_048_576.0 {
        format!("{:.1} MB/s", speed / 1_048_576.0)
    } else if speed > 1024.0 {
        format!("{:.0} KB/s", speed / 1024.0)
    } else {
        format!("{:.0} B/s", speed)
    };

    let remaining_bytes = bytes_total.saturating_sub(bytes_copied);
    let eta_str = if speed.is_finite() && speed > 0.0 && remaining_bytes > 0 {
        let eta_secs = remaining_bytes as f64 / speed;
        if eta_secs > 3600.0 {
            format!(
                "~{:.0}h{:02.0}m{:02.0}s",
                eta_secs / 3600.0,
                (eta_secs % 3600.0) / 60.0,
                eta_secs % 60.0
            )
        } else if eta_secs > 60.0 {
            format!("~{:.0}m{:02.0}s", eta_secs / 60.0, eta_secs % 60.0)
        } else {
            format!("~{:.0}s", eta_secs)
        }
    } else {
        "calculando...".into()
    };

    let speed_line = Paragraph::new(Line::from(vec![
        Span::styled(" Velocidade: ", Style::default().fg(C_DIM)),
        Span::styled(
            &speed_str,
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("    ETA: ", Style::default().fg(C_DIM)),
        Span::styled(&eta_str, Style::default().fg(Color::White)),
    ]));
    frame.render_widget(speed_line, chunks[3]);

    // Arquivo atual
    let current = Paragraph::new(Line::from(vec![
        Span::styled(" Arquivo: ", Style::default().fg(C_DIM)),
        Span::styled(&app.format_copy_current, Style::default().fg(Color::White)),
    ]));
    frame.render_widget(current, chunks[4]);
}

fn draw_copy_done(frame: &mut Frame, app: &App, area: Rect) {
    let mut lines = vec![Line::from("")];

    if let Some(ref err) = app.format_error {
        lines.push(Line::from(vec![Span::styled(
            format!("  Erro durante a copia: {}", err),
            Style::default().fg(C_CRIT),
        )]));
    } else {
        let (files, _) = app.format_copy_files;
        let (bytes, _) = app.format_copy_bytes;
        lines.push(Line::from(vec![Span::styled(
            "  Copia concluida com sucesso!",
            Style::default().fg(C_GOOD).add_modifier(Modifier::BOLD),
        )]));
        lines.push(Line::from(""));
        lines.push(Line::from(vec![
            Span::styled("  Arquivos copiados: ", Style::default().fg(C_ACCENT)),
            Span::styled(format!("{}", files), Style::default().fg(Color::White)),
        ]));
        lines.push(Line::from(vec![
            Span::styled("  Total de dados: ", Style::default().fg(C_ACCENT)),
            Span::styled(
                format!("{}", bytesize::ByteSize(bytes)),
                Style::default().fg(Color::White),
            ),
        ]));

        // Fontes
        if app.format_sources.len() > 1 {
            lines.push(Line::from(vec![
                Span::styled("  Fontes: ", Style::default().fg(C_ACCENT)),
                Span::styled(
                    format!("{} pastas", app.format_sources.len()),
                    Style::default().fg(Color::White),
                ),
            ]));
        }

        // Tempo e velocidade
        let elapsed = app.format_copy_elapsed;
        if elapsed > 0.1 {
            let avg_speed = bytes as f64 / elapsed;
            let speed_str = if avg_speed > 1_048_576.0 {
                format!("{:.1} MB/s", avg_speed / 1_048_576.0)
            } else if avg_speed > 1024.0 {
                format!("{:.0} KB/s", avg_speed / 1024.0)
            } else {
                format!("{:.0} B/s", avg_speed)
            };
            let time_str = if elapsed > 3600.0 {
                format!(
                    "{:.0}h{:02.0}m{:02.0}s",
                    elapsed / 3600.0,
                    (elapsed % 3600.0) / 60.0,
                    elapsed % 60.0
                )
            } else if elapsed > 60.0 {
                format!("{:.0}m{:02.0}s", elapsed / 60.0, elapsed % 60.0)
            } else {
                format!("{:.1}s", elapsed)
            };
            lines.push(Line::from(format!(
                "  Tempo: {}  Velocidade media: {}",
                time_str, speed_str
            )));
        }

        if let Some(ref mp) = app.format_mount_point {
            lines.push(Line::from(vec![
                Span::styled("  Destino: ", Style::default().fg(C_ACCENT)),
                Span::styled(mp.as_str(), Style::default().fg(Color::White)),
            ]));
        }
    }

    lines.push(Line::from(""));
    lines.push(Line::from(vec![Span::styled(
        "  o = abrir disco  r = voltar",
        Style::default().fg(C_DIM),
    )]));

    let paragraph = Paragraph::new(lines).block(styled_block("Formatar Disco — Copia Concluida"));
    frame.render_widget(paragraph, area);
}
