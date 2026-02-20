use super::attributes::parse_smart_attributes;
use super::backend::SmartBackend;
use super::health::compute_health;
use super::types::SmartData;
use crate::error::{HdError, Result};
use serde_json::Value;
use std::process::Command;

pub struct SmartctlBackend;

impl SmartctlBackend {
    pub fn new() -> Result<Self> {
        // Verifica se smartctl está disponível
        match Command::new("smartctl").arg("--version").output() {
            Ok(_) => Ok(SmartctlBackend),
            Err(_) => Err(HdError::SmartctlNotFound),
        }
    }

    fn run_smartctl(&self, device_path: &str, args: &[&str]) -> Result<Value> {
        let output = Command::new("smartctl")
            .args(args)
            .arg("--json")
            .arg(device_path)
            .output()
            .map_err(|e| HdError::SmartctlError(e.to_string()))?;

        // smartctl retorna exit code com bits significativos,
        // mas o JSON geralmente é válido mesmo com exit != 0
        let stdout = String::from_utf8_lossy(&output.stdout);
        if stdout.is_empty() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(HdError::SmartctlError(
                if stderr.contains("Permission denied")
                    || stderr.contains("Operation not permitted")
                {
                    format!("Permissão negada para {device_path}. Execute com sudo.")
                } else {
                    stderr.to_string()
                },
            ));
        }

        let json: Value = serde_json::from_str(&stdout)?;
        Ok(json)
    }
}

impl SmartBackend for SmartctlBackend {
    fn get_smart_data(&self, device_path: &str) -> Result<SmartData> {
        let json = self.run_smartctl(device_path, &["-a"])?;

        let device_model = json
            .pointer("/model_name")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown")
            .to_string();

        let serial_number = json
            .pointer("/serial_number")
            .and_then(|v| v.as_str())
            .unwrap_or("N/A")
            .to_string();

        let firmware_version = json
            .pointer("/firmware_version")
            .and_then(|v| v.as_str())
            .unwrap_or("N/A")
            .to_string();

        let smart_status_passed = json
            .pointer("/smart_status/passed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let temperature = json
            .pointer("/temperature/current")
            .and_then(|v| v.as_i64());

        let power_on_hours = json
            .pointer("/power_on_time/hours")
            .and_then(|v| v.as_u64());

        let power_cycle_count = json.pointer("/power_cycle_count").and_then(|v| v.as_u64());

        let attributes = parse_smart_attributes(&json);
        let (health, health_score) = compute_health(&attributes, smart_status_passed);

        Ok(SmartData {
            device_model,
            serial_number,
            firmware_version,
            smart_status_passed,
            temperature,
            power_on_hours,
            power_cycle_count,
            attributes,
            health,
            health_score,
        })
    }

    fn get_temperature(&self, device_path: &str) -> Result<Option<i64>> {
        let json = self.run_smartctl(device_path, &["-A"])?;
        Ok(json
            .pointer("/temperature/current")
            .and_then(|v| v.as_i64())
            .or_else(|| {
                // Fallback: busca no atributo 194
                json.pointer("/ata_smart_attributes/table")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| {
                        arr.iter()
                            .find(|a| a.get("id").and_then(|i| i.as_u64()) == Some(194))
                    })
                    .and_then(|a| a.pointer("/raw/value").and_then(|v| v.as_i64()))
            }))
    }
}
