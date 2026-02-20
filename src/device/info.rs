use super::discovery::{discover_block_devices, discover_partitions, read_sysfs};
use super::types::{fruit_name, DiskDevice, Partition};
use crate::error::{HdError, Result};
use bytesize::ByteSize;
use std::path::{Path, PathBuf};

/// Obtém info de um disco específico a partir do nome (ex: "sda")
pub fn get_device_info(device_name: &str) -> Result<DiskDevice> {
    let sys = format!("/sys/block/{device_name}");
    if !Path::new(&sys).exists() {
        return Err(HdError::DeviceNotFound(device_name.to_string()));
    }

    let device_path = format!("/sys/block/{device_name}/device");

    let model = read_sysfs(&format!("{device_path}/model")).unwrap_or_else(|| "Unknown".into());
    let serial = read_sysfs(&format!("{device_path}/serial")).unwrap_or_else(|| {
        // Tenta via /sys/block/sdX/device/vpd_pg80 ou outro fallback
        "N/A".into()
    });
    let firmware = read_sysfs(&format!("{device_path}/rev")).unwrap_or_else(|| "N/A".into());

    let size_sectors = read_sysfs(&format!("{sys}/size"))
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);

    let logical_block_size = read_sysfs(&format!("{sys}/queue/logical_block_size"))
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(512);

    let physical_block_size = read_sysfs(&format!("{sys}/queue/physical_block_size"))
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(512);

    let rotational = read_sysfs(&format!("{sys}/queue/rotational"))
        .map(|s| s == "1")
        .unwrap_or(true);

    let transport = detect_transport(device_name);

    let size = ByteSize::b(size_sectors * logical_block_size);

    let partitions = discover_partitions(device_name)?
        .into_iter()
        .filter_map(|pname| get_partition_info(device_name, &pname).ok())
        .collect();

    Ok(DiskDevice {
        name: device_name.to_string(),
        path: format!("/dev/{device_name}"),
        alias: None,
        model,
        serial,
        firmware,
        size,
        logical_block_size,
        physical_block_size,
        rotational,
        transport,
        partitions,
    })
}

fn get_partition_info(device_name: &str, part_name: &str) -> Result<Partition> {
    let sys = format!("/sys/block/{device_name}/{part_name}");

    let size_sectors = read_sysfs(&format!("{sys}/size"))
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);

    let parent_lbs = read_sysfs(&format!(
        "/sys/block/{device_name}/queue/logical_block_size"
    ))
    .and_then(|s| s.parse::<u64>().ok())
    .unwrap_or(512);

    // Tenta obter fstype e mountpoint do /proc/mounts
    let (fstype, mountpoint) = get_mount_info(&format!("/dev/{part_name}"));

    Ok(Partition {
        name: part_name.to_string(),
        path: format!("/dev/{part_name}"),
        size: ByteSize::b(size_sectors * parent_lbs),
        fstype,
        mountpoint,
    })
}

fn get_mount_info(dev_path: &str) -> (Option<String>, Option<String>) {
    let mounts = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
    for line in mounts.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 && parts[0] == dev_path {
            return (Some(parts[2].to_string()), Some(parts[1].to_string()));
        }
    }
    // Nao montado: tenta obter fstype via blkid
    let fstype = get_fstype_blkid(dev_path);
    (fstype, None)
}

fn get_fstype_blkid(dev_path: &str) -> Option<String> {
    let output = std::process::Command::new("blkid")
        .arg("-o")
        .arg("value")
        .arg("-s")
        .arg("TYPE")
        .arg(dev_path)
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn detect_transport(device_name: &str) -> String {
    // Verifica se é USB examinando a cadeia de symlinks
    let device_link = format!("/sys/block/{device_name}");
    if let Ok(resolved) = std::fs::read_link(&device_link) {
        let resolved_str = resolved.to_string_lossy();
        if resolved_str.contains("/usb") {
            return "USB".into();
        }
        if resolved_str.contains("/ata") {
            return "SATA".into();
        }
        if resolved_str.contains("/nvme") {
            return "NVMe".into();
        }
    }

    // Fallback: checa o symlink real
    let real_path = std::fs::canonicalize(format!("/sys/block/{device_name}/device"))
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    if real_path.contains("/usb") {
        "USB".into()
    } else if real_path.contains("/ata") || real_path.contains("/scsi") {
        "SATA".into()
    } else if real_path.contains("/nvme") {
        "NVMe".into()
    } else {
        "Unknown".into()
    }
}

/// Lista todos os discos encontrados
pub fn list_all_devices() -> Result<Vec<DiskDevice>> {
    list_devices(false)
}

/// Lista apenas discos externos (USB)
pub fn list_external_devices() -> Result<Vec<DiskDevice>> {
    list_devices(true)
}

fn list_devices(external_only: bool) -> Result<Vec<DiskDevice>> {
    let names = discover_block_devices()?;
    let mut devices = Vec::new();
    let mut fruit_idx = 0;
    for name in names {
        match get_device_info(&name) {
            Ok(mut dev) => {
                if external_only && is_system_device(&dev) {
                    continue;
                }
                dev.alias = Some(fruit_name(fruit_idx).to_string());
                fruit_idx += 1;
                devices.push(dev);
            }
            Err(e) => eprintln!("Aviso: não foi possível ler {name}: {e}"),
        }
    }
    Ok(devices)
}

/// Resolve um nome de dispositivo: aceita /dev/sdX, sdX, ou alias de fruta
pub fn resolve_device(input: &Path) -> Result<PathBuf> {
    let input_str = input.to_string_lossy();

    // Se já é um path absoluto /dev/*, usa direto
    if input_str.starts_with("/dev/") {
        return Ok(input.to_path_buf());
    }

    // Se parece um device name (sda, nvme0n1), converte
    if input_str.starts_with("sd")
        || input_str.starts_with("hd")
        || input_str.starts_with("nvme")
        || input_str.starts_with("vd")
    {
        return Ok(PathBuf::from(format!("/dev/{input_str}")));
    }

    // Tenta resolver como alias de fruta
    let devices = list_external_devices()?;
    for dev in &devices {
        if let Some(alias) = &dev.alias {
            if alias == input_str.as_ref() {
                return Ok(PathBuf::from(&dev.path));
            }
        }
    }

    // Fallback: tenta como path direto
    Err(HdError::DeviceNotFound(format!(
        "'{input_str}' não é um dispositivo nem alias conhecido. Use 'hdtools info' para ver os discos."
    )))
}

/// Detecta se o disco é do sistema (interno)
fn is_system_device(dev: &DiskDevice) -> bool {
    // NVMe é sempre interno neste contexto
    if dev.name.starts_with("nvme") {
        return true;
    }

    // Checa se alguma partição monta / ou /boot
    let system_mounts = ["/", "/boot", "/boot/efi", "/home"];
    for part in &dev.partitions {
        if let Some(mp) = &part.mountpoint {
            if system_mounts.contains(&mp.as_str()) {
                return true;
            }
        }
    }

    false
}
