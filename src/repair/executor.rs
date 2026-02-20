use crate::repair::types::*;
use std::io::BufRead;
use std::process::{Command, Stdio};

/// Mapeia filesystem para ferramenta de reparo
pub fn tool_for_fstype(fstype: &str) -> Option<&'static str> {
    match fstype {
        "ext2" | "ext3" | "ext4" => Some("e2fsck"),
        "vfat" | "fat16" | "fat32" | "msdos" => Some("fsck.vfat"),
        "ntfs" | "fuseblk" => Some("ntfsfix"),
        "xfs" => Some("xfs_repair"),
        "btrfs" => Some("btrfs"),
        _ => None,
    }
}

/// Verifica se uma ferramenta esta instalada
pub fn is_tool_installed(tool: &str) -> bool {
    Command::new("which")
        .arg(tool)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Constroi argumentos para diagnostico (dry-run)
pub fn build_diagnose_args(fstype: &str, path: &str) -> Option<(String, Vec<String>)> {
    match fstype {
        "ext2" | "ext3" | "ext4" => {
            Some(("e2fsck".into(), vec!["-n".into(), "-f".into(), path.into()]))
        }
        "vfat" | "fat16" | "fat32" | "msdos" => {
            Some(("fsck.vfat".into(), vec!["-n".into(), path.into()]))
        }
        "ntfs" | "fuseblk" => Some(("ntfsfix".into(), vec!["--no-action".into(), path.into()])),
        "xfs" => Some(("xfs_repair".into(), vec!["-n".into(), path.into()])),
        "btrfs" => Some((
            "btrfs".into(),
            vec!["check".into(), "--readonly".into(), path.into()],
        )),
        _ => None,
    }
}

/// Constroi argumentos para reparo real
pub fn build_repair_args(fstype: &str, path: &str) -> Option<(String, Vec<String>)> {
    match fstype {
        "ext2" | "ext3" | "ext4" => {
            Some(("e2fsck".into(), vec!["-y".into(), "-f".into(), path.into()]))
        }
        "vfat" | "fat16" | "fat32" | "msdos" => {
            Some(("fsck.vfat".into(), vec!["-a".into(), path.into()]))
        }
        "ntfs" | "fuseblk" => Some(("ntfsfix".into(), vec![path.into()])),
        "xfs" => Some(("xfs_repair".into(), vec![path.into()])),
        "btrfs" => Some((
            "btrfs".into(),
            vec!["check".into(), "--repair".into(), path.into()],
        )),
        _ => None,
    }
}

/// Verifica se estamos rodando como root
pub fn is_running_as_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

/// Executa um comando com privilegios (pkexec ou direto se root)
pub fn run_privileged(tool: &str, args: &[String]) -> Result<(i32, String), String> {
    let (cmd, cmd_args) = if is_running_as_root() {
        (tool.to_string(), args.to_vec())
    } else if is_tool_installed("pkexec") {
        let mut pargs = vec![tool.to_string()];
        pargs.extend(args.iter().cloned());
        ("pkexec".to_string(), pargs)
    } else {
        return Err("Sem privilegios: execute hdtools com sudo ou instale polkit (pkexec)".into());
    };

    let output = Command::new(&cmd)
        .args(&cmd_args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("Falha ao executar {cmd}: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");
    let exit_code = output.status.code().unwrap_or(-1);

    Ok((exit_code, combined))
}

/// Desmonta uma particao (udisksctl primeiro, fallback pkexec umount)
pub fn unmount_partition(path: &str) -> Result<(), String> {
    // Tenta udisksctl unmount (nao precisa de root)
    let block_path = format!("/dev/{}", path.trim_start_matches("/dev/"));
    let udisks_result = Command::new("udisksctl")
        .args(["unmount", "-b", &block_path, "--no-user-interaction"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();

    if let Ok(output) = udisks_result {
        if output.status.success() {
            return Ok(());
        }
    }

    // Fallback: umount com privilegios
    let (exit_code, output) = run_privileged("umount", std::slice::from_ref(&block_path))?;
    if exit_code == 0 {
        Ok(())
    } else {
        Err(format!("Falha ao desmontar {block_path}: {output}"))
    }
}

/// Le /proc/mounts para verificar status de montagem
pub fn refresh_mount_status(path: &str) -> PartitionMountStatus {
    let Ok(file) = std::fs::File::open("/proc/mounts") else {
        return PartitionMountStatus::Unknown;
    };

    let reader = std::io::BufReader::new(file);
    for line in reader.lines() {
        let Ok(line) = line else { continue };
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 && parts[0] == path {
            return PartitionMountStatus::Mounted(parts[1].to_string());
        }
    }

    PartitionMountStatus::Unmounted
}

/// Classifica linhas de output por severidade
pub fn parse_output_lines(raw: &str) -> Vec<RepairOutputLine> {
    raw.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let lower = line.to_lowercase();
            let severity = if lower.contains("error")
                || lower.contains("erro")
                || lower.contains("failed")
                || lower.contains("corrupt")
                || lower.contains("bad")
                || lower.contains("illegal")
                || lower.contains("invalid")
            {
                IssueSeverity::Error
            } else if lower.contains("warning")
                || lower.contains("warn")
                || lower.contains("fix")
                || lower.contains("repar")
                || lower.contains("correct")
                || lower.contains("clear")
            {
                IssueSeverity::Warning
            } else {
                IssueSeverity::Info
            };
            RepairOutputLine {
                text: line.to_string(),
                severity,
            }
        })
        .collect()
}
