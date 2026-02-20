use crate::media::types::{MediaScanResult, MediaType};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

pub enum CopyProgress {
    Progress {
        files_copied: usize,
        files_total: usize,
        current_file: String,
    },
    FileSkipped {
        file: String,
        error: String,
    },
    Complete {
        skipped: usize,
    },
    Error(String),
}

/// Copia todas as midias para dest_base/{imagens,videos,audios}/
pub fn copy_media(result: &MediaScanResult, dest_base: &Path, tx: mpsc::Sender<CopyProgress>) {
    let base = dest_base.to_path_buf();

    // Cria subpastas
    for mt in &[
        MediaType::Image,
        MediaType::Video,
        MediaType::Audio,
        MediaType::Document,
    ] {
        let dir = base.join(mt.folder_name());
        if let Err(e) = std::fs::create_dir_all(&dir) {
            let _ = tx.send(CopyProgress::Error(format!(
                "Falha ao criar {}: {}",
                dir.display(),
                e
            )));
            return;
        }
    }

    let all_files: Vec<_> = result
        .images
        .iter()
        .chain(result.videos.iter())
        .chain(result.audios.iter())
        .chain(result.documents.iter())
        .collect();

    let total = all_files.len();
    let mut skipped: usize = 0;

    // Rastreia nomes usados por pasta para evitar colisao
    let mut used_names: HashMap<String, HashMap<String, usize>> = HashMap::new();

    for (i, file) in all_files.iter().enumerate() {
        let dest_dir = base.join(file.media_type.folder_name());
        let dest_path = unique_path(&dest_dir, &file.name, &mut used_names);

        let _ = tx.send(CopyProgress::Progress {
            files_copied: i - skipped,
            files_total: total,
            current_file: file.name.clone(),
        });

        match copy_with_buffer(&file.path, &dest_path) {
            Ok(_) => {}
            Err(e) => {
                // Sem espaco em disco eh fatal - nao adianta continuar
                if is_enospc(&e) {
                    let _ = tx.send(CopyProgress::Error(format!(
                        "Sem espaco em disco ao copiar {}: {}",
                        file.name, e
                    )));
                    return;
                }
                // Outros erros: loga o arquivo pulado e continua
                let _ = tx.send(CopyProgress::FileSkipped {
                    file: file.path.display().to_string(),
                    error: e.to_string(),
                });
                skipped += 1;
            }
        }
    }

    let _ = tx.send(CopyProgress::Progress {
        files_copied: total - skipped,
        files_total: total,
        current_file: String::new(),
    });
    let _ = tx.send(CopyProgress::Complete { skipped });
}

/// Gera path unico evitando sobrescrita: foto.jpg -> foto_2.jpg -> foto_3.jpg
fn unique_path(
    dir: &Path,
    name: &str,
    used: &mut HashMap<String, HashMap<String, usize>>,
) -> PathBuf {
    let dir_key = dir.display().to_string();
    let dir_map = used.entry(dir_key).or_default();

    let count = dir_map.entry(name.to_string()).or_insert(0);
    *count += 1;

    if *count == 1 {
        let candidate = dir.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }

    // Gera nome com sufixo
    let path = Path::new(name);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    let ext = path.extension().and_then(|e| e.to_str());

    for _ in 0..10_000 {
        let new_name = match ext {
            Some(e) => format!("{}_{}.{}", stem, count, e),
            None => format!("{}_{}", stem, count),
        };
        let candidate = dir.join(&new_name);
        if !candidate.exists() {
            return candidate;
        }
        *count += 1;
    }

    // Fallback: retorna o ultimo nome gerado mesmo que exista
    let fallback = match ext {
        Some(e) => format!("{}_{}.{}", stem, count, e),
        None => format!("{}_{}", stem, count),
    };
    dir.join(fallback)
}

const BUF_SIZE: usize = 1_048_576; // 1 MB

/// Checa se um erro de IO eh ENOSPC (errno 28 / No space left on device)
fn is_enospc(e: &std::io::Error) -> bool {
    e.raw_os_error() == Some(28) || e.to_string().contains("No space left")
}

/// Copia arquivo usando buffers grandes (1MB) para melhor throughput em arquivos grandes.
/// Usa O_NOATIME para evitar atualizar access time (fallback se falhar).
pub fn copy_with_buffer(src: &Path, dst: &Path) -> std::io::Result<u64> {
    // Tenta abrir com O_NOATIME (libc::O_NOATIME = 0o1000000)
    // Pode falhar se o processo nao for owner do arquivo
    let src_file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOATIME)
        .open(src)
        .or_else(|_| File::open(src))?;

    let dst_file = File::create(dst)?;

    let mut reader = BufReader::with_capacity(BUF_SIZE, src_file);
    let mut writer = BufWriter::with_capacity(BUF_SIZE, dst_file);

    let mut total: u64 = 0;
    let mut buf = vec![0u8; BUF_SIZE];

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n]).inspect_err(|e| {
            // Detecta ENOSPC imediatamente durante o write
            if is_enospc(e) {
                // Remove arquivo parcial
                let _ = std::fs::remove_file(dst);
            }
        })?;
        total += n as u64;
    }

    writer.flush()?;
    writer
        .into_inner()
        .map_err(|e| e.into_error())?
        .sync_data()?;

    Ok(total)
}
