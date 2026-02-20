use bytesize::ByteSize;
use serde::Serialize;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
pub struct ScanResult {
    pub device: String,
    pub total_size: ByteSize,
    pub scanned_size: ByteSize,
    pub bad_blocks: Vec<BadBlock>,
    pub slow_blocks: Vec<SlowBlock>,
    pub elapsed: Duration,
    pub avg_speed: f64, // MB/s
}

#[derive(Debug, Clone, Serialize)]
pub struct BadBlock {
    pub offset: u64,
    pub size: u64,
    pub error: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SlowBlock {
    pub offset: u64,
    pub size: u64,
    pub read_time_ms: u64,
}

/// Limiar para considerar um bloco "lento" (ms)
pub const SLOW_BLOCK_THRESHOLD_MS: u64 = 500;
