// Shared by both GPUI Companions. Linux reports usable KiB, not fitted RAM.
use serde_json::Value;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct ConnectionRam(Arc<Mutex<Option<&'static str>>>);

fn label(info: &Value) -> &'static str {
    match info["mem_total_kb"].as_u64() {
        Some(24576..=32768) => "32 MB RAM",
        Some(57344..=65536) => "64 MB RAM",
        _ => "RAM unknown",
    }
}

impl ConnectionRam {
    pub fn read<E>(
        &self,
        status: &Value,
        legacy: impl FnOnce() -> Result<Value, E>,
    ) -> Result<&'static str, E> {
        if status.get("mem_total_kb").is_some()
            || status["role"] != "admin"
            || status["auth_enabled"] == false
        {
            return Ok(label(status));
        }
        let mut cache = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(value) = *cache {
            return Ok(value);
        }
        *cache = Some("RAM unknown");
        let value = label(&legacy()?);
        *cache = Some(value);
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn usable_memory_only() {
        for (kb, expected) in [
            (24575, "RAM unknown"),
            (24576, "32 MB RAM"),
            (32768, "32 MB RAM"),
            (32769, "RAM unknown"),
            (57343, "RAM unknown"),
            (57344, "64 MB RAM"),
            (65536, "64 MB RAM"),
            (65537, "RAM unknown"),
        ] {
            let status = json!({"role":"admin","mem_total_kb":kb});
            assert_eq!(
                ConnectionRam::default().read::<()>(&status, || panic!()),
                Ok(expected)
            );
        }
        for status in [
            json!({"role":"user","mem_free_kb":31000,"total_kb":60000}),
            json!({"role":"admin","mem_total_kb":null}),
            json!({"role":"admin","auth_enabled":false}),
        ] {
            assert_eq!(
                ConnectionRam::default().read::<()>(&status, || panic!()),
                Ok("RAM unknown")
            );
        }
    }

    #[test]
    fn legacy_is_scoped_to_one_connection_and_admin() {
        let first = ConnectionRam::default();
        let admin = json!({"role":"admin"});
        assert_eq!(
            first.read::<()>(&admin, || Ok(json!({"mem_total_kb":30000}))),
            Ok("32 MB RAM")
        );
        assert_eq!(
            first.clone().read::<()>(&admin, || panic!()),
            Ok("32 MB RAM")
        );
        assert_eq!(
            first.read::<()>(&json!({"role":"user"}), || panic!()),
            Ok("RAM unknown")
        );
        let second = ConnectionRam::default();
        assert_eq!(second.read(&admin, || Err(401)), Err(401));
        assert_eq!(second.read::<()>(&admin, || panic!()), Ok("RAM unknown"));
    }
}
