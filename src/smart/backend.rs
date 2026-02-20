use super::types::SmartData;
use crate::error::Result;

pub trait SmartBackend {
    fn get_smart_data(&self, device_path: &str) -> Result<SmartData>;
    fn get_temperature(&self, device_path: &str) -> Result<Option<i64>>;
}
