use crate::repair::types::{IssueSeverity, RepairOutputLine};
use crate::tui::app::{App, RepairPhase};
use crate::tui::views::{styled_block, C_ACCENT, C_BG_SELECT, C_CRIT, C_DIM, C_GOOD, C_WARN};
use ratatui::layout::{Alignment, Constraint, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Cell, Paragraph, Row, Table};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    match app.repair_phase {
        RepairPhase::Idle => draw_idle(frame, app, area),
        RepairPhase::Unmounting => draw_unmounting(frame, app, area),
        RepairPhase::Diagnosing => draw_diagnosing(frame, app, area),
        RepairPhase::DiagDone => draw_diag_done(frame, app, area),
        RepairPhase::Repairing => draw_repairing(frame, app, area),
        RepairPhase::RepairDone => draw_repair_done(frame, app, area),
    }
}

fn draw_idle(frame: &mut Frame, app: &App, area: Rect) {
    if app.repair_partitions.is_empty() {
        let msg = Paragraph::new("Nenhuma particao encontrada no disco selecionado.\nSelecione um disco na aba Discos e volte aqui.")
            .alignment(Alignment::Center)
            .style(Style::default().fg(C_DIM))
            .block(styled_block("Reparar Filesystem"));
        frame.render_widget(msg, area);
        return;
    }

    if let Some(ref err) = app.repair_error {
        let err_area = Rect::new(area.x, area.y, area.width, 3);
        let table_area = Rect::new(
            area.x,
            area.y + 3,
            area.width,
            area.height.saturating_sub(3),
        );

        let err_msg = Paragraph::new(err.as_str())
            .style(Style::default().fg(C_CRIT))
            .block(styled_block("Erro"));
        frame.render_widget(err_msg, err_area);
        draw_partition_table(frame, app, table_area);
    } else {
        draw_partition_table(frame, app, area);
    }
}

fn draw_partition_table(frame: &mut Frame, app: &App, area: Rect) {
    let header = Row::new(vec![
        Cell::from("Particao").style(Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD)),
        Cell::from("Tamanho").style(Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD)),
        Cell::from("Tipo").style(Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD)),
        Cell::from("Status").style(Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD)),
        Cell::from("Ferramenta").style(Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD)),
    ])
    .height(1);

    let rows: Vec<Row> = app
        .repair_partitions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            use crate::repair::types::PartitionMountStatus;

            let (status_text, status_style) = match &p.mount_status {
                PartitionMountStatus::Mounted(mp) => {
                    (format!("Montada ({})", mp), Style::default().fg(C_WARN))
                }
                PartitionMountStatus::Unmounted => {
                    ("Desmontada".into(), Style::default().fg(C_GOOD))
                }
                PartitionMountStatus::Unknown => {
                    ("Desconhecido".into(), Style::default().fg(C_DIM))
                }
            };

            let tool_style = if p.tool_available {
                Style::default().fg(C_GOOD)
            } else {
                Style::default().fg(C_CRIT)
            };

            let tool_text = if p.tool_available {
                p.tool_name.clone()
            } else if p.tool_name.is_empty() {
                "N/A".into()
            } else {
                format!("{} (nao instalado)", p.tool_name)
            };

            let row_style = if i == app.repair_selected_partition {
                Style::default().bg(C_BG_SELECT)
            } else {
                Style::default()
            };

            Row::new(vec![
                Cell::from(p.name.clone()),
                Cell::from(format!("{}", p.size)),
                Cell::from(p.fstype.clone()),
                Cell::from(status_text).style(status_style),
                Cell::from(tool_text).style(tool_style),
            ])
            .style(row_style)
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Length(10),
            Constraint::Min(20),
            Constraint::Length(22),
        ],
    )
    .header(header)
    .block(styled_block("Reparar Filesystem — Selecione uma particao"));

    frame.render_widget(table, area);
}

fn draw_unmounting(frame: &mut Frame, app: &App, area: Rect) {
    let part_name = app
        .repair_partitions
        .get(app.repair_selected_partition)
        .map(|p| p.name.as_str())
        .unwrap_or("?");

    let msg = Paragraph::new(format!("Desmontando {}...", part_name))
        .alignment(Alignment::Center)
        .style(Style::default().fg(C_ACCENT))
        .block(styled_block("Reparar Filesystem"));
    frame.render_widget(msg, area);
}

fn draw_diagnosing(frame: &mut Frame, app: &App, area: Rect) {
    let part_name = app
        .repair_partitions
        .get(app.repair_selected_partition)
        .map(|p| p.name.as_str())
        .unwrap_or("?");

    let msg = Paragraph::new(format!(
        "Diagnosticando {}...\n\nIsso pode levar alguns minutos dependendo do tamanho da particao.",
        part_name
    ))
    .alignment(Alignment::Center)
    .style(Style::default().fg(C_ACCENT))
    .block(styled_block("Reparar Filesystem — Diagnostico"));
    frame.render_widget(msg, area);
}

