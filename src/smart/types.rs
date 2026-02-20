use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartData {
    pub device_model: String,
    pub serial_number: String,
    pub firmware_version: String,
    pub smart_status_passed: bool,
    pub temperature: Option<i64>,
    pub power_on_hours: Option<u64>,
    pub power_cycle_count: Option<u64>,
    pub attributes: Vec<SmartAttribute>,
    pub health: HealthStatus,
    pub health_score: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartAttribute {
    pub id: u8,
    pub name: String,
    pub value: u8,
    pub worst: u8,
    pub threshold: u8,
    pub raw_value: i64,
    pub flags: String,
    pub status: AttributeStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HealthStatus {
    Good,
    Warning,
    Critical,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttributeStatus {
    Ok,
    Warning,
    Critical,
    PreFail,
}

impl std::fmt::Display for HealthStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HealthStatus::Good => write!(f, "GOOD"),
            HealthStatus::Warning => write!(f, "WARNING"),
            HealthStatus::Critical => write!(f, "CRITICAL"),
            HealthStatus::Unknown => write!(f, "UNKNOWN"),
        }
    }
}

impl std::fmt::Display for AttributeStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AttributeStatus::Ok => write!(f, "OK"),
            AttributeStatus::Warning => write!(f, "WARN"),
            AttributeStatus::Critical => write!(f, "CRIT"),
            AttributeStatus::PreFail => write!(f, "PFAIL"),
        }
    }
}

/// IDs dos atributos SMART críticos
pub const CRITICAL_ATTRS: &[u8] = &[
    5,   // Reallocated_Sector_Ct
    10,  // Spin_Retry_Count
    196, // Reallocated_Event_Count
    197, // Current_Pending_Sector
    198, // Offline_Uncorrectable
];

/// Thresholds de raw value para Warning em atributos críticos
pub fn critical_raw_threshold(attr_id: u8) -> i64 {
    match attr_id {
        5 => 1,   // Qualquer reallocated sector é preocupante
        10 => 1,  // Spin retry
        196 => 5, // Reallocated events > 5
        197 => 1, // Qualquer pending sector
        198 => 1, // Qualquer uncorrectable
        _ => i64::MAX,
    }
}
