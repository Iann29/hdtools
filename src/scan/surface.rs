use super::reader::{get_device_size, open_direct, read_at, AlignedBuffer};
use super::types::{BadBlock, ScanResult, SlowBlock, SLOW_BLOCK_THRESHOLD_MS};
use crate::error::{HdError, Result};
use bytesize::ByteSize;
use indicatif::{ProgressBar, ProgressStyle};
use std::path::Path;
use std::time::Instant;

const SECTOR_SIZE: u64 = 4096;

pub fn surface_scan(device_path: &Path, block_size_kib: u64) -> Result<ScanResult> {
    if block_size_kib == 0 {
        return Err(HdError::Other(
            "block-size inválido: use valor maior que 0 KiB".into(),
        ));
    }

    let block_size = block_size_kib
        .checked_mul(1024)
        .ok_or_else(|| HdError::Other("block-size muito grande".into()))?;
    if block_size < SECTOR_SIZE {
        return Err(HdError::Other(format!(
            "block-size inválido: mínimo é {} KiB",
            SECTOR_SIZE / 1024
        )));
    }
    if block_size % SECTOR_SIZE != 0 {
        return Err(HdError::Other(format!(
            "block-size inválido: use múltiplos de {} KiB",
            SECTOR_SIZE / 1024
        )));
    }

    let device_size = get_device_size(device_path)?;
    let file = open_direct(device_path)?;

    let pb = ProgressBar::new(device_size);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{wide_bar:.cyan/blue}] {bytes}/{total_bytes} ({bytes_per_sec}) ETA: {eta}")
            .unwrap()
            .progress_chars("=>-"),
    );

    let mut bad_blocks = Vec::new();
    let mut slow_blocks = Vec::new();
    let mut offset: u64 = 0;
    let mut total_read: u64 = 0;
    let start_time = Instant::now();
    let mut buf = AlignedBuffer::new(block_size as usize);

    while offset < device_size {
        let remaining = device_size - offset;
        let to_read = if remaining < block_size {
            // Evita over-read no último bloco: para O_DIRECT usamos alinhamento para baixo.
            let aligned = (remaining / SECTOR_SIZE) * SECTOR_SIZE;
            if aligned == 0 {
                break;
            }
            aligned
        } else {
            block_size
        };

        if buf.len() != to_read as usize {
            buf = AlignedBuffer::new(to_read as usize);
        }

        let block_start = Instant::now();
        match read_at(&file, &mut buf, offset) {
            Ok(n) => {
                let elapsed_ms = block_start.elapsed().as_millis() as u64;
                total_read += n as u64;

                if elapsed_ms > SLOW_BLOCK_THRESHOLD_MS {
                    slow_blocks.push(SlowBlock {
                        offset,
                        size: to_read,
                        read_time_ms: elapsed_ms,
                    });
                }
            }
            Err(_) => {
                // Bloco com erro — subdivide em setores de 4K para localizar exatamente
                let sector_bad = drill_down_bad_sectors(&file, offset, to_read);
                if sector_bad.is_empty() {
                    // Erro no bloco inteiro mas sem localização específica
                    bad_blocks.push(BadBlock {
                        offset,
                        size: to_read,
                        error: "Falha na leitura do bloco inteiro".into(),
                    });
                } else {
                    bad_blocks.extend(sector_bad);
                }
                total_read += to_read; // Conta como "escaneado" mesmo com erro
            }
        }

        offset += to_read;
        pb.set_position(offset);
    }

    pb.finish_with_message("Scan completo");

    let elapsed = start_time.elapsed();
    let avg_speed = if elapsed.as_secs_f64() > 0.0 {
        total_read as f64 / 1_048_576.0 / elapsed.as_secs_f64()
    } else {
        0.0
    };

    Ok(ScanResult {
        device: device_path.display().to_string(),
        total_size: ByteSize::b(device_size),
        scanned_size: ByteSize::b(total_read),
        bad_blocks,
        slow_blocks,
        elapsed,
        avg_speed,
    })
}

fn drill_down_bad_sectors(
    file: &std::fs::File,
    block_offset: u64,
    block_size: u64,
) -> Vec<BadBlock> {
    let mut bad = Vec::new();
    let mut sector_buf = AlignedBuffer::new(SECTOR_SIZE as usize);
    let mut offset = block_offset;
    let end = block_offset + block_size;

    while offset < end {
        match read_at(file, &mut sector_buf, offset) {
            Ok(_) => {}
            Err(e) => {
                bad.push(BadBlock {
                    offset,
                    size: SECTOR_SIZE,
                    error: format!("Setor defeituoso: {e}"),
                });
            }
        }
        offset += SECTOR_SIZE;
    }

    bad
}
