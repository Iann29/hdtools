use crate::error::{HdError, Result};
use std::fs;
use std::path::Path;

/// Retorna lista de nomes de block devices (ex: ["sda", "sdb"])
pub fn discover_block_devices() -> Result<Vec<String>> {
    let mut devices = Vec::new();

    let sys_block = Path::new("/sys/block");
    if !sys_block.exists() {
        return Err(HdError::Other("/sys/block não encontrado".into()));
    }

    for entry in fs::read_dir(sys_block)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();

        // Filtra apenas discos reais (sd*, hd*, nvme*)
        if name.starts_with("sd")
            || name.starts_with("hd")
            || name.starts_with("nvme")
            || name.starts_with("vd")
        {
            devices.push(name);
        }
    }

    devices.sort();
    Ok(devices)
}

/// Descobre partições de um dispositivo
pub fn discover_partitions(device_name: &str) -> Result<Vec<String>> {
    let mut partitions = Vec::new();

    let sys_path = format!("/sys/block/{device_name}");
    for entry in fs::read_dir(&sys_path)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(device_name) {
            partitions.push(name);
        }
    }

    partitions.sort();
    Ok(partitions)
}

/// Lê atributo de sysfs, retornando string trimada
pub fn read_sysfs(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
