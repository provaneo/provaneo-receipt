//! The field registry and the JSON Schema must describe the same fields.
//!
//! The registry is what other people generate tables from, and a field that the schema
//! declares while the registry omits it disappears from every one of those tables without
//! anything going wrong. That is how four signature members and six anchor members came to
//! be published in the schema and in no row of the registry.

use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;

fn schema_dir(name: &str) -> Value {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../schema/");
    let text =
        fs::read_to_string(format!("{root}{name}")).unwrap_or_else(|e| panic!("{name}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The convention, stated here because a count is not a rule and the next person needs the
/// rule: every leaf the schema declares has a row of its own, except the members of array
/// items and of anything whose shape comes from a reference, which are represented by the
/// field that holds them. So `/invocation/chain` is one row and its hops are not, and
/// `/anchor/inclusion_proof` is one row and the parts of the proof are not.
///
/// An object with members of its own contributes its members; anything else contributes
/// itself, which is that convention in code.
fn leaves(prefix: &str, node: &Value, out: &mut BTreeSet<String>) {
    match node.get("properties").and_then(Value::as_object) {
        Some(members) => {
            for (name, child) in members {
                leaves(&format!("{prefix}/{name}"), child, out);
            }
        }
        None => {
            out.insert(prefix.to_string());
        }
    }
}

#[test]
fn the_registry_names_every_field_the_schema_declares() {
    let mut declared = BTreeSet::new();
    leaves("", &schema_dir("receipt-v1.schema.json"), &mut declared);

    let registry = schema_dir("field-registry.json");
    let listed: BTreeSet<String> = registry["fields"]
        .as_array()
        .expect("fields")
        .iter()
        .map(|f| f["path"].as_str().expect("path").to_string())
        .collect();

    let missing: Vec<_> = declared.difference(&listed).collect();
    let unknown: Vec<_> = listed.difference(&declared).collect();
    assert!(
        missing.is_empty() && unknown.is_empty(),
        "the registry and the schema disagree.\n  in the schema, not in the registry: {missing:?}\n  in the registry, not in the schema: {unknown:?}"
    );
}

#[test]
fn every_field_says_what_it_does_not_assert() {
    let registry = schema_dir("field-registry.json");
    let silent: Vec<&str> = registry["fields"]
        .as_array()
        .expect("fields")
        .iter()
        .filter(|f| {
            f.get("does_not_assert")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .is_empty()
        })
        .map(|f| f["path"].as_str().expect("path"))
        .collect();
    assert!(
        silent.is_empty(),
        "every field carries the limit of what a reader may conclude from it; these do not: {silent:?}"
    );
}
