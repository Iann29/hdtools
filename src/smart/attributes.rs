use super::types::{critical_raw_threshold, AttributeStatus, SmartAttribute, CRITICAL_ATTRS};
use serde_json::Value;

pub fn parse_smart_attributes(json: &Value) -> Vec<SmartAttribute> {
    let table = match json
        .pointer("/ata_smart_attributes/table")
        .and_then(|v| v.as_array())
    {
        Some(t) => t,
        None => return Vec::new(),
    };

    table
        .iter()
        .filter_map(|attr| {
            let id = attr.get("id")?.as_u64()? as u8;
            let name = attr.get("name")?.as_str()?.to_string();
            let value = attr.get("value")?.as_u64()? as u8;
            let worst = attr.get("worst")?.as_u64()? as u8;
            let threshold = attr.pointer("/thresh")?.as_u64()? as u8;
            let raw_value = attr.pointer("/raw/value")?.as_i64()?;

            let flags = attr
                .pointer("/flags/string")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let status = evaluate_attribute(id, value, threshold, raw_value);

            Some(SmartAttribute {
                id,
                name,
                value,
                worst,
                threshold,
                raw_value,
                flags,
                status,
            })
        })
        .collect()
}

fn evaluate_attribute(id: u8, value: u8, threshold: u8, raw_value: i64) -> AttributeStatus {
    // Se value <= threshold, é pre-fail
    if threshold > 0 && value <= threshold {
        return AttributeStatus::PreFail;
    }

    // Atributo crítico?
    if CRITICAL_ATTRS.contains(&id) {
        let warn_threshold = critical_raw_threshold(id);
        if raw_value >= warn_threshold * 10 {
            return AttributeStatus::Critical;
        }
        if raw_value >= warn_threshold {
            return AttributeStatus::Warning;
        }
    }

    // Proximidade do threshold (< 15% margem)
    if threshold > 0 {
        let margin = value.saturating_sub(threshold);
        if margin < 15 {
            return AttributeStatus::Warning;
        }
    }

    AttributeStatus::Ok
}
