#![allow(dead_code)]

use std::path::PathBuf;

/// The committed test vectors the TypeScript package generated.
pub fn vectors() -> serde_json::Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../crypto/vectors/v1.json");
    let text = std::fs::read_to_string(&path).expect("vectors file is readable");
    serde_json::from_str(&text).expect("vectors file is JSON")
}