fn draw_diag_done(frame: &mut Frame, app: &App, area: Rect) {
    if let Some(ref diag) = app.repair_diagnosis {
        let title = format!(
            "Diagnostico — {} ({}) via {}",
            diag.partition, diag.fstype, diag.tool_used
        );

        let max_lines = area.height.saturating_sub(6) as usize;
        let total_lines = diag.output_lines.len();
        let scroll = app.repair_scroll.min(total_lines.saturating_sub(max_lines));

        let mut lines: Vec<Line> = diag
            .output_lines
            .iter()
            .skip(scroll)
            .take(max_lines)
            .map(|ol| severity_line(ol))
            .collect();

        // Separador + resumo
        lines.push(Line::from(""));
        lines.push(Line::from(vec![
            Span::styled(
                "Resumo: ",
                Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                &diag.summary,
                if diag.has_errors {
                    Style::default().fg(C_CRIT)
                } else {
                    Style::default().fg(C_GOOD)
                },
            ),
        ]));

        if diag.has_errors {
            // Aviso especial para NTFS
            if diag.fstype == "ntfs" || diag.fstype == "fuseblk" {
                lines.push(Line::from(vec![Span::styled(
                    "Nota: ntfsfix faz reparos basicos. Para reparo completo, use chkdsk no Windows.",
                    Style::default().fg(C_WARN),
                )]));
            }

            if app.repair_confirm_visible {
                lines.push(Line::from(vec![
                    Span::styled(
                        "Deseja reparar? ",
                        Style::default().fg(C_WARN).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("(s) Sim  (n) Nao", Style::default().fg(Color::White)),
                ]));
            }
        } else {
            lines.push(Line::from(vec![Span::styled(
                "Nenhum problema encontrado! Pressione 'r' para voltar.",
                Style::default().fg(C_GOOD),
            )]));
        }

        let paragraph = Paragraph::new(lines).block(styled_block(&title));
        frame.render_widget(paragraph, area);
    } else if let Some(ref err) = app.repair_error {
        let msg = Paragraph::new(err.as_str())
            .alignment(Alignment::Center)
            .style(Style::default().fg(C_CRIT))
            .block(styled_block("Diagnostico — Erro"));
        frame.render_widget(msg, area);
    }
}

fn draw_repairing(frame: &mut Frame, app: &App, area: Rect) {
    let part_name = app
        .repair_partitions
        .get(app.repair_selected_partition)
        .map(|p| p.name.as_str())
        .unwrap_or("?");

    let msg = Paragraph::new(format!(
        "Reparando {}...\n\nIsso pode levar varios minutos. Nao desconecte o disco!",
        part_name
    ))
    .alignment(Alignment::Center)
    .style(Style::default().fg(C_WARN))
    .block(styled_block("Reparar Filesystem — Reparando"));
    frame.render_widget(msg, area);
}

fn draw_repair_done(frame: &mut Frame, app: &App, area: Rect) {
    if let Some(ref result) = app.repair_result {
        let title = format!(
            "Reparo — {} ({}) via {}",
            result.partition, result.fstype, result.tool_used
        );

        let max_lines = area.height.saturating_sub(5) as usize;
        let total_lines = result.output_lines.len();
        let scroll = app.repair_scroll.min(total_lines.saturating_sub(max_lines));

        let mut lines: Vec<Line> = result
            .output_lines
            .iter()
            .skip(scroll)
            .take(max_lines)
            .map(|ol| severity_line(ol))
            .collect();

        lines.push(Line::from(""));
        lines.push(Line::from(vec![
            Span::styled(
                "Resultado: ",
                Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                &result.summary,
                if result.success {
                    Style::default().fg(C_GOOD)
                } else {
                    Style::default().fg(C_CRIT)
                },
            ),
        ]));

        lines.push(Line::from(vec![Span::styled(
            "Pressione 'r' para voltar ao inicio.",
            Style::default().fg(C_DIM),
        )]));

        let paragraph = Paragraph::new(lines).block(styled_block(&title));
        frame.render_widget(paragraph, area);
    } else if let Some(ref err) = app.repair_error {
        let msg = Paragraph::new(err.as_str())
            .alignment(Alignment::Center)
            .style(Style::default().fg(C_CRIT))
            .block(styled_block("Reparo — Erro"));
        frame.render_widget(msg, area);
    }
}

fn severity_line(ol: &RepairOutputLine) -> Line<'_> {
    let style = match ol.severity {
        IssueSeverity::Info => Style::default().fg(C_DIM),
        IssueSeverity::Warning => Style::default().fg(C_WARN),
        IssueSeverity::Error => Style::default().fg(C_CRIT),
    };
    Line::from(Span::styled(&ol.text, style))
}
