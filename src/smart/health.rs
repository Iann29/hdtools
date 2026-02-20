use super::types::{AttributeStatus, HealthStatus, SmartAttribute, CRITICAL_ATTRS};

pub fn compute_health(
    attributes: &[SmartAttribute],
    smart_status_passed: bool,
) -> (HealthStatus, u8) {
    if !smart_status_passed {
        return (HealthStatus::Critical, 0);
    }

    let mut score: f64 = 100.0;
    let mut has_critical = false;
    let mut has_warning = false;

    for attr in attributes {
        match attr.status {
            AttributeStatus::Critical | AttributeStatus::PreFail => {
                has_critical = true;
                score -= 30.0;
            }
            AttributeStatus::Warning => {
                has_warning = true;
                score -= 10.0;
            }
            AttributeStatus::Ok => {}
        }

        // Penaliza baseado em raw values de atributos críticos
        if CRITICAL_ATTRS.contains(&attr.id) && attr.raw_value > 0 {
            let penalty = match attr.id {
                5 => (attr.raw_value as f64 * 0.5).min(25.0), // Reallocated
                197 => (attr.raw_value as f64 * 1.0).min(25.0), // Pending
                198 => (attr.raw_value as f64 * 1.5).min(30.0), // Uncorrectable
                10 => (attr.raw_value as f64 * 2.0).min(20.0), // Spin retry
                _ => (attr.raw_value as f64 * 0.3).min(15.0),
            };
            score -= penalty;
        }

        // Penaliza proximidade de threshold
        if attr.threshold > 0 && attr.value > attr.threshold {
            let margin = (attr.value - attr.threshold) as f64;
            if margin < 20.0 {
                score -= (20.0 - margin) * 0.5;
            }
        }
    }

    let score = score.clamp(0.0, 100.0) as u8;

    let health = if has_critical || score < 30 {
        HealthStatus::Critical
    } else if has_warning || score < 70 {
        HealthStatus::Warning
    } else {
        HealthStatus::Good
    };

    (health, score)
}
