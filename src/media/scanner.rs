use crate::device::types::Partition;
use crate::media::types::{MediaFile, MediaScanResult, MediaType};
use rayon::prelude::*;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use walkdir::WalkDir;

/// Filesystems de sistema que devem ser ignorados
const SKIP_FS: &[&str] = &[
    "proc",
    "sysfs",
    "tmpfs",
    "devtmpfs",
    "devpts",
    "cgroup",
    "cgroup2",
    "securityfs",
    "pstore",
    "efivarfs",
    "bpf",
    "tracefs",
    "debugfs",
    "hugetlbfs",
    "mqueue",
    "fusectl",
    "configfs",
    "ramfs",
    "fuse.portal",
];

/// Mountpoints de sistema que devem ser ignorados
const SKIP_MOUNTS: &[&str] = &["/", "/boot", "/boot/efi", "/home", "/var", "/tmp", "/usr"];

/// Nomes de diretorio que devem ser ignorados (cache, lixeira, sistema)
const SKIP_DIRS: &[&str] = &[
    ".cache",
    ".thumbnails",
    ".Trash",
    ".Trash-0",
    ".Trash-1000",
    ".Trash-1001",
    "lost+found",
    "$RECYCLE.BIN",
    "System Volume Information",
    "__MACOSX",
    ".Spotlight-V100",
    ".fseventsd",
    ".TemporaryItems",
    ".DS_Store",
    ".local",
    ".config",
    ".icons",
    "node_modules",
    ".git",
];

pub enum ScanProgress {
    FilesFound { count: u64, current_path: String },
    Complete(MediaScanResult),
    Error(String),
    Log(String),
}

/// Monta via udisksctl (mesmo mecanismo do gerenciador de arquivos)
/// Se falhar (ex: NTFS dirty), faz fallback com pkexec mount -o force
/// Retorna o mountpoint se sucesso
fn udisks_mount(dev_path: &str, fstype: Option<&str>) -> Result<String, String> {
    // Tenta montar normalmente via udisksctl
    let output = Command::new("udisksctl")
        .args(["mount", "-b", dev_path])
        .output()
        .map_err(|e| format!("falha ao executar udisksctl: {e}"))?;

    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        return parse_mountpoint_from_udisks_output(&stdout).ok_or_else(|| {
            format!(
                "nao encontrou mountpoint na saida do udisksctl: {}",
                stdout.trim()
            )
        });
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    // Fallback: monta com pkexec mount -t ntfs3 -o force (volumes NTFS dirty)
    let is_ntfs = fstype
        .map(|f| f == "ntfs" || f == "fuseblk")
        .unwrap_or(false);
    if !is_ntfs {
        return Err(format!(
            "udisksctl falhou (fstype={:?}): {}",
            fstype, stderr
        ));
    }

    // Tenta force mount
    force_mount_ntfs(dev_path)
}

fn parse_mountpoint_from_udisks_output(stdout: &str) -> Option<String> {
    // udisksctl costuma montar em /run/media/<user>/... (ou /media/...).
    // Preferimos essa extração pois suporta mensagens localizadas e paths com espaços.
    for root in ["/run/media/", "/media/", "/mnt/"] {
        if let Some(idx) = stdout.rfind(root) {
            let tail = &stdout[idx..];
            let line = tail.lines().next().unwrap_or(tail);
            let mountpoint = line
                .trim()
                .trim_matches(['"', '\''])
                .trim_end_matches(['.', ',', ';', ':'])
                .trim()
                .to_string();
            if std::path::Path::new(&mountpoint).is_absolute() && !mountpoint.starts_with("/dev/") {
                return Some(mountpoint);
            }
        }
    }

    // Fallback robusto: pega o último token absoluto diferente de /dev/*
    let mut last_path: Option<String> = None;
    for token in stdout.split_whitespace() {
        let candidate = token
            .trim_matches(|c: char| matches!(c, '"' | '\'' | '(' | ')' | '[' | ']' | '{' | '}'))
            .trim_end_matches(['.', ',', ';', ':']);
        if candidate.starts_with('/') && !candidate.starts_with("/dev/") {
            last_path = Some(candidate.to_string());
        }
    }
    last_path
}

