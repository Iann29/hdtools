use crate::tui::app::App;
use crate::tui::views::{styled_block, C_ACCENT, C_CRIT, C_DIM, C_GOOD, C_WARN};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Cell, Gauge, Paragraph, Row, Table};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    // Idle state: not running and no result
    if !app.scan_running && app.scan_result_msg.is_none() && app.scan_bytes_read == 0 {
        draw_idle(frame, area);
        return;
    }

    // Main layout: progress/status (top 5 lines) | results (flex)
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(5), Constraint::Min(6)])
        .split(area);

    // --- Top: Progress ---
    if app.scan_running {
        draw_progress(frame, app, chunks[0]);
    } else {
        draw_result_summary(frame, app, chunks[0]);
    }

    // --- Bottom: Results ---
    draw_results(frame, app, chunks[1]);
}

fn draw_idle(frame: &mut Frame, area: Rect) {
    let block = styled_block("Verificacao de Superficie");

    let lines = vec![
        Line::from(""),
        Line::from(""),
        Line::from(vec![Span::styled(
            "   Verificacao de Superficie do Disco",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        Line::from(vec![Span::styled(
            "   Le o disco inteiro para encontrar regioes com problemas.",
            Style::default().fg(Color::White),
        )]),
        Line::from(vec![Span::styled(
            "   Nao apaga nenhum dado - apenas verifica a integridade.",
            Style::default().fg(Color::White),
        )]),
        Line::from(""),
        Line::from(vec![Span::styled(
            "   Pode demorar bastante dependendo do tamanho do disco.",
            Style::default().fg(C_DIM),
        )]),
        Line::from(""),
        Line::from(""),
        Line::from(vec![Span::styled(
            "   Pressione Enter para iniciar a verificacao",
            Style::default().fg(C_GOOD).add_modifier(Modifier::BOLD),
        )]),
    ];

    let paragraph = Paragraph::new(lines).block(block);
    frame.render_widget(paragraph, area);
}

fn draw_progress(frame: &mut Frame, app: &App, area: Rect) {
    let ratio = if app.scan_total > 0 {
        (app.scan_bytes_read as f64 / app.scan_total as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let percent = (ratio * 100.0) as u64;
    let scanned_gb = app.scan_bytes_read as f64 / (1024.0 * 1024.0 * 1024.0);
    let total_gb = app.scan_total as f64 / (1024.0 * 1024.0 * 1024.0);

    let bad_count = app.scan_bad_blocks.len();
    let bad_text = if bad_count == 0 {
        "nenhum problema".to_string()
    } else {
        format!("{} problema(s) encontrado(s)!", bad_count)
    };

    let label = format!(
        "{}% - {:.1} / {:.1} GB  |  {}",
        percent, scanned_gb, total_gb, bad_text,
    );

    let gauge_color = if bad_count > 0 { C_CRIT } else { C_ACCENT };

    let gauge = Gauge::default()
        .block(styled_block("Verificando..."))
        .gauge_style(
            Style::default()
                .fg(gauge_color)
                .add_modifier(Modifier::BOLD),
        )
        .ratio(ratio)
        .label(label);

    frame.render_widget(gauge, area);
}

fn draw_result_summary(frame: &mut Frame, app: &App, area: Rect) {
    let bad_count = app.scan_bad_blocks.len();
    let slow_count = app.scan_slow_blocks.len();

    let (verdict, verdict_color, explanation) = if bad_count == 0 && slow_count == 0 {
        (
            "DISCO SAUDAVEL",
            C_GOOD,
            "Nenhum problema encontrado na verificacao.",
        )
    } else if bad_count == 0 {
        (
            "DISCO COM ALERTAS",
            C_WARN,
            "Algumas regioes estao lentas mas sem defeitos.",
        )
    } else if bad_count < 5 {
        (
            "DISCO COM DEFEITOS",
            C_CRIT,
            "Foram encontradas regioes danificadas! Faca backup.",
        )
    } else {
        (
            "DISCO EM MAU ESTADO",
            C_CRIT,
            "Muitas regioes danificadas! Substitua o disco.",
        )
    };

    let lines = vec![
        Line::from(vec![
            Span::styled(
                format!("  {} ", verdict),
                Style::default()
                    .fg(Color::Black)
                    .bg(verdict_color)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(explanation, Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::styled("  Duracao: ", Style::default().fg(C_DIM)),
            Span::raw(format_duration(app.scan_elapsed)),
            Span::styled("   Velocidade: ", Style::default().fg(C_DIM)),
            Span::raw(format!("{:.1} MB/s", app.scan_speed)),
            Span::styled("   Defeitos: ", Style::default().fg(C_DIM)),
            Span::styled(
                format!("{}", bad_count),
                Style::default().fg(if bad_count == 0 { C_GOOD } else { C_CRIT }),
            ),
            Span::styled("   Regioes lentas: ", Style::default().fg(C_DIM)),
            Span::styled(
                format!("{}", slow_count),
                Style::default().fg(if slow_count == 0 { C_GOOD } else { C_WARN }),
            ),
        ]),
    ];

    let summary = Paragraph::new(lines).block(styled_block("Resultado da Verificacao"));
    frame.render_widget(summary, area);
}

fn draw_results(frame: &mut Frame, app: &App, area: Rect) {
    let has_bad = !app.scan_bad_blocks.is_empty();
    let has_slow = !app.scan_slow_blocks.is_empty();

    if !has_bad && !has_slow {
        let msg = if app.scan_running {
            "Verificando o disco..."
        } else if app.scan_result_msg.is_some() {
            "Nenhum problema encontrado - disco em bom estado!"
        } else {
            ""
        };
        let p = Paragraph::new(msg)
            .alignment(Alignment::Center)
            .style(Style::default().fg(if app.scan_running { C_DIM } else { C_GOOD }))
            .block(styled_block("Detalhes"));
        frame.render_widget(p, area);
        return;
    }

    // Split between bad blocks and slow blocks
    let constraints = if has_bad && has_slow {
        vec![Constraint::Percentage(50), Constraint::Percentage(50)]
    } else {
        vec![Constraint::Percentage(100)]
    };

    let result_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(area);

    let mut chunk_idx = 0;

    // --- Bad Blocks Table ---
    if has_bad {
        let header = Row::new(vec![
            Cell::from("Posicao").style(Style::default().fg(C_CRIT).add_modifier(Modifier::BOLD)),
            Cell::from("Tamanho").style(Style::default().fg(C_CRIT).add_modifier(Modifier::BOLD)),
            Cell::from("Problema").style(Style::default().fg(C_CRIT).add_modifier(Modifier::BOLD)),
        ])
        .height(1);

        let rows: Vec<Row> = app
            .scan_bad_blocks
            .iter()
            .skip(app.scan_scroll)
            .map(|bb| {
                let position = format_position(bb.offset);
                Row::new(vec![
                    Cell::from(position),
                    Cell::from(format_size(bb.size)),
                    Cell::from("Setor danificado - nao consegue ler")
                        .style(Style::default().fg(C_CRIT)),
                ])
            })
            .collect();

        let table = Table::new(
            rows,
            [
                Constraint::Length(16),
                Constraint::Length(12),
                Constraint::Min(30),
            ],
        )
        .header(header)
        .block(styled_block("Regioes Danificadas (defeitos)"));

        frame.render_widget(table, result_chunks[chunk_idx]);
        chunk_idx += 1;
    }

    // --- Slow Blocks Table ---
    if has_slow {
        let header = Row::new(vec![
            Cell::from("Posicao").style(Style::default().fg(C_WARN).add_modifier(Modifier::BOLD)),
            Cell::from("Tamanho").style(Style::default().fg(C_WARN).add_modifier(Modifier::BOLD)),
            Cell::from("Demora").style(Style::default().fg(C_WARN).add_modifier(Modifier::BOLD)),
        ])
        .height(1);

        let rows: Vec<Row> = app
            .scan_slow_blocks
            .iter()
            .map(|sb| {
                let position = format_position(sb.offset);
                let time_color = if sb.read_time_ms > 1000 {
                    C_CRIT
                } else {
                    C_WARN
                };
                let time_label = if sb.read_time_ms > 1000 {
                    format!("{:.1}s (muito lento)", sb.read_time_ms as f64 / 1000.0)
                } else {
                    format!("{}ms (lento)", sb.read_time_ms)
                };
                Row::new(vec![
                    Cell::from(position),
                    Cell::from(format_size(sb.size)),
                    Cell::from(time_label).style(Style::default().fg(time_color)),
                ])
            })
            .collect();

        let table = Table::new(
            rows,
            [
                Constraint::Length(16),
                Constraint::Length(12),
                Constraint::Min(20),
            ],
        )
        .header(header)
        .block(styled_block("Regioes Lentas (possivel desgaste)"));

        frame.render_widget(table, result_chunks[chunk_idx]);
    }
}

fn format_position(offset: u64) -> String {
    let gb = offset as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 {
        format!("{:.2} GB", gb)
    } else {
        let mb = offset as f64 / (1024.0 * 1024.0);
        format!("{:.1} MB", mb)
    }
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

fn format_duration(secs: f64) -> String {
    if secs >= 3600.0 {
        let h = (secs / 3600.0) as u64;
        let m = ((secs % 3600.0) / 60.0) as u64;
        format!("{}h {}min", h, m)
    } else if secs >= 60.0 {
        let m = (secs / 60.0) as u64;
        let s = (secs % 60.0) as u64;
        format!("{}min {}s", m, s)
    } else {
        format!("{:.1}s", secs)
    }
}
