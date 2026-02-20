use crate::bench::types::BenchResult;
use crate::device::types::DiskDevice;
use crate::scan::types::ScanResult;
use crate::smart::types::SmartData;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct FullReport {
    pub timestamp: String,
    pub device: DiskDevice,
    pub smart: SmartData,
    pub scan: ScanResult,
    pub bench: BenchResult,
}
