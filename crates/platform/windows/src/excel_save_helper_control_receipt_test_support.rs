//! Shared fake-executor receipt fixture for TASK-461 control tests.

use super::*;

pub(super) fn valid_save_receipt_json(request_id: &str, workbook_path: &str) -> String {
    let pre_digest = format!("sha256:{}", "a".repeat(64));
    encode(&object([
        ("receipt_id", string(request_id.to_owned())),
        ("workbook_path", string(workbook_path.to_owned())),
        (
            "resolved_range",
            object([
                ("kind", string("a1")),
                (
                    "worksheet",
                    object([("kind", string("name")), ("value", string("Sheet1"))]),
                ),
                ("a1_address", string("$A$1")),
                ("rows", unsigned(1)),
                ("columns", unsigned(1)),
                ("cell_count", unsigned(1)),
            ]),
        ),
        ("scalar_kind", string("text")),
        ("scalar_readback_verified", JsonValue::Bool(true)),
        (
            "workbook_fingerprint_before",
            string(format!("sha256:{}", "b".repeat(64))),
        ),
        (
            "workbook_fingerprint_after",
            string(format!("sha256:{}", "c".repeat(64))),
        ),
        ("pre_file_sha256", string(pre_digest.clone())),
        (
            "post_file_sha256",
            string(format!("sha256:{}", "d".repeat(64))),
        ),
        ("shadow_id", string("task-461-shadow-id")),
        ("shadow_file_sha256", string(pre_digest)),
        (
            "value2_sha256",
            string(format!("sha256:{}", "e".repeat(64))),
        ),
        (
            "formula_sha256",
            string(format!("sha256:{}", "f".repeat(64))),
        ),
        ("saved_at_utc", unsigned(1_796_890_000)),
    ]))
}