/// Monta NTFS com force via pkexec (ou direto se root)
fn force_mount_ntfs(dev_path: &str) -> Result<String, String> {
    let dev_name = std::path::Path::new(dev_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("disk");
    let mountpoint = format!("/run/media/{}/{}", whoami(), dev_name);

    let is_root = unsafe { libc::geteuid() } == 0;

    if is_root {
        let _ = std::fs::create_dir_all(&mountpoint);
        let output = Command::new("mount")
            .args(["-t", "ntfs3", "-o", "force,ro", dev_path, &mountpoint])
            .output()
            .map_err(|e| format!("falha ao executar mount: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!("mount force falhou: {stderr}"));
        }
    } else {
        // Usa pkexec sh -c para mkdir + mount numa unica elevacao
        let script = format!(
            "mkdir -p '{}' && mount -t ntfs3 -o force,ro '{}' '{}'",
            mountpoint, dev_path, mountpoint
        );
        let output = Command::new("pkexec")
            .args(["sh", "-c", &script])
            .output()
            .map_err(|e| format!("falha ao executar pkexec: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!(
                "pkexec mount falhou (exit={}): {}",
                output.status.code().unwrap_or(-1),
                stderr,
            ));
        }
    }

    // Verifica se realmente montou
    match std::fs::read_dir(&mountpoint) {
        Ok(mut entries) => {
            if entries.next().is_none() {
                return Err(format!("mount ok mas {} esta vazio", mountpoint));
            }
        }
        Err(e) => {
            return Err(format!(
                "mount ok mas nao consigo ler {}: {}",
                mountpoint, e
            ));
        }
    }
    Ok(mountpoint)
}

fn whoami() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_else(|_| "user".into())
}

/// Desmonta via udisksctl, fallback para umount
pub fn udisks_unmount(dev_path: &str) {
    let result = Command::new("udisksctl")
        .args(["unmount", "-b", dev_path, "--no-user-interaction"])
        .output();

    let needs_fallback = match result {
        Ok(output) => !output.status.success(),
        Err(_) => true,
    };

    if needs_fallback {
        // Tenta umount direto (pode precisar de sudo)
        let _ = Command::new("umount").arg(dev_path).output();
    }
}

/// Desmonta particoes que foram montadas automaticamente
pub fn cleanup_auto_mounts(dev_paths: &[String]) {
    for dev in dev_paths {
        udisks_unmount(dev);
    }
}

/// Resultado parcial de um mountpoint escaneado em paralelo
struct PartialScanResult {
    images: Vec<MediaFile>,
    videos: Vec<MediaFile>,
    audios: Vec<MediaFile>,
    documents: Vec<MediaFile>,
    total_size: u64,
    access_errors: Vec<String>,
}

