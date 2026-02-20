use crate::tui::app::App;
use crate::tui::views::{styled_block, C_CRIT, C_DIM, C_GOOD, C_WARN};
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    if app.log_entries.is_empty() {
        let msg = Paragraph::new(
            "Nenhum log registrado ainda.\nExecute operacoes nas outras abas para gerar logs.",
        )
        .alignment(Alignment::Center)
        .style(Style::default().fg(C_DIM))
        .block(styled_block("Logs"));
        frame.render_widget(msg, area);
        return;
    }

    let max_lines = area.height.saturating_sub(3) as usize;
    let total = app.log_entries.len();
    let scroll = app.logs_scroll.min(total.saturating_sub(max_lines));

    let mut lines: Vec<Line> = app
        .log_entries
        .iter()
        .skip(scroll)
        .take(max_lines)
        .map(|entry| {
            let style = if entry.contains("ERRO")
                || entry.contains("FATAL")
                || entry.contains("FALHA")
                || entry.contains("falha")
                || entry.contains("Falha")
            {
                Style::default().fg(C_CRIT)
            } else if entry.contains("PULADO")
                || entry.contains("Pulado")
                || entry.contains("pulada")
                || entry.contains("pulado")
                || entry.contains("WARN")
                || entry.contains("Aviso")
            {
                Style::default().fg(C_WARN)
            } else if entry.contains("[OK]")
                || entry.contains("sucesso")
                || entry.contains("concluida")
                || entry.contains("Concluido")
                || entry.contains("Montad")
            {
                Style::default().fg(C_GOOD)
            } else if entry.contains("Iniciando") || entry.contains("Disco:") {
                Style::default().fg(Color::Cyan)
            } else if entry.contains(">") {
                Style::default().fg(C_DIM)
            } else {
                Style::default().fg(Color::White)
            };
            Line::from(Span::styled(entry.as_str(), style))
        })
        .collect();

    // Indicador de copiado
    if app.logs_copied {
        lines.push(Line::from(Span::styled(
            "Logs copiados para o clipboard!",
            Style::default().fg(C_GOOD).add_modifier(Modifier::BOLD),
        )));
    }

    let title = format!("Logs ({} entradas)", total);
    let paragraph = Paragraph::new(lines).block(styled_block(&title));
    frame.render_widget(paragraph, area);
}

/// Formata logs para enviar a um LLM
pub fn format_logs_for_llm(app: &App) -> String {
    let mut out = String::new();

    out.push_str("# hdtools - Log de Diagnostico\n\n");

    // Info do dispositivo
    if let Some(dev) = app.selected_device() {
        out.push_str("## Dispositivo\n");
        out.push_str(&format!("- Nome: {}\n", dev.name));
        out.push_str(&format!("- Modelo: {}\n", dev.model.trim()));
        out.push_str(&format!("- Serial: {}\n", dev.serial));
        out.push_str(&format!("- Tamanho: {}\n", dev.size));
        out.push_str(&format!("- Transporte: {}\n", dev.transport));
        out.push_str(&format!("- Rotacional: {}\n", dev.rotational));
        out.push_str("\n### Particoes\n");
        for p in &dev.partitions {
            out.push_str(&format!(
                "- {} | {} | fstype={} | mount={}\n",
                p.name,
                p.size,
                p.fstype.as_deref().unwrap_or("?"),
                p.mountpoint.as_deref().unwrap_or("nao montada"),
            ));
        }
        out.push('\n');
    }

    // Info do sistema
    out.push_str("## Sistema\n");
    if let Ok(uname) = std::process::Command::new("uname").arg("-r").output() {
        let kernel = String::from_utf8_lossy(&uname.stdout).trim().to_string();
        out.push_str(&format!("- Kernel: {}\n", kernel));
    }
    // Verificar ferramentas disponíveis
    for tool in &[
        "ntfsfix",
        "e2fsck",
        "fsck.vfat",
        "xfs_repair",
        "btrfs",
        "pkexec",
        "udisksctl",
    ] {
        let available = std::process::Command::new("which")
            .arg(tool)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        out.push_str(&format!(
            "- {}: {}\n",
            tool,
            if available {
                "instalado"
            } else {
                "NAO INSTALADO"
            }
        ));
    }

    // dmesg relevante
    if let Ok(dmesg) = std::process::Command::new("sudo")
        .args(["dmesg", "--time-format=reltime"])
        .output()
    {
        let text = String::from_utf8_lossy(&dmesg.stdout);
        let relevant: Vec<&str> = text
            .lines()
            .filter(|l| {
                let lower = l.to_lowercase();
                lower.contains("ntfs")
                    || lower.contains("sda")
                    || lower.contains("dirty")
                    || lower.contains("mount")
                    || lower.contains("error")
            })
            .collect();
        if !relevant.is_empty() {
            out.push_str("\n## dmesg (relevante)\n```\n");
            for line in relevant.iter().rev().take(30).rev() {
                out.push_str(line);
                out.push('\n');
            }
            out.push_str("```\n");
        }
    }

    // /proc/mounts relevante
    if let Ok(mounts) = std::fs::read_to_string("/proc/mounts") {
        let relevant: Vec<&str> = mounts
            .lines()
            .filter(|l| l.contains("sda") || l.contains("ntfs"))
            .collect();
        if !relevant.is_empty() {
            out.push_str("\n## /proc/mounts (relevante)\n```\n");
            for line in &relevant {
                out.push_str(line);
                out.push('\n');
            }
            out.push_str("```\n");
        } else {
            out.push_str(
                "\n## /proc/mounts\nNenhuma entrada para sda encontrada (disco nao montado)\n",
            );
        }
    }

    // Logs do app
    out.push_str("\n## Logs da Aplicacao\n```\n");
    for entry in &app.log_entries {
        out.push_str(entry);
        out.push('\n');
    }
    out.push_str("```\n");

    out
}
