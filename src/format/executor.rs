use crate::format::types::{FormatFs, FormatResult, FormatStep};
use crate::repair::executor::{is_tool_installed, run_privileged, unmount_partition};
use crate::tui::app::TaskMessage;
use std::sync::mpsc;

pub fn is_mkfs_available(fs: &FormatFs) -> bool {
    is_tool_installed(fs.mkfs_tool())
}

pub fn is_wipefs_available() -> bool {
    is_tool_installed("wipefs")
}

pub fn is_parted_available() -> bool {
    is_tool_installed("parted")
}

/// Infere o caminho da particao a partir do disco: sda -> sda1, nvme0n1 -> nvme0n1p1
pub fn infer_partition_path(disk_path: &str) -> String {
    if disk_path.contains("nvme") || disk_path.contains("mmcblk") || disk_path.contains("loop") {
        format!("{}p1", disk_path)
    } else {
        format!("{}1", disk_path)
    }
}

/// Desmonta todas as particoes de um disco
pub fn unmount_all_partitions(
    partitions: &[(String, Option<String>)],
    tx: &mpsc::Sender<TaskMessage>,
) {
    for (path, mp) in partitions {
        if mp.is_some() {
            let _ = tx.send(TaskMessage::FormatStepProgress(FormatStep {
                description: format!("Desmontando {}...", path),
                success: true,
                output: String::new(),
            }));
            if let Err(e) = unmount_partition(path) {
                let _ = tx.send(TaskMessage::FormatStepProgress(FormatStep {
                    description: format!("Aviso: falha ao desmontar {}: {}", path, e),
                    success: false,
                    output: e,
                }));
            }
        }
    }
}

/// Forca o kernel a reler a tabela de particoes e espera o udev processar
fn settle_partition_table(disk_path: &str, tx: &mpsc::Sender<TaskMessage>) -> Vec<FormatStep> {
    let mut steps = Vec::new();

    // partprobe: forca kernel a reler tabela de particoes
    if is_tool_installed("partprobe") {
        let step_desc = format!("partprobe {}", disk_path);
        let _ = tx.send(TaskMessage::FormatStepProgress(FormatStep {
            description: step_desc.clone(),
            success: true,
            output: String::new(),
        }));
        match run_privileged("partprobe", &[disk_path.into()]) {
            Ok((code, output)) => {
                steps.push(FormatStep {
                    description: step_desc,
                    success: code == 0,
                    output,
                });
            }
            Err(e) => {
                steps.push(FormatStep {
                    description: step_desc,
                    success: false,
                    output: e,
                });
            }
        }
    }

    // udevadm settle: espera udev processar todos os eventos pendentes
    if is_tool_installed("udevadm") {
        let step_desc = "udevadm settle --timeout=5".to_string();
        let _ = tx.send(TaskMessage::FormatStepProgress(FormatStep {
            description: step_desc.clone(),
            success: true,
            output: String::new(),
        }));
        let result = std::process::Command::new("udevadm")
            .args(["settle", "--timeout=5"])
            .output();
        let success = result.map(|o| o.status.success()).unwrap_or(false);
        steps.push(FormatStep {
            description: step_desc,
            success,
            output: String::new(),
        });
    } else {
        // Fallback: sleep se udevadm nao esta disponivel
        std::thread::sleep(std::time::Duration::from_secs(2));
        steps.push(FormatStep {
            description: "Aguardando kernel (2s)...".into(),
            success: true,
            output: String::new(),
        });
    }

    steps
}

