use crate::tui::app::App;
use crate::tui::views::{styled_block, C_ACCENT, C_BG_SELECT, C_CRIT, C_DIM, C_GOOD};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    if app.devices.is_empty() {
        draw_empty(frame, area);
        return;
    }

    // Layout horizontal: lista (40%) | detalhes (60%)
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(area);

    draw_device_list(frame, app, chunks[0]);
    draw_device_details(frame, app, chunks[1]);
}

fn draw_empty(frame: &mut Frame, area: Rect) {
    let block = styled_block("Dashboard");
    let text = vec![
        Line::from(""),
        Line::from(""),
        Line::from(Span::styled(
            "  Nenhum disco externo detectado",
            Style::default().fg(C_CRIT).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  Conecte um disco USB/externo e pressione 'r' para recarregar.",
            Style::default().fg(C_DIM),
        )),
    ];
    let paragraph = Paragraph::new(text).block(block);
    frame.render_widget(paragraph, area);
}

fn draw_device_list(frame: &mut Frame, app: &App, area: Rect) {
    let block = styled_block("Discos Externos");

    let items: Vec<ListItem> = app
        .devices
        .iter()
        .enumerate()
        .map(|(i, dev)| {
            let alias = dev.alias.as_deref().unwrap_or(&dev.name);
            let is_selected = i == app.selected_device;

            let marker = if is_selected { ">" } else { " " };
            let type_icon = if dev.rotational { "HDD" } else { "SSD" };

            let line1 = Line::from(vec![
                Span::styled(
                    format!(" {marker} "),
                    Style::default().fg(if is_selected { C_ACCENT } else { C_DIM }),
                ),
                Span::styled(
                    alias.to_uppercase(),
                    Style::default()
                        .fg(if is_selected { C_ACCENT } else { Color::White })
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!("  [{type_icon}]"), Style::default().fg(C_DIM)),
            ]);

            let line2 = Line::from(vec![
                Span::raw("     "),
                Span::styled(
                    dev.model.trim().to_string(),
                    Style::default().fg(Color::Gray),
                ),
            ]);

            let line3 = Line::from(vec![
                Span::raw("     "),
                Span::styled(dev.size.to_string(), Style::default().fg(C_GOOD)),
                Span::styled("  ", Style::default()),
                Span::styled(dev.transport.to_uppercase(), Style::default().fg(C_DIM)),
            ]);

            let style = if is_selected {
                Style::default().bg(C_BG_SELECT)
            } else {
                Style::default()
            };

            ListItem::new(vec![line1, line2, line3, Line::from("")]).style(style)
        })
        .collect();

    let list = List::new(items).block(block);
    frame.render_widget(list, area);
}

fn draw_device_details(frame: &mut Frame, app: &App, area: Rect) {
    let block = styled_block("Detalhes");

    let dev = match app.selected_device() {
        Some(d) => d,
        None => {
            let p = Paragraph::new("Nenhum disco selecionado").block(block);
            frame.render_widget(p, area);
            return;
        }
    };

    // Layout vertical: info | partitions
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let detail_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(12), Constraint::Min(4)])
        .split(inner);

    // --- Device info ---
    let alias = dev.alias.as_deref().unwrap_or(&dev.name);
    let type_label = if dev.rotational {
        "HDD (rotacional)"
    } else {
        "SSD (flash)"
    };
    let size_str = dev.size.to_string();
    let transport_str = dev.transport.to_uppercase();
    let logical_bs = format!("{} bytes", dev.logical_block_size);
    let physical_bs = format!("{} bytes", dev.physical_block_size);

    let info_lines = vec![
        Line::from(vec![
            Span::styled(
                format!(" {} ", alias.to_uppercase()),
                Style::default()
                    .fg(Color::Black)
                    .bg(C_ACCENT)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(
                dev.model.trim(),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        detail_line("Dispositivo", &dev.path),
        detail_line("Nome", &dev.name),
        detail_line("Tipo", type_label),
        detail_line("Tamanho", &size_str),
        detail_line("Serial", &dev.serial),
        detail_line("Firmware", &dev.firmware),
        detail_line("Transporte", &transport_str),
        detail_line("Bloco logico", &logical_bs),
        detail_line("Bloco fisico", &physical_bs),
    ];

    let info_paragraph = Paragraph::new(info_lines);
    frame.render_widget(info_paragraph, detail_chunks[0]);

    // --- Partitions ---
    draw_partitions(frame, dev, detail_chunks[1]);
}

fn draw_partitions(frame: &mut Frame, dev: &crate::device::types::DiskDevice, area: Rect) {
    let part_block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(C_DIM))
        .title(Span::styled(
            format!(" Particoes ({}) ", dev.partitions.len()),
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        ));

    if dev.partitions.is_empty() {
        let text = vec![
            Line::from(""),
            Line::from(Span::styled(
                "  Nenhuma particao encontrada",
                Style::default().fg(C_DIM),
            )),
        ];
        let p = Paragraph::new(text).block(part_block);
        frame.render_widget(p, area);
        return;
    }

    let inner = part_block.inner(area);
    frame.render_widget(part_block, area);

    // Header
    let header = Line::from(vec![Span::styled(
        format!(
            "  {:<14} {:<10} {:<10} {}",
            "NOME", "TAMANHO", "TIPO", "MONTAGEM"
        ),
        Style::default().fg(C_DIM).add_modifier(Modifier::BOLD),
    )]);

    let mut lines = vec![header, Line::from("")];

    for part in &dev.partitions {
        let fstype = part.fstype.as_deref().unwrap_or("-");
        let mount = part.mountpoint.as_deref().unwrap_or("-");

        let mount_color = if mount == "-" { C_DIM } else { C_GOOD };

        lines.push(Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                format!("{:<14} ", part.name),
                Style::default().fg(Color::White),
            ),
            Span::styled(
                format!("{:<10} ", part.size.to_string()),
                Style::default().fg(C_ACCENT),
            ),
            Span::styled(format!("{:<10} ", fstype), Style::default().fg(Color::Gray)),
            Span::styled(mount.to_string(), Style::default().fg(mount_color)),
        ]));
    }

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

fn detail_line<'a>(label: &'a str, value: &'a str) -> Line<'a> {
    Line::from(vec![
        Span::styled(format!("  {:<14} ", label), Style::default().fg(C_DIM)),
        Span::styled(value, Style::default().fg(Color::White)),
    ])
}
