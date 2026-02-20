use crate::tui::app::App;
use crate::tui::views::{styled_block, C_ACCENT, C_CRIT, C_DIM, C_GOOD, C_WARN};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Sparkline};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let outer = styled_block("Temperatura");

    if app.temp_history.is_empty() && app.temp_current.is_none() {
        draw_empty(frame, app, outer, area);
        return;
    }

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .margin(1)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(outer.inner(area));

    frame.render_widget(outer, area);

    draw_current_temp(frame, app, cols[0]);
    draw_history(frame, app, cols[1]);
}

fn draw_empty(frame: &mut Frame, app: &App, block: Block, area: Rect) {
    let mut lines = vec![
        Line::from(""),
        Line::from(""),
        Line::from(vec![Span::styled(
            "   Temperatura do Disco",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        Line::from(vec![Span::styled(
            "   Mostra a temperatura atual do disco em tempo real.",
            Style::default().fg(Color::White),
        )]),
        Line::from(vec![Span::styled(
            "   Discos muito quentes podem ter problemas ou vida util menor.",
            Style::default().fg(Color::White),
        )]),
        Line::from(""),
    ];

    if let Some(ref err) = app.temp_error {
        lines.push(Line::from(vec![Span::styled(
            format!("   Erro: {err}"),
            Style::default().fg(C_CRIT),
        )]));
        lines.push(Line::from(""));
    }

    if app.temp_running {
        lines.push(Line::from(vec![Span::styled(
            "   Aguardando leituras...",
            Style::default().fg(C_DIM),
        )]));
    } else {
        lines.push(Line::from(vec![Span::styled(
            "   O monitoramento inicia automaticamente nesta aba.",
            Style::default().fg(C_DIM),
        )]));
    }

    let paragraph = Paragraph::new(lines).block(block);
    frame.render_widget(paragraph, area);
}

fn draw_current_temp(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(C_DIM))
        .title(Span::styled(
            " Agora ",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        ));

    if let Some(temp) = app.temp_current {
        let (color, label, tip) = temp_info(temp as f64);

        let inner = block.inner(area);
        frame.render_widget(block, area);

        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(2),
                Constraint::Length(3),
                Constraint::Length(2),
                Constraint::Length(2),
                Constraint::Min(0),
            ])
            .split(inner);

        // Temperature value
        let temp_display = Paragraph::new(Line::from(vec![Span::styled(
            format!("  {}C", temp),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )]))
        .alignment(Alignment::Center);
        frame.render_widget(temp_display, rows[1]);

        // Status label
        let status = Paragraph::new(Line::from(vec![Span::styled(
            label,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )]))
        .alignment(Alignment::Center);
        frame.render_widget(status, rows[2]);

        // Tip
        let tip_widget = Paragraph::new(Line::from(vec![Span::styled(
            tip,
            Style::default().fg(C_DIM),
        )]))
        .alignment(Alignment::Center);
        frame.render_widget(tip_widget, rows[3]);

        // Min/Max from history
        if !app.temp_history.is_empty() {
            let min = app
                .temp_history
                .iter()
                .map(|(_, t)| *t)
                .fold(f64::INFINITY, f64::min);
            let max = app
                .temp_history
                .iter()
                .map(|(_, t)| *t)
                .fold(f64::NEG_INFINITY, f64::max);

            let stats = Paragraph::new(vec![
                Line::from(vec![
                    Span::styled(" Minima: ", Style::default().fg(C_DIM)),
                    Span::styled(format!("{}C", min as i64), Style::default().fg(C_GOOD)),
                ]),
                Line::from(vec![
                    Span::styled(" Maxima: ", Style::default().fg(C_DIM)),
                    Span::styled(
                        format!("{}C", max as i64),
                        Style::default().fg(temp_info(max).0),
                    ),
                ]),
            ]);
            frame.render_widget(stats, rows[4]);
        }
    } else {
        let paragraph = Paragraph::new(Line::from(vec![Span::styled(
            " --C",
            Style::default().fg(C_DIM),
        )]))
        .block(block);
        frame.render_widget(paragraph, area);
    }
}

fn draw_history(frame: &mut Frame, app: &App, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(area);

    // Sparkline graph
    draw_sparkline(frame, app, rows[0]);

    // Recent readings list
    draw_readings_list(frame, app, rows[1]);
}

fn draw_sparkline(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(C_DIM))
        .title(Span::styled(
            " Grafico ",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        ));

    if app.temp_history.is_empty() {
        let paragraph = Paragraph::new(Line::from(vec![Span::styled(
            " Sem dados ainda",
            Style::default().fg(C_DIM),
        )]))
        .block(block);
        frame.render_widget(paragraph, area);
        return;
    }

    let data: Vec<u64> = app
        .temp_history
        .iter()
        .map(|(_, t)| (*t).max(0.0) as u64)
        .collect();

    let max_val = data.iter().copied().max().unwrap_or(60);
    let color = if max_val >= 55 {
        C_CRIT
    } else if max_val >= 45 {
        C_WARN
    } else {
        C_GOOD
    };

    let sparkline = Sparkline::default()
        .block(block)
        .data(&data)
        .max(max_val + 10)
        .style(Style::default().fg(color));

    frame.render_widget(sparkline, area);
}

fn draw_readings_list(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(C_DIM))
        .title(Span::styled(
            " Leituras Recentes ",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        ));

    let inner_height = block.inner(area).height as usize;

    let lines: Vec<Line> = app
        .temp_history
        .iter()
        .rev()
        .take(inner_height)
        .map(|(ts, temp)| {
            let (color, label, _) = temp_info(*temp);
            Line::from(vec![
                Span::styled(format!(" {ts}  "), Style::default().fg(C_DIM)),
                Span::styled(
                    format!("{}C", *temp as i64),
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!("  {}", label), Style::default().fg(color)),
            ])
        })
        .collect();

    let paragraph = Paragraph::new(lines).block(block);
    frame.render_widget(paragraph, area);
}

fn temp_info(temp: f64) -> (Color, &'static str, &'static str) {
    if temp >= 60.0 {
        (C_CRIT, "PERIGO", "Desligue! Risco de dano")
    } else if temp >= 55.0 {
        (C_CRIT, "CRITICO", "Temperatura perigosa")
    } else if temp >= 45.0 {
        (C_WARN, "QUENTE", "Melhore a ventilacao")
    } else if temp >= 35.0 {
        (C_GOOD, "NORMAL", "Temperatura ideal")
    } else {
        (C_GOOD, "FRIO", "Tudo certo")
    }
}
