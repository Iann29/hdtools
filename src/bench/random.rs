use super::types::RandomResult;
use crate::error::{HdError, Result};
use crate::scan::reader::{get_device_size, open_direct, read_at, AlignedBuffer};
use indicatif::{ProgressBar, ProgressStyle};
use rand::Rng;
use std::path::Path;
use std::time::{Duration, Instant};

const BLOCK_SIZE: u64 = 4096; // 4 KiB para random IOPS
const MAX_LATENCY_SAMPLES: usize = 200_000;

pub fn bench_random(device_path: &Path, duration_secs: u64) -> Result<RandomResult> {
    if duration_secs == 0 {
        return Err(HdError::Other(
            "duração inválida: use um valor maior que 0 segundo".into(),
        ));
    }

    let device_size = get_device_size(device_path)?;
    let file = open_direct(device_path)?;
    let mut buf = AlignedBuffer::new(BLOCK_SIZE as usize);
    let mut rng = rand::rng();

    let max_blocks = device_size / BLOCK_SIZE;
    if max_blocks == 0 {
        return Err(HdError::Other(format!(
            "dispositivo muito pequeno para benchmark random 4K ({} bytes)",
            device_size
        )));
    }

    let max_duration = Duration::from_secs(duration_secs);

    let pb = ProgressBar::new(duration_secs);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} Random 4K [{wide_bar:.yellow/black}] {pos}s/{len}s ({msg})")
            .unwrap()
            .progress_chars("=>-"),
    );

    let mut latencies: Vec<u64> = Vec::with_capacity(MAX_LATENCY_SAMPLES);
    let mut successful_reads: u64 = 0;
    let mut total_ops: u64 = 0;
    let mut last_reported_sec = u64::MAX;
    let start = Instant::now();

    loop {
        let elapsed = start.elapsed();
        if elapsed >= max_duration {
            break;
        }

        let block_idx: u64 = rng.random_range(0..max_blocks);
        let offset = block_idx * BLOCK_SIZE;

        let op_start = Instant::now();
        match read_at(&file, &mut buf, offset) {
            Ok(_) => {
                let lat = op_start.elapsed().as_micros() as u64;
                successful_reads += 1;
                if latencies.len() < MAX_LATENCY_SAMPLES {
                    latencies.push(lat);
                } else {
                    // Reservoir sampling para limitar uso de memória sem viés estatístico.
                    let replace_at = rng.random_range(0..successful_reads);
                    if replace_at < MAX_LATENCY_SAMPLES as u64 {
                        latencies[replace_at as usize] = lat;
                    }
                }
                total_ops += 1;
            }
            Err(_) => {
                total_ops += 1;
            }
        }

        let secs = elapsed.as_secs();
        if secs != last_reported_sec {
            let iops = total_ops as f64 / elapsed.as_secs_f64();
            pb.set_position(secs.min(duration_secs));
            pb.set_message(format!("{iops:.0} IOPS"));
            last_reported_sec = secs;
        }
    }

    let elapsed = start.elapsed();
    pb.finish_with_message("Concluído");

    let iops = total_ops as f64 / elapsed.as_secs_f64().max(f64::EPSILON);

    // Calcula percentis
    latencies.sort_unstable();
    let len = latencies.len();

    let (latency_avg_us, latency_p50_us, latency_p95_us, latency_p99_us) = if len > 0 {
        let avg = latencies.iter().sum::<u64>() as f64 / len as f64;
        let p50 = latencies[len * 50 / 100] as f64;
        let p95 = latencies[len * 95 / 100] as f64;
        let p99 = latencies[len * 99 / 100] as f64;
        (avg, p50, p95, p99)
    } else {
        (0.0, 0.0, 0.0, 0.0)
    };

    Ok(RandomResult {
        iops,
        total_ops,
        elapsed,
        latency_avg_us,
        latency_p50_us,
        latency_p95_us,
        latency_p99_us,
    })
}
