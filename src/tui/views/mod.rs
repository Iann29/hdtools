pub mod bench;
pub mod dashboard;
pub mod format;
pub mod logs;
pub mod media;
pub mod repair;
pub mod report;
pub mod scan;
pub mod smart;
pub mod temp;

use crate::tui::app::{App, Tab};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Tabs};
use ratatui::Frame;

/// Cores do tema
pub const C_ACCENT: Color = Color::Cyan;
pub const C_GOOD: Color = Color::Green;
pub const C_WARN: Color = Color::Yellow;
pub const C_CRIT: Color = Color::Red;
pub const C_DIM: Color = Color::DarkGray;
pub const C_BG_SELECT: Color = Color::Rgb(30, 40, 60);

pub fn draw_app(frame: &mut Frame, app: &App) {
    let size = frame.area();

    // Layout: Header(3) | Content(flex) | Footer(3)
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(size);

    draw_header(frame, app, chunks[0]);
    draw_content(frame, app, chunks[1]);
    draw_footer(frame, app, chunks[2]);
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let titles: Vec<Line> = Tab::ALL
        .iter()
        .enumerate()
        .map(|(i, tab)| {
            let num = format!(" {} ", i + 1);
            let label = format!("{} ", tab.label());
            if *tab == app.tab {
                Line::from(vec![
                    Span::styled(
                        num,
                        Style::default()
                            .fg(Color::Black)
                            .bg(C_ACCENT)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        label,
                        Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
                    ),
                ])
            } else {
                Line::from(vec![
                    Span::styled(num, Style::default().fg(C_DIM)),
                    Span::styled(label, Style::default().fg(Color::White)),
                ])
            }
        })
        .collect();

    let device_info = if let Some(dev) = app.selected_device() {
        let alias = dev.alias.as_deref().unwrap_or(&dev.name);
        format!(" {} ({}) ", alias.to_uppercase(), dev.model.trim())
    } else {
        " Nenhum disco ".to_string()
    };

    let tabs = Tabs::new(titles)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(C_DIM))
                .title(Span::styled(
                    " hdtools ",
                    Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
                ))
                .title_alignment(ratatui::layout::Alignment::Left)
                .title_bottom(Line::from(vec![]).right_aligned()),
        )
        .divider(Span::styled("│", Style::default().fg(C_DIM)))
        .select(app.tab.index());

    frame.render_widget(tabs, area);

    // Device info no canto direito do header
    let info_width = device_info.len() as u16 + 1;
    if area.width > info_width + 20 {
        let info_area = Rect::new(area.x + area.width - info_width - 1, area.y, info_width, 1);
        let info = Paragraph::new(Span::styled(
            device_info,
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::DIM),
        ));
        frame.render_widget(info, info_area);
    }
}

fn draw_content(frame: &mut Frame, app: &App, area: Rect) {
    match app.tab {
        Tab::Dashboard => dashboard::draw(frame, app, area),
        Tab::Smart => smart::draw(frame, app, area),
        Tab::Scan => scan::draw(frame, app, area),
        Tab::Bench => bench::draw(frame, app, area),
        Tab::Temp => temp::draw(frame, app, area),
        Tab::Report => report::draw(frame, app, area),
        Tab::Media => media::draw(frame, app, area),
        Tab::Repair => repair::draw(frame, app, area),
        Tab::Format => format::draw(frame, app, area),
        Tab::Logs => logs::draw(frame, app, area),
    }
}

fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    let common_keys = vec![
        Span::styled(
            " ←→ ",
            Style::default().fg(Color::Black).bg(Color::DarkGray),
        ),
        Span::raw(" Tab  "),
        Span::styled(
            " ↑↓ ",
            Style::default().fg(Color::Black).bg(Color::DarkGray),
        ),
        Span::raw(" Selecionar  "),
    ];

    let tab_keys: Vec<Span> = match app.tab {
        Tab::Dashboard => vec![
            Span::styled(" r ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
            Span::raw(" Atualizar  "),
        ],
        Tab::Smart => vec![
            Span::styled(" r ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
            Span::raw(" Atualizar  "),
        ],
        Tab::Scan => vec![
            Span::styled(
                " Enter ",
                Style::default().fg(Color::Black).bg(Color::DarkGray),
            ),
            Span::raw(" Iniciar Verificacao  "),
        ],
        Tab::Bench => vec![
            Span::styled(
                " Enter ",
                Style::default().fg(Color::Black).bg(Color::DarkGray),
            ),
            Span::raw(" Iniciar Teste  "),
        ],
        Tab::Temp => vec![],
        Tab::Report => vec![
            Span::styled(
                " Enter ",
                Style::default().fg(Color::Black).bg(Color::DarkGray),
            ),
            Span::raw(" Gerar Relatorio  "),
        ],
        Tab::Media => {
            use crate::tui::app::MediaPhase;
            match app.media_phase {
                MediaPhase::Idle => vec![
                    Span::styled(
                        " Enter ",
                        Style::default().fg(Color::Black).bg(Color::DarkGray),
                    ),
                    Span::raw(" Escanear  "),
                    Span::styled(" d ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
                    Span::raw(" Incluir Docs  "),
                ],
                MediaPhase::Scanning => vec![],
                MediaPhase::ScanDone => vec![
                    Span::styled(
                        " Enter ",
                        Style::default().fg(Color::Black).bg(Color::DarkGray),
                    ),
                    Span::raw(" Copiar  "),
                    Span::styled(
                        " Tab ",
                        Style::default().fg(Color::Black).bg(Color::DarkGray),
                    ),
                    Span::raw(" Categoria  "),
                    Span::styled(" o ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
                    Span::raw(" Abrir Pasta  "),
                    Span::styled(" g ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
                    Span::raw(" Galeria  "),
                ],
                MediaPhase::Copying => vec![],
                MediaPhase::CopyDone => vec![
                    Span::styled(" o ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
                    Span::raw(" Abrir Pasta  "),
                    Span::styled(" g ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
                    Span::raw(" Galeria  "),
                    Span::styled(" r ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
                    Span::raw(" Novo Scan  "),
                ],
            }
        }
        Tab::Logs => vec![
            Span::styled(" c ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
            Span::raw(" Copiar Logs  "),
            Span::styled(" x ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
            Span::raw(" Limpar  "),
        ],
        Tab::Format => {
            use crate::tui::app::FormatPhase;
            match app.format_phase {
                FormatPhase::Idle => vec![
                    Span::styled(
                        " Enter ",
                        Style::default().fg(Color::Black).bg(Color::DarkGray),
                    ),
                    Span::raw(" Formatar  "),
                    Span::styled(" c ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
                    Span::raw(" Copiar Arquivos  "),
                ],
                FormatPhase::SelectFs => vec![
                    Span::styled(
                        " Enter ",
                        Style::default().fg(Color::Black).bg(Color::DarkGray),
                    ),
                    Span::raw(" Confirmar  "),
                    Span::styled(
                        " Esc ",
                        Style::default().fg(Color::Black).bg(Color::DarkGray),
                    ),
                    Span::raw(" Voltar  "),
                ],
                FormatPhase::Confirm => vec![
                    Span::styled(
                        " Esc ",
                        Style::default().fg(Color::Black).bg(Color::DarkGray),
                    ),
                    Span::raw(" Cancelar  "),
                ],
                FormatPhase::Formatting => vec![],
                FormatPhase::FormatDone => vec![
                    Span::styled(" c ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
                    Span::raw(" Copiar  "),
                    Span::styled(" r ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
                    Span::raw(" Voltar  "),
                ],
                FormatPhase::SelectSource => {
                    let mut keys = vec![
                        Span::styled(
                            " Enter ",
                            Style::default().fg(Color::Black).bg(Color::DarkGray),
                        ),
                        Span::raw(" Adicionar  "),
                    ];
                    if !app.format_sources.is_empty() {
                        keys.extend(vec![
                            Span::styled(
                                " Enter(vazio) ",
                                Style::default().fg(Color::Black).bg(Color::DarkGray),
                            ),
                            Span::raw(" Copiar  "),
                            Span::styled(
                                " Del ",
                                Style::default().fg(Color::Black).bg(Color::DarkGray),
                            ),
                            Span::raw(" Remover  "),
                        ]);
                    }
                    keys.extend(vec![
                        Span::styled(
                            " Esc ",
                            Style::default().fg(Color::Black).bg(Color::DarkGray),
                        ),
                        Span::raw(" Cancelar  "),
                    ]);
                    keys
                }
                FormatPhase::Copying => vec![],
                FormatPhase::CopyDone => vec![
                    Span::styled(" o ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
                    Span::raw(" Abrir  "),
                    Span::styled(" r ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
                    Span::raw(" Voltar  "),
                ],
            }
        }
        Tab::Repair => {
            use crate::tui::app::RepairPhase;
            match app.repair_phase {
                RepairPhase::Idle => vec![
                    Span::styled(
                        " Enter ",
                        Style::default().fg(Color::Black).bg(Color::DarkGray),
                    ),
                    Span::raw(" Diagnosticar  "),
                ],
                RepairPhase::Unmounting | RepairPhase::Diagnosing | RepairPhase::Repairing => {
                    vec![]
                }
                RepairPhase::DiagDone => {
                    if app.repair_confirm_visible {
                        vec![
                            Span::styled(
                                " s ",
                                Style::default().fg(Color::Black).bg(Color::DarkGray),
                            ),
                            Span::raw(" Reparar  "),
                            Span::styled(
                                " n ",
                                Style::default().fg(Color::Black).bg(Color::DarkGray),
                            ),
                            Span::raw(" Cancelar  "),
                        ]
                    } else {
                        vec![
                            Span::styled(
                                " r ",
                                Style::default().fg(Color::Black).bg(Color::DarkGray),
                            ),
                            Span::raw(" Voltar  "),
                        ]
                    }
                }
                RepairPhase::RepairDone => vec![
                    Span::styled(" r ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
                    Span::raw(" Voltar  "),
                ],
            }
        }
    };

    // Bloqueia 'q' durante operacoes ativas
    let blocking_operation = app.media_phase == crate::tui::app::MediaPhase::Copying
        || matches!(
            app.format_phase,
            crate::tui::app::FormatPhase::Formatting | crate::tui::app::FormatPhase::Copying
        );
    let quit_key = if blocking_operation {
        vec![
            Span::styled(" Ctrl+C ", Style::default().fg(Color::Black).bg(Color::Red)),
            Span::styled(" Forcar Saida ", Style::default().fg(C_CRIT)),
        ]
    } else {
        vec![
            Span::styled(" q ", Style::default().fg(Color::Black).bg(Color::DarkGray)),
            Span::raw(" Sair "),
        ]
    };

    let mut spans = common_keys;
    spans.extend(tab_keys);
    spans.extend(quit_key);

    // Status à direita
    let status = Line::from(vec![Span::styled(&app.status, Style::default().fg(C_DIM))]);

    let footer_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(65), Constraint::Percentage(35)])
        .split(area);

    let keys = Paragraph::new(Line::from(spans)).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(C_DIM)),
    );
    let status_widget = Paragraph::new(status)
        .alignment(ratatui::layout::Alignment::Right)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(C_DIM)),
        );

    frame.render_widget(keys, footer_chunks[0]);
    frame.render_widget(status_widget, footer_chunks[1]);
}

/// Helper: cria bloco com título estilizado
pub fn styled_block(title: &str) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(C_DIM))
        .title(Span::styled(
            format!(" {title} "),
            Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD),
        ))
}