pub fn scan_partitions(
    partitions: &[Partition],
    include_docs: bool,
    tx: mpsc::Sender<ScanProgress>,
) {
    let mut result = MediaScanResult::default();
    let mut mountpoints_to_scan: Vec<String> = Vec::new();
    let mut largest_part_size: u64 = 0;

    let log = |tx: &mpsc::Sender<ScanProgress>, msg: String| {
        let _ = tx.send(ScanProgress::Log(msg));
    };

    log(
        &tx,
        format!("Scan iniciado: {} particoes recebidas", partitions.len()),
    );

    for part in partitions {
        log(
            &tx,
            format!(
                "Processando particao: {} | path={} | fstype={:?} | mount={:?} | size={}",
                part.name, part.path, part.fstype, part.mountpoint, part.size
            ),
        );

        // Pula filesystems de sistema
        if let Some(ref fs) = part.fstype {
            if SKIP_FS.contains(&fs.as_str()) {
                log(&tx, format!("  Pulada: filesystem de sistema ({})", fs));
                continue;
            }
        }

        // Pula particoes sem filesystem conhecido
        if part.fstype.is_none() {
            log(&tx, "  Pulada: sem filesystem conhecido".into());
            continue;
        }

        if let Some(ref mp) = part.mountpoint {
            if SKIP_MOUNTS.contains(&mp.as_str()) {
                log(&tx, format!("  Pulada: mountpoint de sistema ({})", mp));
                continue;
            }
            log(&tx, format!("  [OK] Ja montada em: {}", mp));
            let size = part.size.as_u64();
            if size > largest_part_size {
                largest_part_size = size;
                result.first_mountpoint = Some(mp.clone());
            }
            mountpoints_to_scan.push(mp.clone());
        } else {
            // Nao montada - tenta montar via udisksctl
            log(&tx, format!("  Tentando montar {}...", part.path));
            let _ = tx.send(ScanProgress::FilesFound {
                count: 0,
                current_path: format!("Montando {}...", part.name),
            });

            match udisks_mount(&part.path, part.fstype.as_deref()) {
                Ok(mp) => {
                    log(&tx, format!("  [OK] Montada em: {}", mp));
                    let size = part.size.as_u64();
                    if size > largest_part_size {
                        largest_part_size = size;
                        result.first_mountpoint = Some(mp.clone());
                    }
                    result.auto_mounted.push(part.path.clone());
                    mountpoints_to_scan.push(mp);
                }
                Err(e) => {
                    log(
                        &tx,
                        format!("  [ERRO] Falha ao montar {}: {}", part.path, e),
                    );
                    result.skipped_unmounted.push(part.name.clone());
                }
            }
        }
    }

    log(
        &tx,
        format!("Mountpoints a escanear: {:?}", mountpoints_to_scan),
    );

    if mountpoints_to_scan.is_empty() {
        // Nenhuma particao montavel — retorna resultado vazio com os avisos
        let _ = tx.send(ScanProgress::Complete(result));
        return;
    }

    // Contador atomico compartilhado entre threads
    let files_found = AtomicU64::new(0);

    // Escaneia mountpoints em paralelo com rayon
    let partials: Vec<PartialScanResult> = mountpoints_to_scan
        .par_iter()
        .map(|mountpoint| {
            let tx = tx.clone();

            let _ = tx.send(ScanProgress::Log(format!(
                "Thread iniciada: escaneando {}...",
                mountpoint
            )));

            let _ = tx.send(ScanProgress::FilesFound {
                count: files_found.load(Ordering::Relaxed),
                current_path: format!("Escaneando {}...", mountpoint),
            });

            let mut partial = PartialScanResult {
                images: Vec::new(),
                videos: Vec::new(),
                audios: Vec::new(),
                documents: Vec::new(),
                total_size: 0,
                access_errors: Vec::new(),
            };

            for entry_result in WalkDir::new(mountpoint)
                .follow_links(false)
                .into_iter()
                .filter_entry(|e| {
                    // Poda diretorios de cache/sistema inteiros para nao entrar neles
                    if e.file_type().is_dir() {
                        if let Some(name) = e.file_name().to_str() {
                            if SKIP_DIRS.contains(&name) || name.starts_with(".Trash-") {
                                return false;
                            }
                        }
                    }
                    true
                })
            {
                let entry = match entry_result {
                    Ok(e) => e,
                    Err(e) => {
                        // Erro de permissao ou I/O — contabiliza
                        if let Some(path) = e.path() {
                            partial
                                .access_errors
                                .push(format!("Sem acesso: {}", path.display()));
                        }
                        continue;
                    }
                };
                if !entry.file_type().is_file() {
                    continue;
                }

                let path = entry.path();
                let ext = match path.extension().and_then(|e| e.to_str()) {
                    Some(e) => e,
                    None => continue,
                };

                let media_type = match MediaType::from_extension(ext) {
                    Some(MediaType::Document) if !include_docs => continue,
                    Some(mt) => mt,
                    None => continue,
                };

                // Valida magic bytes
                if !MediaType::validate_magic(path, media_type) {
                    continue;
                }

                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("?")
                    .to_string();

                let file = MediaFile {
                    path: path.to_path_buf(),
                    media_type,
                    size,
                    name,
                };

                partial.total_size += size;
                match media_type {
                    MediaType::Image => partial.images.push(file),
                    MediaType::Video => partial.videos.push(file),
                    MediaType::Audio => partial.audios.push(file),
                    MediaType::Document => partial.documents.push(file),
                }

                let count = files_found.fetch_add(1, Ordering::Relaxed) + 1;
                if count.is_multiple_of(100) {
                    let _ = tx.send(ScanProgress::FilesFound {
                        count,
                        current_path: path.display().to_string(),
                    });
                }
            }

            partial
        })
        .collect();

    // Merge dos resultados parciais
    for partial in partials {
        result.images.extend(partial.images);
        result.videos.extend(partial.videos);
        result.audios.extend(partial.audios);
        result.documents.extend(partial.documents);
        result.total_size += partial.total_size;
        result.skipped_unmounted.extend(partial.access_errors);
    }

    // Ordena por nome
    result.images.sort_by(|a, b| a.name.cmp(&b.name));
    result.videos.sort_by(|a, b| a.name.cmp(&b.name));
    result.audios.sort_by(|a, b| a.name.cmp(&b.name));
    result.documents.sort_by(|a, b| a.name.cmp(&b.name));

    let _ = tx.send(ScanProgress::Complete(result));
}

#[cfg(test)]
mod tests {
    use super::parse_mountpoint_from_udisks_output;

    #[test]
    fn parses_english_udisks_output() {
        let out = "Mounted /dev/sdb1 at /run/media/ian/MyDisk.";
        assert_eq!(
            parse_mountpoint_from_udisks_output(out).as_deref(),
            Some("/run/media/ian/MyDisk")
        );
    }

    #[test]
    fn parses_localized_udisks_output() {
        let out = "Montado /dev/sdb1 em /run/media/ian/Backup.";
        assert_eq!(
            parse_mountpoint_from_udisks_output(out).as_deref(),
            Some("/run/media/ian/Backup")
        );
    }

    #[test]
    fn parses_mountpoint_with_spaces() {
        let out = "Montado /dev/sdb1 em /run/media/ian/Photos 2024.";
        assert_eq!(
            parse_mountpoint_from_udisks_output(out).as_deref(),
            Some("/run/media/ian/Photos 2024")
        );
    }

    #[test]
    fn returns_none_when_no_path_exists() {
        let out = "erro ao montar particao";
        assert!(parse_mountpoint_from_udisks_output(out).is_none());
    }
}
