use serde::Serialize;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
pub struct BenchResult {
    pub device: String,
    pub sequential: SequentialResult,
    pub random: RandomResult,
}

#[derive(Debug, Clone, Serialize)]
pub struct SequentialResult {
    pub throughput_mbps: f64,
    pub total_read: u64,
    pub elapsed: Duration,
}

#[derive(Debug, Clone, Serialize)]
pub struct RandomResult {
    pub iops: f64,
    pub total_ops: u64,
    pub elapsed: Duration,
    pub latency_avg_us: f64,
    pub latency_p50_us: f64,
    pub latency_p95_us: f64,
    pub latency_p99_us: f64,
}
