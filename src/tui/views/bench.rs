use crate::tui::app::{App, BenchPhase};
use crate::tui::views::{styled_block, C_ACCENT, C_CRIT, C_DIM, C_GOOD, C_WARN};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Gauge, Paragraph};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    match app.bench_phase {
        BenchPhase::Idle => draw_idle(frame, app, area),
        BenchPhase::Sequential => draw_sequential(frame, app, area),
        BenchPhase::Random => draw_random(frame, app, area),
        BenchPhase::Done => draw_done(frame, app, area),
    }
}

fn draw_idle(frame: &mut Frame, app: &App, area: Rect) {
    let block = styled_block("Teste de Velocidade");

    let mut lines = vec![
        Line::from(""),
        Line::from(""),
        Line::from(vec![Span::styled(
            "   Teste de Velocidade do Disco",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        Line::from(vec![Span::styled(
            "   Mede o quao rapido o disco consegue ler dados.",
            Style::default().fg(Color::White),
        )]),
        Line::from(""),
        Line::from(vec![
            Span::styled("   Etapa 1: ", Style::default().fg(C_DIM)),
            Span::styled("Leitura Continua", Style::default().fg(Color::White)),
            Span::styled(" (30s) ", Style::default().fg(C_DIM)),
            Span::styled(
                "- Velocidade ao ler arquivos grandes",
                Style::default().fg(C_DIM),
            ),
        ]),
        Line::from(vec![
            Span::styled("   Etapa 2: ", Style::default().fg(C_DIM)),
            Span::styled("Leitura Espalhada", Style::default().fg(Color::White)),
            Span::styled(" (30s) ", Style::default().fg(C_DIM)),
            Span::styled(
                "- Velocidade ao acessar muitos arquivos pequenos",
                Style::default().fg(C_DIM),
            ),
        ]),
        Line::from(""),
        Line::from(""),
    ];

    if let Some(ref err) = app.bench_error {
        lines.push(Line::from(vec![Span::styled(
            format!("   Erro: {err}"),
            Style::default().fg(C_CRIT),
        )]));
        lines.push(Line::from(""));
    }

    lines.push(Line::from(vec![Span::styled(
        "   Pressione Enter para iniciar o teste",
        Style::default().fg(C_GOOD).add_modifier(Modifier::BOLD),
    )]));

    let paragraph = Paragraph::new(lines).block(block);
    frame.render_widget(paragraph, area);
}

fn draw_sequential(frame: &mut Frame, app: &App, area: Rect) {
    let block = styled_block("Teste de Velocidade - Leitura Continua");

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(5),
            Constraint::Min(0),
        ])
        .split(block.inner(area));

    frame.render_widget(block, area);

    // Phase indicator
    let phase = Paragraph::new(Line::from(vec![
        Span::styled(
            " ETAPA 1/2 ",
            Style::default()
                .fg(Color::Black)
                .bg(C_ACCENT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            "Leitura Continua",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " - medindo velocidade do disco...",
            Style::default().fg(C_DIM),
        ),
    ]));
    frame.render_widget(phase, chunks[0]);

    // Progress gauge
    let pct = (app.bench_seq_progress * 100.0) as u16;
    let gauge = Gauge::default()
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(C_DIM))
                .title(Span::styled(" Progresso ", Style::default().fg(C_ACCENT))),
        )
        .gauge_style(Style::default().fg(C_ACCENT).bg(Color::Rgb(20, 25, 35)))
        .percent(pct.min(100))
        .label(format!("{}%", pct.min(100)));
    frame.render_widget(gauge, chunks[1]);

    // Speed display with verdict
    let tp = app.bench_seq_throughput;
    let (tp_color, verdict) = speed_verdict(tp);

    let throughput = Paragraph::new(vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Velocidade: ", Style::default().fg(C_DIM)),
            Span::styled(
                format!("{:.1} MB/s", tp),
                Style::default().fg(tp_color).add_modifier(Modifier::BOLD),
            ),
            Span::styled("  -  ", Style::default().fg(C_DIM)),
            Span::styled(
                verdict,
                Style::default().fg(tp_color).add_modifier(Modifier::BOLD),
            ),
        ]),
    ]);
    frame.render_widget(throughput, chunks[2]);
}