/// Formata um disco: unmount -> wipefs -> parted GPT -> partprobe -> udevadm settle -> mkfs
pub fn format_disk(
    disk_path: &str,
    fs: FormatFs,
    partitions: &[(String, Option<String>)],
    tx: &mpsc::Sender<TaskMessage>,
) -> Result<FormatResult, String> {
    let mut steps = Vec::new();

    // Passo 1: Desmontar todas as particoes
    unmount_all_partitions(partitions, tx);

    // Passo 2: wipefs -a
    let step_desc = format!("wipefs -a {}", disk_path);
    let _ = tx.send(TaskMessage::FormatStepProgress(FormatStep {
        description: step_desc.clone(),
        success: true,
        output: String::new(),
    }));

    match run_privileged("wipefs", &["-a".into(), disk_path.into()]) {
        Ok((code, output)) => {
            let success = code == 0;
            steps.push(FormatStep {
                description: step_desc,
                success,
                output: output.clone(),
            });
            if !success {
                return Err(format!("wipefs falhou (exit {}): {}", code, output));
            }
        }
        Err(e) => return Err(format!("Falha ao executar wipefs: {}", e)),
    }

    // Passo 3: parted - cria tabela GPT + particao
    let step_desc = format!(
        "parted {} --script mklabel gpt mkpart primary 0% 100%",
        disk_path
    );
    let _ = tx.send(TaskMessage::FormatStepProgress(FormatStep {
        description: step_desc.clone(),
        success: true,
        output: String::new(),
    }));

    match run_privileged(
        "parted",
        &[
            disk_path.into(),
            "--script".into(),
            "mklabel".into(),
            "gpt".into(),
            "mkpart".into(),
            "primary".into(),
            "0%".into(),
            "100%".into(),
        ],
    ) {
        Ok((code, output)) => {
            let success = code == 0;
            steps.push(FormatStep {
                description: step_desc,
                success,
                output: output.clone(),
            });
            if !success {
                return Err(format!("parted falhou (exit {}): {}", code, output));
            }
        }
        Err(e) => return Err(format!("Falha ao executar parted: {}", e)),
    }

    // Passo 4: partprobe + udevadm settle (forca kernel a reconhecer a particao)
    steps.extend(settle_partition_table(disk_path, tx));

    // Passo 5: mkfs
    let partition_path = infer_partition_path(disk_path);
    let tool = fs.mkfs_tool();
    let args = fs.mkfs_args(&partition_path);
    let step_desc = format!("{} {}", tool, args.join(" "));
    let _ = tx.send(TaskMessage::FormatStepProgress(FormatStep {
        description: step_desc.clone(),
        success: true,
        output: String::new(),
    }));

    match run_privileged(tool, &args) {
        Ok((code, output)) => {
            let success = code == 0;
            steps.push(FormatStep {
                description: step_desc,
                success,
                output: output.clone(),
            });
            if !success {
                return Err(format!("{} falhou (exit {}): {}", tool, code, output));
            }
        }
        Err(e) => return Err(format!("Falha ao executar {}: {}", tool, e)),
    }

    // Passo 6: udevadm settle novamente apos mkfs (udisks2 precisa reconhecer o novo filesystem)
    if is_tool_installed("udevadm") {
        let step_desc = "udevadm settle --timeout=5".to_string();
        let _ = tx.send(TaskMessage::FormatStepProgress(FormatStep {
            description: step_desc.clone(),
            success: true,
            output: String::new(),
        }));
        let _ = std::process::Command::new("udevadm")
            .args(["settle", "--timeout=5"])
            .output();
        steps.push(FormatStep {
            description: step_desc,
            success: true,
            output: String::new(),
        });
    }

    Ok(FormatResult {
        disk_path: disk_path.to_string(),
        partition_path,
        filesystem: fs,
        mount_point: None,
        success: true,
        steps_log: steps,
    })
}

/// Monta a particao recem-formatada via udisksctl, com retry
pub fn mount_new_partition(partition_path: &str) -> Result<String, String> {
    let max_retries = 3;
    let mut last_err = String::new();

    for attempt in 0..max_retries {
        if attempt > 0 {
            // Espera progressiva: 2s, 3s
            std::thread::sleep(std::time::Duration::from_secs(1 + attempt as u64));

            // Tenta udevadm settle entre retries
            let _ = std::process::Command::new("udevadm")
                .args(["settle", "--timeout=3"])
                .output();
        }

        let output = std::process::Command::new("udisksctl")
            .args(["mount", "-b", partition_path, "--no-user-interaction"])
            .output()
            .map_err(|e| format!("Falha ao executar udisksctl: {}", e))?;

        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            // udisksctl imprime "Mounted /dev/sda1 at /run/media/user/..."
            if let Some(at_pos) = stdout.find(" at ") {
                let mount_point = stdout[at_pos + 4..]
                    .trim()
                    .trim_end_matches('.')
                    .to_string();
                return Ok(mount_point);
            }
            // Fallback: procura no /proc/mounts
            let status = crate::repair::executor::refresh_mount_status(partition_path);
            if let crate::repair::types::PartitionMountStatus::Mounted(mp) = status {
                return Ok(mp);
            }
            return Err("Montado mas nao foi possivel determinar o ponto de montagem".into());
        }

        last_err = String::from_utf8_lossy(&output.stderr).to_string();
    }

    Err(format!(
        "Falha ao montar {} apos {} tentativas: {}",
        partition_path, max_retries, last_err
    ))
}
