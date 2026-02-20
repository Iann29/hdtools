use crate::tui::app::App;
use crate::tui::views::{styled_block, C_ACCENT, C_DIM, C_GOOD};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    if app.report_result.is_some() {
        draw_complete(frame, app, area);
    } else if app.report_running {
        draw_running(frame, app, area);
    } else {
        draw_idle(frame, app, area);
    }
}

fn draw_idle(frame: &mut Frame, _app: &App, area: Rect) {
    let block = styled_block("Relatorio Completo");

    let lines = vec![
        Line::from(""),
        Line::from(""),
        Line::from(vec![Span::styled(
            "   Gerar Relatorio Completo",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        Line::from(vec![Span::styled(
            "   Gera um arquivo com todas as informacoes do disco:",
            Style::default().fg(Color::White),
        )]),
        Line::from(""),
        Line::from(vec![
            Span::styled("   * ", Style::default().fg(C_DIM)),
            Span::styled(
                "Informacoes do disco (modelo, tamanho, etc)",
                Style::default().fg(Color::White),
            ),
        ]),
        Line::from(vec![
            Span::styled("   * ", Style::default().fg(C_DIM)),
            Span::styled(
                "Saude do disco (indicadores SMART)",
                Style::default().fg(Color::White),
            ),
        ]),
        Line::from(vec![
            Span::styled("   * ", Style::default().fg(C_DIM)),
            Span::styled(
                "Verificacao de superficie (procura defeitos)",
                Style::default().fg(Color::White),
            ),
        ]),
        Line::from(vec![
            Span::styled("   * ", Style::default().fg(C_DIM)),
            Span::styled(
                "Teste de velocidade (leitura continua e espalhada)",
                Style::default().fg(Color::White),
            ),
        ]),
        Line::from(""),
        Line::from(vec![Span::styled(
            "   O arquivo gerado pode ser usado para documentacao",
            Style::default().fg(C_DIM),
        )]),
        Line::from(vec![Span::styled(
            "   ou para enviar a um tecnico.",
            Style::default().fg(C_DIM),
        )]),
        Line::from(""),
        Line::from(vec![Span::styled(
            "   Pressione Enter para gerar o relatorio",
            Style::default().fg(C_GOOD).add_modifier(Modifier::BOLD),
        )]),
    ];

    let paragraph = Paragraph::new(lines).block(block);
    frame.render_widget(paragraph, area);
}

fn draw_running(frame: &mut Frame, app: &App, area: Rect) {
    let block = styled_block("Relatorio - Gerando...");

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(3)])
        .split(inner);

    // Header
    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            " GERANDO ",
            Style::default()
                .fg(Color::Black)
                .bg(C_ACCENT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            "Coletando dados do disco... isso pode demorar alguns minutos.",
            Style::default().fg(Color::White),
        ),
    ]));
    frame.render_widget(header, rows[0]);

    // Log messages
    let log_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(C_DIM))
        .title(Span::styled(" Progresso ", Style::default().fg(C_ACCENT)));

    let inner_height = log_block.inner(rows[1]).height as usize;

    let visible: Vec<&String> = app
        .report_log
        .iter()
        .rev()
        .take(inner_height)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    let lines: Vec<Line> = visible
        .iter()
        .enumerate()
        .map(|(i, msg)| {
            let is_last = i == visible.len().saturating_sub(1);
            let style = if is_last {
                Style::default().fg(Color::White)
            } else {
                Style::default().fg(C_DIM)
            };
            Line::from(vec![
                Span::styled("  > ", Style::default().fg(C_ACCENT)),
                Span::styled(msg.as_str(), style),
            ])
        })
        .collect();

    let log = Paragraph::new(lines).block(log_block);
    frame.render_widget(log, rows[1]);
}

fn draw_complete(frame: &mut Frame, app: &App, area: Rect) {
    let block = styled_block("Relatorio - Pronto!");

    let path = app.report_result.as_deref().unwrap_or("desconhecido");

    let mut lines = vec![
        Line::from(""),
        Line::from(""),
        Line::from(vec![Span::styled(
            "   Relatorio gerado com sucesso!",
            Style::default().fg(C_GOOD).add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        Line::from(vec![
            Span::styled("   Salvo em: ", Style::default().fg(C_DIM)),
            Span::styled(
                path,
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
    ];

    // Show log summary
    if !app.report_log.is_empty() {
        lines.push(Line::from(vec![Span::styled(
            "   Etapas concluidas:",
            Style::default()
                .fg(C_ACCENT)
                .add_modifier(Modifier::UNDERLINED),
        )]));

        for msg in &app.report_log {
            lines.push(Line::from(vec![
                Span::styled("   + ", Style::default().fg(C_GOOD)),
                Span::styled(msg.as_str(), Style::default().fg(C_DIM)),
            ]));
        }

        lines.push(Line::from(""));
    }

    lines.push(Line::from(vec![Span::styled(
        "   Pressione Enter para gerar novamente",
        Style::default().fg(C_DIM),
    )]));

    let paragraph = Paragraph::new(lines).block(block);
    frame.render_widget(paragraph, area);
}