fn draw_random(frame: &mut Frame, app: &App, area: Rect) {
    let block = styled_block("Teste de Velocidade - Leitura Espalhada");

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(5),
            Constraint::Length(4),
            Constraint::Min(0),
        ])
        .split(block.inner(area));

    frame.render_widget(block, area);

    // Phase indicator
    let phase = Paragraph::new(Line::from(vec![
        Span::styled(
            " ETAPA 2/2 ",
            Style::default()
                .fg(Color::Black)
                .bg(C_WARN)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            "Leitura Espalhada",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " - testando acesso a arquivos pequenos...",
            Style::default().fg(C_DIM),
        ),
    ]));
    frame.render_widget(phase, chunks[0]);

    // Progress gauge
    let pct = (app.bench_rand_progress * 100.0) as u16;
    let gauge = Gauge::default()
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(C_DIM))
                .title(Span::styled(" Progresso ", Style::default().fg(C_ACCENT))),
        )
        .gauge_style(Style::default().fg(C_WARN).bg(Color::Rgb(20, 25, 35)))
        .percent(pct.min(100))
        .label(format!("{}%", pct.min(100)));
    frame.render_widget(gauge, chunks[1]);

    // IOPS display with human explanation
    let iops = app.bench_rand_iops;
    let (iops_color, iops_verdict) = iops_verdict(iops);

    let iops_line = Paragraph::new(vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Operacoes por segundo: ", Style::default().fg(C_DIM)),
            Span::styled(
                format!("{:.0}", iops),
                Style::default().fg(iops_color).add_modifier(Modifier::BOLD),
            ),
            Span::styled("  -  ", Style::default().fg(C_DIM)),
            Span::styled(
                iops_verdict,
                Style::default().fg(iops_color).add_modifier(Modifier::BOLD),
            ),
        ]),
    ]);
    frame.render_widget(iops_line, chunks[2]);

    // Sequential result summary (already completed)
    if let Some(ref seq) = app.bench_seq_result {
        let (c, v) = speed_verdict(seq.throughput_mbps);
        let seq_summary = Paragraph::new(Line::from(vec![
            Span::styled("  Leitura continua: ", Style::default().fg(C_DIM)),
            Span::styled(
                format!("{:.1} MB/s", seq.throughput_mbps),
                Style::default().fg(c),
            ),
            Span::styled(format!(" ({v})"), Style::default().fg(C_DIM)),
        ]));
        frame.render_widget(seq_summary, chunks[3]);
    }
}

fn draw_done(frame: &mut Frame, app: &App, area: Rect) {
    let outer = styled_block("Teste de Velocidade - Resultados");

    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Verdict banner
            Constraint::Min(8),    // Results
        ])
        .split(inner);

    // Top verdict banner
    draw_overall_verdict(frame, app, rows[0]);

    // Bottom: two columns
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(rows[1]);

    draw_seq_results(frame, app, cols[0]);
    draw_rand_results(frame, app, cols[1]);
}

