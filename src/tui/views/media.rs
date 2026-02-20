use crate::media::types::MediaType;
use crate::tui::app::{App, MediaPhase};
use crate::tui::views::{styled_block, C_ACCENT, C_CRIT, C_DIM, C_GOOD, C_WARN};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Gauge, Paragraph, Row, Table};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    match app.media_phase {
        MediaPhase::Idle => draw_idle(frame, app, area),
        MediaPhase::Scanning => draw_scanning(frame, app, area),
        MediaPhase::ScanDone => draw_scan_done(frame, app, area),
        MediaPhase::Copying => draw_copying(frame, app, area),
        MediaPhase::CopyDone => draw_copy_done(frame, app, area),
    }
}

fn draw_idle(frame: &mut Frame, app: &App, area: Rect) {
    let mut lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "Extrator de Midias",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from("Escaneia todas as particoes montadas do disco selecionado"),
        Line::from("procurando imagens, videos e audios."),
        Line::from(""),
        Line::from(vec![Span::styled(
            "Formatos suportados: ",
            Style::default().fg(C_DIM),
        )]),
        Line::from(vec![
            Span::styled("  Imagens: ", Style::default().fg(C_GOOD)),
            Span::raw("jpg, png, gif, bmp, webp, tiff, heic, raw, cr2, nef, arw, dng"),
        ]),
        Line::from(vec![
            Span::styled("  Videos:  ", Style::default().fg(C_WARN)),
            Span::raw("mp4, avi, mkv, mov, wmv, flv, webm, 3gp, m4v, ts, mts"),
        ]),
        Line::from(vec![
            Span::styled("  Audios:  ", Style::default().fg(C_ACCENT)),
            Span::raw("mp3, wav, flac, aac, ogg, wma, m4a, opus, aiff, ape"),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::raw("  "),
            Span::styled(
                if app.media_include_docs { "[x]" } else { "[ ]" },
                Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" Incluir documentos ", Style::default().fg(C_DIM)),
            Span::styled("(d)", Style::default().fg(C_ACCENT)),
            Span::styled(
                "  pdf, docx, xlsx, pptx, odt, txt, csv, epub...",
                Style::default().fg(C_DIM),
            ),
        ]),
        Line::from(""),
    ];

    if let Some(ref err) = app.media_error {
        lines.push(Line::from(Span::styled(
            format!("Erro anterior: {err}"),
            Style::default().fg(C_CRIT),
        )));
        lines.push(Line::from(""));
    }

    if app.selected_device().is_some() {
        lines.push(Line::from(vec![
            Span::raw("Pressione "),
            Span::styled(
                "Enter",
                Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" para iniciar o scan"),
        ]));
    } else {
        lines.push(Line::from(Span::styled(
            "Nenhum disco selecionado. Selecione um disco na aba Discos.",
            Style::default().fg(C_CRIT),
        )));
    }

    let paragraph = Paragraph::new(lines)
        .alignment(Alignment::Center)
        .block(styled_block("Midias"));
    frame.render_widget(paragraph, area);
}

fn draw_scanning(frame: &mut Frame, app: &App, area: Rect) {
    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "Escaneando particoes...",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(format!(
            "Midias encontradas: {}",
            app.media_scan_files_found
        )),
        Line::from(""),
        Line::from(Span::styled(
            truncate_path(
                &app.media_scan_current,
                area.width.saturating_sub(6) as usize,
            ),
            Style::default().fg(C_DIM),
        )),
    ];

    let paragraph = Paragraph::new(lines)
        .alignment(Alignment::Center)
        .block(styled_block("Midias - Escaneando"));
    frame.render_widget(paragraph, area);
}

