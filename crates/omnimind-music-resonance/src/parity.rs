use crate::types::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShadowParity {
    config: ParityConfig,
    production_value: Option<f64>,
    results: Vec<ParityResult>,
}

impl ShadowParity {
    pub fn new(config: ParityConfig) -> Self {
        Self {
            config,
            production_value: None,
            results: Vec::new(),
        }
    }
    
    pub fn compare(&mut self, metric_name: &str, rust_value: f64, py_value: f64, tol: f64) -> ParityResult {
        self.production_value = Some(rust_value);
        
        let abs_diff = (rust_value - py_value).abs();
        let rel_diff = if py_value.abs() > 1e-12 {
            abs_diff / py_value.abs()
        } else {
            abs_diff
        };
        
        let pass = abs_diff <= tol;
        
        let result = ParityResult {
            metric_name: metric_name.to_string(),
            rust_value: rust_value.to_string(),
            py_value: py_value.to_string(),
            abs_diff,
            rel_diff,
            tol,
            pass,
        };
        
        self.results.push(result.clone());
        result
    }
    
    pub fn compare_verdict(&mut self, metric_name: &str, rust_verdict: Verdict, py_verdict: Verdict) -> ParityResult {
        let pass = rust_verdict == py_verdict;
        
        let result = ParityResult {
            metric_name: metric_name.to_string(),
            rust_value: rust_verdict.to_string(),
            py_value: py_verdict.to_string(),
            abs_diff: if pass { 0.0 } else { 1.0 },
            rel_diff: if pass { 0.0 } else { 1.0 },
            tol: 0.0,
            pass,
        };
        
        self.results.push(result.clone());
        result
    }
    
    pub fn production_value(&self) -> Option<f64> {
        self.production_value
    }
    
    pub fn results(&self) -> &[ParityResult] {
        &self.results
    }
    
    pub fn all_passed(&self) -> bool {
        self.results.iter().all(|r| r.pass)
    }
}

pub fn redact(value: &Value, config: &RedactionConfig) -> Value {
    match value {
        Value::String(s) => {
            let mut redacted = s.clone();
            for prefix in &config.private_path_prefixes {
                if redacted.starts_with(prefix) {
                    redacted = "[REDACTED]".to_string();
                    break;
                }
            }
            Value::String(redacted)
        }
        Value::Object(map) => {
            let mut new_map = serde_json::Map::new();
            for (k, v) in map {
                let is_private = config.private_field_names.iter().any(|p| k.contains(p));
                if is_private {
                    new_map.insert(k.clone(), Value::String("[REDACTED]".to_string()));
                } else {
                    new_map.insert(k.clone(), redact(v, config));
                }
            }
            Value::Object(new_map)
        }
        Value::Array(arr) => {
            Value::Array(arr.iter().map(|v| redact(v, config)).collect())
        }
        _ => value.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    
    #[test]
    fn test_shadow_parity_compare() {
        let config = ParityConfig::default();
        let mut parity = ShadowParity::new(config);
        
        let result = parity.compare("test", 1.0, 1.0001, 1e-3);
        assert!(result.pass);
        assert_eq!(parity.production_value(), Some(1.0));
    }
    
    #[test]
    fn test_redact_string() {
        let config = RedactionConfig::default();
        let value = json!("/content/omnimind-native/src/lib.rs");
        let redacted = redact(&value, &config);
        assert_eq!(redacted, json!("[REDACTED]"));
    }
    
    #[test]
    fn test_redact_object() {
        let config = RedactionConfig::default();
        let value = json!({
            "track_path": "/private/track.wav",
            "data": "keep"
        });
        let redacted = redact(&value, &config);
        assert_eq!(redacted["track_path"], json!("[REDACTED]"));
        assert_eq!(redacted["data"], json!("keep"));
    }
}