fn draw_overall_verdict(frame: &mut Frame, app: &App, area: Rect) {
    let seq_ok = app
        .bench_seq_result
        .as_ref()
        .map(|r| r.throughput_mbps > 80.0)
        .unwrap_or(false);
    let rand_ok = app
        .bench_rand_result
        .as_ref()
        .map(|r| r.iops > 100.0)
        .unwrap_or(false);

    let (verdict, color, explanation) = if seq_ok && rand_ok {
        (
            "DISCO RAPIDO",
            C_GOOD,
            "O disco esta funcionando bem para todas as tarefas.",
        )
    } else if seq_ok {
        (
            "DISCO OK",
            C_WARN,
            "Bom para arquivos grandes, mas lento para muitos arquivos pequenos.",
        )
    } else if rand_ok {
        ("DISCO LENTO", C_WARN, "Lento para copiar arquivos grandes.")
    } else {
        (
            "DISCO MUITO LENTO",
            C_CRIT,
            "Desempenho abaixo do esperado. Pode estar com problemas.",
        )
    };

    let lines = vec![Line::from(vec![
        Span::styled(
            format!("  {} ", verdict),
            Style::default()
                .fg(Color::Black)
                .bg(color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(explanation, Style::default().fg(Color::White)),
    ])];

    let p = Paragraph::new(lines);
    frame.render_widget(p, area);
}

fn draw_seq_results(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(C_DIM))
        .title(Span::styled(
            " Leitura Continua ",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        ));

    if let Some(ref res) = app.bench_seq_result {
        let (tp_color, verdict) = speed_verdict(res.throughput_mbps);

        let lines = vec![
            Line::from(""),
            Line::from(vec![
                Span::styled("  ", Style::default()),
                Span::styled(
                    format!("{:.1} MB/s", res.throughput_mbps),
                    Style::default().fg(tp_color).add_modifier(Modifier::BOLD),
                ),
                Span::styled("  ", Style::default()),
                Span::styled(
                    verdict,
                    Style::default().fg(tp_color).add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("  Dados lidos:  ", Style::default().fg(C_DIM)),
                Span::styled(
                    format_bytes(res.total_read),
                    Style::default().fg(Color::White),
                ),
            ]),
            Line::from(vec![
                Span::styled("  Duracao:      ", Style::default().fg(C_DIM)),
                Span::styled(
                    format!("{:.1}s", res.elapsed.as_secs_f64()),
                    Style::default().fg(Color::White),
                ),
            ]),
            Line::from(""),
            Line::from(vec![Span::styled(
                "  Mede a velocidade ao copiar arquivos",
                Style::default().fg(C_DIM),
            )]),
            Line::from(vec![Span::styled(
                "  grandes (filmes, backups, etc).",
                Style::default().fg(C_DIM),
            )]),
        ];

        let paragraph = Paragraph::new(lines).block(block);
        frame.render_widget(paragraph, area);
    } else {
        let paragraph = Paragraph::new(Line::from(vec![Span::styled(
            "  Sem dados",
            Style::default().fg(C_DIM),
        )]))
        .block(block);
        frame.render_widget(paragraph, area);
    }
}

fn draw_rand_results(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(C_DIM))
        .title(Span::styled(
            " Leitura Espalhada ",
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        ));

    if let Some(ref res) = app.bench_rand_result {
        let (iops_color, iops_v) = iops_verdict(res.iops);

        let lines = vec![
            Line::from(""),
            Line::from(vec![
                Span::styled("  ", Style::default()),
                Span::styled(
                    format!("{:.0} operacoes/s", res.iops),
                    Style::default().fg(iops_color).add_modifier(Modifier::BOLD),
                ),
                Span::styled("  ", Style::default()),
                Span::styled(
                    iops_v,
                    Style::default().fg(iops_color).add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("  Total de acessos: ", Style::default().fg(C_DIM)),
                Span::styled(
                    format!("{}", res.total_ops),
                    Style::default().fg(Color::White),
                ),
            ]),
            Line::from(vec![
                Span::styled("  Duracao:          ", Style::default().fg(C_DIM)),
                Span::styled(
                    format!("{:.1}s", res.elapsed.as_secs_f64()),
                    Style::default().fg(Color::White),
                ),
            ]),
            Line::from(""),
            Line::from(vec![Span::styled(
                "  Tempo de Resposta",
                Style::default()
                    .fg(C_ACCENT)
                    .add_modifier(Modifier::UNDERLINED),
            )]),
            Line::from(vec![
                Span::styled("  Media:           ", Style::default().fg(C_DIM)),
                Span::styled(
                    format_latency(res.latency_avg_us),
                    Style::default().fg(Color::White),
                ),
            ]),
            Line::from(vec![
                Span::styled("  Metade dos acessos: ", Style::default().fg(C_DIM)),
                Span::styled(
                    format_latency(res.latency_p50_us),
                    Style::default().fg(C_GOOD),
                ),
                Span::styled(
                    latency_verdict(res.latency_p50_us),
                    Style::default().fg(latency_color(res.latency_p50_us)),
                ),
            ]),
            Line::from(vec![
                Span::styled("  95% dos acessos:    ", Style::default().fg(C_DIM)),
                Span::styled(
                    format_latency(res.latency_p95_us),
                    Style::default().fg(C_WARN),
                ),
                Span::styled(
                    latency_verdict(res.latency_p95_us),
                    Style::default().fg(latency_color(res.latency_p95_us)),
                ),
            ]),
            Line::from(vec![
                Span::styled("  99% dos acessos:    ", Style::default().fg(C_DIM)),
                Span::styled(
                    format_latency(res.latency_p99_us),
                    Style::default().fg(C_CRIT),
                ),
                Span::styled(
                    latency_verdict(res.latency_p99_us),
                    Style::default().fg(latency_color(res.latency_p99_us)),
                ),
            ]),
            Line::from(""),
            Line::from(vec![Span::styled(
                "  Mede agilidade ao abrir muitos",
                Style::default().fg(C_DIM),
            )]),
            Line::from(vec![Span::styled(
                "  arquivos pequenos de uma vez.",
                Style::default().fg(C_DIM),
            )]),
        ];

        let paragraph = Paragraph::new(lines).block(block);
        frame.render_widget(paragraph, area);
    } else {
        let paragraph = Paragraph::new(Line::from(vec![Span::styled(
            "  Sem dados",
            Style::default().fg(C_DIM),
        )]))
        .block(block);
        frame.render_widget(paragraph, area);
    }
}

/// Verdito de velocidade sequencial para HDD
fn speed_verdict(mbps: f64) -> (Color, &'static str) {
    if mbps > 150.0 {
        (C_GOOD, "Excelente")
    } else if mbps > 100.0 {
        (C_GOOD, "Bom")
    } else if mbps > 50.0 {
        (C_WARN, "Regular")
    } else if mbps > 20.0 {
        (C_WARN, "Lento")
    } else {
        (C_CRIT, "Muito Lento")
    }
}

/// Verdito de IOPS para HDD
fn iops_verdict(iops: f64) -> (Color, &'static str) {
    if iops > 500.0 {
        (C_GOOD, "Excelente")
    } else if iops > 150.0 {
        (C_GOOD, "Bom")
    } else if iops > 50.0 {
        (C_WARN, "Regular")
    } else {
        (C_CRIT, "Lento")
    }
}

fn latency_verdict(us: f64) -> &'static str {
    if us < 1000.0 {
        " (rapido)"
    } else if us < 10000.0 {
        " (ok)"
    } else {
        " (lento)"
    }
}

fn latency_color(us: f64) -> Color {
    if us < 1000.0 {
        C_GOOD
    } else if us < 10000.0 {
        C_WARN
    } else {
        C_CRIT
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.2} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

fn format_latency(us: f64) -> String {
    if us >= 1000.0 {
        format!("{:.2} ms", us / 1000.0)
    } else {
        format!("{:.0} us", us)
    }
}
