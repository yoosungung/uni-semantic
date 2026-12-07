//! IR → sql-mcp document emit (strip IR-only fields).
//!
//! Contract: ARCHITECTURE §5.1 — hub keeps `role_playing`; sql-mcp emit strips it.
//! Also strips `snowflake_path` and `unresolved` (absent from sql-mcp schema;
//! `additionalProperties: false`).

use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Msg(String),
}

/// Keys that exist on Universal Semantic IR but must not appear on sql-mcp documents.
const STRIP_KEYS: &[&str] = &["role_playing", "snowflake_path", "unresolved"];

fn strip_ir_only(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for key in STRIP_KEYS {
                map.remove(*key);
            }
            for child in map.values_mut() {
                strip_ir_only(child);
            }
        }
        Value::Array(items) => {
            for child in items {
                strip_ir_only(child);
            }
        }
        _ => {}
    }
}

/// Emit sql-mcp-compatible documents from IR JSON documents (deep clone + strip).
pub fn emit_sql_mcp_documents(docs: &[Value]) -> Result<Vec<Value>, Error> {
    if docs.is_empty() {
        return Err(Error::Msg("no documents to emit".into()));
    }
    let mut out = Vec::with_capacity(docs.len());
    for doc in docs {
        if !doc.is_object() {
            return Err(Error::Msg("each document must be a JSON object".into()));
        }
        let kind = doc
            .get("kind")
            .and_then(|k| k.as_str())
            .ok_or_else(|| Error::Msg("document missing kind".into()))?;
        if kind.is_empty() {
            return Err(Error::Msg("document kind must be non-empty".into()));
        }
        let mut cloned = doc.clone();
        strip_ir_only(&mut cloned);
        out.push(cloned);
    }
    Ok(out)
}

/// NDJSON (one document per line) for batch registration into sql-mcp `/api/meta`.
pub fn emit_sql_mcp_ndjson(docs: &[Value]) -> Result<String, Error> {
    let emitted = emit_sql_mcp_documents(docs)?;
    let mut lines = String::new();
    for doc in emitted {
        lines.push_str(&serde_json::to_string(&doc).map_err(|e| Error::Msg(e.to_string()))?);
        lines.push('\n');
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    fn fixtures_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ir/fixtures/valid")
    }

    fn load_fixture(name: &str) -> Value {
        let path = fixtures_dir().join(name);
        let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    fn contains_key(value: &Value, key: &str) -> bool {
        match value {
            Value::Object(map) => {
                if map.contains_key(key) {
                    return true;
                }
                map.values().any(|v| contains_key(v, key))
            }
            Value::Array(items) => items.iter().any(|v| contains_key(v, key)),
            _ => false,
        }
    }

    #[test]
    fn strips_role_playing_unresolved_keeps_hierarchies() {
        let cube = load_fixture("cube-sales-ext.json");
        assert!(contains_key(&cube, "role_playing"));
        assert!(contains_key(&cube, "unresolved"));
        assert!(contains_key(&cube, "hierarchies"));

        let out = emit_sql_mcp_documents(&[cube]).unwrap();
        assert_eq!(out.len(), 1);
        assert!(!contains_key(&out[0], "role_playing"));
        assert!(!contains_key(&out[0], "unresolved"));
        assert!(contains_key(&out[0], "hierarchies"));
        assert_eq!(out[0]["kind"], "cube");
        assert_eq!(out[0]["name"], "sales_ext");
        assert_eq!(out[0]["hierarchies"][0]["name"], "order_date_h");
        // fact without unresolved remains
        let facts = out[0]["facts"].as_array().unwrap();
        assert!(facts.iter().any(|f| f["name"] == "sale_amount"));
        assert!(facts.iter().any(|f| f["name"] == "dax_margin"));
        assert!(!facts.iter().any(|f| f.get("unresolved").is_some()));
    }

    #[test]
    fn strips_snowflake_path_from_view_joins() {
        let view = load_fixture("view-orders_region_snowflake.json");
        assert!(contains_key(&view, "snowflake_path"));

        let out = emit_sql_mcp_documents(&[view]).unwrap();
        assert!(!contains_key(&out[0], "snowflake_path"));
        assert_eq!(out[0]["kind"], "view");
        assert_eq!(out[0]["joins"][0]["left"], "orders");
        assert_eq!(out[0]["joins"][0]["right"], "region");
        assert_eq!(out[0]["joins"][0]["relationship"], "many_to_one");
    }

    #[test]
    fn preserves_hierarchy_only_cube() {
        let cube = load_fixture("cube-sales-hierarchy.json");
        let out = emit_sql_mcp_documents(&[cube]).unwrap();
        assert!(contains_key(&out[0], "hierarchies"));
        assert!(!contains_key(&out[0], "role_playing"));
        assert_eq!(out[0]["hierarchies"][0]["levels"], json!(["country", "region", "city"]));
    }

    #[test]
    fn batch_and_ndjson() {
        let docs = vec![
            load_fixture("cube-sales-ext.json"),
            load_fixture("view-orders_region_snowflake.json"),
        ];
        let out = emit_sql_mcp_documents(&docs).unwrap();
        assert_eq!(out.len(), 2);
        assert!(!contains_key(&out[0], "role_playing"));
        assert!(!contains_key(&out[1], "snowflake_path"));

        let ndjson = emit_sql_mcp_ndjson(&docs).unwrap();
        let lines: Vec<_> = ndjson.lines().filter(|l| !l.is_empty()).collect();
        assert_eq!(lines.len(), 2);
        let parsed: Value = serde_json::from_str(lines[0]).unwrap();
        assert!(!contains_key(&parsed, "role_playing"));
    }

    #[test]
    fn empty_input_errors() {
        let err = emit_sql_mcp_documents(&[]).unwrap_err();
        assert!(err.to_string().contains("no documents"));
    }

    #[test]
    fn missing_kind_errors() {
        let err = emit_sql_mcp_documents(&[json!({"name": "x"})]).unwrap_err();
        assert!(err.to_string().contains("kind"));
    }
}