fn draw_scan_done(frame: &mut Frame, app: &App, area: Rect) {
    let result = match &app.media_scan_result {
        Some(r) => r,
        None => return,
    };

    // Layout: Resumo(esquerda) | Lista(direita)
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(32), Constraint::Min(30)])
        .split(area);

    // === Resumo (esquerda) ===
    let img_size = format_size(result.size_of(MediaType::Image));
    let vid_size = format_size(result.size_of(MediaType::Video));
    let aud_size = format_size(result.size_of(MediaType::Audio));
    let total_size = format_size(result.total_size);

    let mut categories: Vec<(&str, usize, String, Color)> = vec![
        ("Imagens", result.images.len(), img_size, C_GOOD),
        ("Videos", result.videos.len(), vid_size, C_WARN),
        ("Audios", result.audios.len(), aud_size, C_ACCENT),
    ];
    if !result.documents.is_empty() {
        let doc_size = format_size(result.size_of(MediaType::Document));
        categories.push(("Documentos", result.documents.len(), doc_size, C_DIM));
    }

    let mut summary_lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "RESUMO",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
    ];

    for (i, (label, count, size, color)) in categories.iter().enumerate() {
        let marker = if i == app.media_selected_type {
            "> "
        } else {
            "  "
        };
        summary_lines.push(Line::from(vec![
            Span::styled(marker, Style::default().fg(C_ACCENT)),
            Span::styled(
                format!("{label}: "),
                Style::default().fg(*color).add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!("{count:>6} ({size})")),
        ]));
    }

    summary_lines.extend(vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Total: ", Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(format!("{:>6} ({total_size})", result.total_files())),
        ]),
    ]);

    if !result.skipped_unmounted.is_empty() {
        summary_lines.push(Line::from(""));
        let parts = result.skipped_unmounted.join(", ");
        summary_lines.push(Line::from(Span::styled(
            format!("  {} puladas: {}", result.skipped_unmounted.len(), parts),
            Style::default().fg(C_DIM),
        )));
    }

    if let Some(ref err) = app.media_error {
        summary_lines.push(Line::from(""));
        summary_lines.push(Line::from(Span::styled(
            format!("  Erro: {err}"),
            Style::default().fg(C_CRIT),
        )));
    }

    let summary = Paragraph::new(summary_lines).block(styled_block("Resumo"));
    frame.render_widget(summary, chunks[0]);

    // === Lista (direita) ===
    let files = match app.media_selected_type {
        0 => &result.images,
        1 => &result.videos,
        2 => &result.audios,
        3 => &result.documents,
        _ => &result.images,
    };

    let type_label = match app.media_selected_type {
        0 => "Imagens",
        1 => "Videos",
        2 => "Audios",
        3 => "Documentos",
        _ => "Imagens",
    };

    let header = Row::new(vec!["Nome", "Tamanho"])
        .style(Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD));

    let max_rows = chunks[1].height.saturating_sub(4) as usize;
    let scroll = app.media_scroll.min(files.len().saturating_sub(max_rows));

    let rows: Vec<Row> = files
        .iter()
        .skip(scroll)
        .take(max_rows)
        .map(|f| {
            Row::new(vec![
                truncate_name(&f.name, chunks[1].width.saturating_sub(16) as usize),
                format_size(f.size),
            ])
        })
        .collect();

    let block_title = format!("{type_label} ({}/{})", scroll + 1, files.len());
    let table = Table::new(rows, [Constraint::Min(20), Constraint::Length(12)])
        .header(header)
        .block(styled_block(&block_title));

    frame.render_widget(table, chunks[1]);
}

fn draw_copying(frame: &mut Frame, app: &App, area: Rect) {
    let (copied, total) = app.media_copy_progress;
    let ratio = if total > 0 {
        copied as f64 / total as f64
    } else {
        0.0
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(5),
            Constraint::Min(3),
        ])
        .split(area);

    // Titulo
    let title = Paragraph::new(Line::from(vec![
        Span::styled(
            "Copiando midias... ",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!("{copied}/{total} arquivos")),
    ]))
    .alignment(Alignment::Center)
    .block(styled_block("Midias - Copiando"));
    frame.render_widget(title, chunks[0]);

    // Gauge
    let gauge = Gauge::default()
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(C_DIM)),
        )
        .gauge_style(Style::default().fg(C_ACCENT))
        .ratio(ratio.min(1.0))
        .label(format!("{:.0}%", ratio * 100.0));
    frame.render_widget(gauge, chunks[1]);

    // Arquivo atual
    let current = Paragraph::new(vec![
        Line::from(""),
        Line::from(Span::styled(
            truncate_path(
                &app.media_copy_current,
                area.width.saturating_sub(6) as usize,
            ),
            Style::default().fg(C_DIM),
        )),
    ])
    .alignment(Alignment::Center);
    frame.render_widget(current, chunks[2]);
}

fn draw_copy_done(frame: &mut Frame, app: &App, area: Rect) {
    let dest = app.media_dest_path.as_deref().unwrap_or("?");

    let mut lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "Copia concluida!",
            Style::default().fg(C_GOOD).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::raw("Midias salvas em: "),
            Span::styled(dest, Style::default().fg(C_ACCENT)),
        ]),
        Line::from(""),
    ];

    if let Some(ref result) = app.media_scan_result {
        let docs_part = if !result.documents.is_empty() {
            format!(", {} documentos", result.documents.len())
        } else {
            String::new()
        };
        lines.push(Line::from(format!(
            "{} imagens, {} videos, {} audios{} copiados",
            result.images.len(),
            result.videos.len(),
            result.audios.len(),
            docs_part,
        )));
        lines.push(Line::from(""));
    }

    lines.extend(vec![
        Line::from(vec![
            Span::raw("Pressione "),
            Span::styled(
                "o",
                Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" para abrir a pasta"),
        ]),
        Line::from(vec![
            Span::raw("Pressione "),
            Span::styled(
                "g",
                Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" para abrir a galeria"),
        ]),
        Line::from(vec![
            Span::raw("Pressione "),
            Span::styled(
                "r",
                Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" para novo scan"),
        ]),
    ]);

    let paragraph = Paragraph::new(lines)
        .alignment(Alignment::Center)
        .block(styled_block("Midias - Completo"));
    frame.render_widget(paragraph, area);
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn truncate_path(path: &str, max: usize) -> String {
    if path.len() <= max {
        path.to_string()
    } else if max > 3 {
        format!("...{}", &path[path.len() - (max - 3)..])
    } else {
        "...".to_string()
    }
}

fn truncate_name(name: &str, max: usize) -> String {
    if name.len() <= max {
        name.to_string()
    } else if max > 3 {
        format!("{}...", &name[..max - 3])
    } else {
        "...".to_string()
    }
}
