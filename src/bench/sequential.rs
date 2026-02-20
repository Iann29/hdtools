use super::types::SequentialResult;
use crate::error::{HdError, Result};
use crate::scan::reader::{get_device_size, open_direct, read_at, AlignedBuffer};
use indicatif::{ProgressBar, ProgressStyle};
use std::path::Path;
use std::time::{Duration, Instant};

const BLOCK_SIZE: u64 = 1024 * 1024; // 1 MiB

pub fn bench_sequential(device_path: &Path, duration_secs: u64) -> Result<SequentialResult> {
    if duration_secs == 0 {
        return Err(HdError::Other(
            "duração inválida: use um valor maior que 0 segundo".into(),
        ));
    }

    let device_size = get_device_size(device_path)?;
    if device_size < 4096 {
        return Err(HdError::Other(format!(
            "dispositivo muito pequeno para benchmark sequencial ({} bytes)",
            device_size
        )));
    }

    let file = open_direct(device_path)?;
    let block_size = BLOCK_SIZE.min((device_size / 4096) * 4096);
    let mut buf = AlignedBuffer::new(block_size as usize);

    let max_duration = Duration::from_secs(duration_secs);

    let pb = ProgressBar::new(duration_secs);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} Sequencial [{wide_bar:.green/black}] {pos}s/{len}s ({msg})")
            .unwrap()
            .progress_chars("=>-"),
    );

    let mut offset: u64 = 0;
    let mut total_read: u64 = 0;
    let mut last_reported_sec = u64::MAX;
    let start = Instant::now();

    loop {
        let elapsed = start.elapsed();
        if elapsed >= max_duration {
            break;
        }

        // Wrap around se chegou ao final do disco
        if offset + block_size > device_size {
            offset = 0;
        }

        match read_at(&file, &mut buf, offset) {
            Ok(n) => {
                total_read += n as u64;
                offset += block_size;
            }
            Err(_) => {
                // Pula bloco com erro
                offset += block_size;
            }
        }

        let secs = elapsed.as_secs();
        if secs != last_reported_sec {
            let throughput = total_read as f64 / 1_048_576.0 / elapsed.as_secs_f64().max(0.001);
            pb.set_position(secs.min(duration_secs));
            pb.set_message(format!("{throughput:.1} MB/s"));
            last_reported_sec = secs;
        }
    }

    let elapsed = start.elapsed();
    pb.finish_with_message("Concluído");

    let throughput_mbps = total_read as f64 / 1_048_576.0 / elapsed.as_secs_f64().max(f64::EPSILON);

    Ok(SequentialResult {
        throughput_mbps,
        total_read,
        elapsed,
    })
}
