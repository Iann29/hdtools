use crate::smart::types::{AttributeStatus, HealthStatus};
use crate::tui::app::App;
use crate::tui::views::{styled_block, C_ACCENT, C_CRIT, C_DIM, C_GOOD, C_WARN};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Cell, Gauge, Paragraph, Row, Table};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    // Loading state
    if app.smart_loading {
        let msg = Paragraph::new("Carregando dados de saude do disco...")
            .alignment(Alignment::Center)
            .style(Style::default().fg(C_DIM))
            .block(styled_block("Saude do Disco"));
        frame.render_widget(msg, area);
        return;
    }

    // Error state
    if let Some(ref err) = app.smart_error {
        let msg = Paragraph::new(err.as_str())
            .alignment(Alignment::Center)
            .style(Style::default().fg(C_CRIT))
            .block(styled_block("Saude do Disco - Erro"));
        frame.render_widget(msg, area);
        return;
    }

    // No data state
    let data = match &app.smart_data {
        Some(d) => d,
        None => {
            let msg = Paragraph::new("Pressione 'r' para verificar a saude do disco")
                .alignment(Alignment::Center)
                .style(Style::default().fg(C_DIM))
                .block(styled_block("Saude do Disco"));
            frame.render_widget(msg, area);
            return;
        }
    };

    // Main layout: top (info + gauge, 10 lines) | bottom (attribute table)
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(10), Constraint::Min(6)])
        .split(area);

    // Top: gauge (30%) | info (70%)
    let top_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(chunks[0]);

    // --- Health Gauge ---
    let score = data.health_score as f64 / 100.0;
    let (gauge_color, health_label, health_tip) = match data.health {
        HealthStatus::Good => (C_GOOD, "Saudavel", "Disco em bom estado!"),
        HealthStatus::Warning => (C_WARN, "Atencao", "Alguns indicadores merecem atencao."),
        HealthStatus::Critical => (C_CRIT, "Critico", "Disco com problemas! Faca backup agora."),
        HealthStatus::Unknown => (Color::Gray, "Desconhecido", "Nao foi possivel avaliar."),
    };

    let gauge = Gauge::default()
        .block(styled_block("Nota de Saude"))
        .gauge_style(
            Style::default()
                .fg(gauge_color)
                .add_modifier(Modifier::BOLD),
        )
        .ratio(score.clamp(0.0, 1.0))
        .label(format!("{}% - {}", data.health_score, health_label));
    frame.render_widget(gauge, top_chunks[0]);

    // --- Device Info ---
    let status_str = if data.smart_status_passed {
        Span::styled(
            "Aprovado",
            Style::default().fg(C_GOOD).add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            "Reprovado - RISCO DE FALHA",
            Style::default().fg(C_CRIT).add_modifier(Modifier::BOLD),
        )
    };

    let temp_str = data
        .temperature
        .map(|t| format!("{}C", t))
        .unwrap_or_else(|| "N/A".to_string());

    let poh_str = data
        .power_on_hours
        .map(|h| {
            if h > 8760 {
                format!("{:.1} anos ({}h)", h as f64 / 8760.0, h)
            } else if h > 24 {
                format!("{:.0} dias ({}h)", h as f64 / 24.0, h)
            } else {
                format!("{}h", h)
            }
        })
        .unwrap_or_else(|| "N/A".to_string());

    let pcc_str = data
        .power_cycle_count
        .map(|c| format!("{} vezes", c))
        .unwrap_or_else(|| "N/A".to_string());

    let info_lines = vec![
        Line::from(vec![
            Span::styled("Modelo:       ", Style::default().fg(C_DIM)),
            Span::styled(&data.device_model, Style::default().fg(C_ACCENT)),
        ]),
        Line::from(vec![
            Span::styled("Serial:       ", Style::default().fg(C_DIM)),
            Span::raw(&data.serial_number),
        ]),
        Line::from(vec![
            Span::styled("Autodiagnostico: ", Style::default().fg(C_DIM)),
            status_str,
        ]),
        Line::from(vec![
            Span::styled("Temperatura:  ", Style::default().fg(C_DIM)),
            Span::raw(&temp_str),
        ]),
        Line::from(vec![
            Span::styled("Tempo de uso: ", Style::default().fg(C_DIM)),
            Span::raw(&poh_str),
        ]),
        Line::from(vec![
            Span::styled("Vezes ligado: ", Style::default().fg(C_DIM)),
            Span::raw(&pcc_str),
        ]),
        Line::from(""),
        Line::from(vec![Span::styled(
            health_tip,
            Style::default().fg(gauge_color),
        )]),
    ];

    let info = Paragraph::new(info_lines).block(styled_block("Informacoes"));
    frame.render_widget(info, top_chunks[1]);

    // --- Attribute Table ---
    let header = Row::new(vec![
        Cell::from("ID").style(Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD)),
        Cell::from("Indicador").style(Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD)),
        Cell::from("Atual").style(Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD)),
        Cell::from("Pior").style(Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD)),
        Cell::from("Limite").style(Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD)),
        Cell::from("Valor Real").style(Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD)),
        Cell::from("Estado").style(Style::default().fg(C_ACCENT).add_modifier(Modifier::BOLD)),
    ])
    .height(1);

    let rows: Vec<Row> = data
        .attributes
        .iter()
        .skip(app.smart_scroll)
        .map(|attr| {
            let (status_style, status_label) = match attr.status {
                AttributeStatus::Ok => (Style::default().fg(C_GOOD), "OK"),
                AttributeStatus::Warning => (Style::default().fg(C_WARN), "Atencao"),
                AttributeStatus::Critical => (
                    Style::default().fg(C_CRIT).add_modifier(Modifier::BOLD),
                    "Critico",
                ),
                AttributeStatus::PreFail => (
                    Style::default().fg(C_CRIT).add_modifier(Modifier::BOLD),
                    "Pre-falha",
                ),
            };

            let friendly_name = friendly_attr_name(&attr.name);

            Row::new(vec![
                Cell::from(format!("{}", attr.id)),
                Cell::from(friendly_name),
                Cell::from(format!("{}", attr.value)),
                Cell::from(format!("{}", attr.worst)),
                Cell::from(format!("{}", attr.threshold)),
                Cell::from(format!("{}", attr.raw_value)),
                Cell::from(status_label).style(status_style),
            ])
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Length(4),
            Constraint::Min(26),
            Constraint::Length(6),
            Constraint::Length(5),
            Constraint::Length(6),
            Constraint::Length(12),
            Constraint::Length(10),
        ],
    )
    .header(header)
    .block(styled_block("Indicadores de Saude (SMART)"))
    .row_highlight_style(Style::default().add_modifier(Modifier::BOLD));

    frame.render_widget(table, chunks[1]);
}

