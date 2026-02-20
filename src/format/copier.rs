use crate::format::types::CopySource;
use crate::media::copier::copy_with_buffer;
use std::path::Path;
use std::sync::mpsc;
use std::time::Instant;
use walkdir::WalkDir;

pub enum FormatCopyProgress {
    Progress {
        source_index: usize,
        files_copied: usize,
        files_total: usize,
        bytes_copied: u64,
        bytes_total: u64,
        bytes_per_sec: f64,
        current_file: String,
    },
    Complete {
        elapsed_secs: f64,
    },
    Error(String),
}

/// Conta total de arquivos e bytes em um diretorio
pub fn count_source(path: &Path) -> (usize, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;

    for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            files += 1;
            bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }

    (files, bytes)
}

/// Copia multiplas fontes para dest_dir, mantendo estrutura de diretorios.
/// Uma fonte: conteudo direto no dest. Multiplas: cada em subpasta.
pub fn copy_sources(sources: &[CopySource], dest_dir: &Path, tx: mpsc::Sender<FormatCopyProgress>) {
    let files_total: usize = sources.iter().map(|s| s.files).sum();
    let bytes_total: u64 = sources.iter().map(|s| s.bytes).sum();
    let use_subfolders = sources.len() > 1;

    if sources.is_empty() || files_total == 0 {
        let _ = tx.send(FormatCopyProgress::Error(
            "Nenhum arquivo nas pastas selecionadas".into(),
        ));
        return;
    }

    let start = Instant::now();
    let mut files_copied = 0usize;
    let mut bytes_copied = 0u64;
    let mut last_report = Instant::now();

    for (idx, source) in sources.iter().enumerate() {
        let source_dir = Path::new(&source.path);

        // Subpasta: usa nome do ultimo componente do caminho
        let dest_base = if use_subfolders {
            let folder = source_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("fonte");
            dest_dir.join(folder)
        } else {
            dest_dir.to_path_buf()
        };

        for entry in WalkDir::new(source_dir).into_iter().filter_map(|e| e.ok()) {
            let src_path = entry.path();
            let relative = match src_path.strip_prefix(source_dir) {
                Ok(r) => r,
                Err(_) => continue,
            };
            let dst_path = dest_base.join(relative);

            if entry.file_type().is_dir() {
                let _ = std::fs::create_dir_all(&dst_path);
                continue;
            }

            if !entry.file_type().is_file() {
                continue;
            }

            // Progresso throttled a cada 100ms
            if last_report.elapsed().as_millis() > 100 {
                let elapsed = start.elapsed().as_secs_f64();
                let speed = if elapsed > 0.1 {
                    bytes_copied as f64 / elapsed
                } else {
                    0.0
                };
                let file_name = src_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("?")
                    .to_string();

                let _ = tx.send(FormatCopyProgress::Progress {
                    source_index: idx,
                    files_copied,
                    files_total,
                    bytes_copied,
                    bytes_total,
                    bytes_per_sec: speed,
                    current_file: file_name,
                });
                last_report = Instant::now();
            }

            // Garante diretorio pai
            if let Some(parent) = dst_path.parent() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    let _ = tx.send(FormatCopyProgress::Error(format!(
                        "Falha ao criar {}: {}",
                        parent.display(),
                        e
                    )));
                    return;
                }
            }

            match copy_with_buffer(src_path, &dst_path) {
                Ok(n) => {
                    files_copied += 1;
                    bytes_copied += n;
                }
                Err(e) => {
                    // ENOSPC/EDQUOT eh fatal
                    let is_space_err = matches!(e.raw_os_error(), Some(28) | Some(122))
                        || e.to_string().contains("No space left")
                        || e.to_string().contains("Disk quota");
                    if is_space_err {
                        let _ = tx.send(FormatCopyProgress::Error(format!(
                            "Sem espaco em disco: {}",
                            e
                        )));
                        return;
                    }
                    // Outros erros: pula arquivo
                    files_copied += 1;
                }
            }
        }
    }

    let elapsed = start.elapsed().as_secs_f64();
    let speed = if elapsed > 0.1 {
        bytes_copied as f64 / elapsed
    } else {
        0.0
    };

    // Progresso final
    let _ = tx.send(FormatCopyProgress::Progress {
        source_index: sources.len().saturating_sub(1),
        files_copied,
        files_total,
        bytes_copied,
        bytes_total,
        bytes_per_sec: speed,
        current_file: String::new(),
    });
    let _ = tx.send(FormatCopyProgress::Complete {
        elapsed_secs: elapsed,
    });
}