/// Traduz nomes técnicos SMART para português amigável
fn friendly_attr_name(name: &str) -> String {
    match name {
        "Raw_Read_Error_Rate" => "Erros de Leitura".into(),
        "Spin_Up_Time" => "Tempo p/ Ligar Motor".into(),
        "Start_Stop_Count" => "Vezes Ligado/Desligado".into(),
        "Reallocated_Sector_Ct" => "Setores Realocados".into(),
        "Seek_Error_Rate" => "Erros de Busca".into(),
        "Power_On_Hours" => "Horas de Uso".into(),
        "Spin_Retry_Count" => "Falhas ao Ligar Motor".into(),
        "Power_Cycle_Count" => "Ciclos de Energia".into(),
        "End-to-End_Error" => "Erros Internos".into(),
        "Reported_Uncorrect" => "Erros Nao Corrigidos".into(),
        "Command_Timeout" => "Comandos Travados".into(),
        "High_Fly_Writes" => "Escritas Instáveis".into(),
        "Airflow_Temperature_Cel" => "Temperatura (Fluxo Ar)".into(),
        "Temperature_Celsius" => "Temperatura".into(),
        "Hardware_ECC_Recovered" => "Erros Corrigidos".into(),
        "Current_Pending_Sector" => "Setores Pendentes".into(),
        "Offline_Uncorrectable" => "Setores Irrecuperaveis".into(),
        "UDMA_CRC_Error_Count" => "Erros de Conexao".into(),
        "Multi_Zone_Error_Rate" => "Erros Multi-Zona".into(),
        "Load_Cycle_Count" => "Ciclos da Cabeca".into(),
        "Reallocated_Event_Count" => "Realocacoes Feitas".into(),
        "Total_LBAs_Written" => "Total Escrito".into(),
        "Total_LBAs_Read" => "Total Lido".into(),
        _ => name.replace('_', " "),
    }
}
