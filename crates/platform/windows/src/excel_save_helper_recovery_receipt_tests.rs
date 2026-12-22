//! Unit tests for exact recovery save-receipt validation.

use assistant_platform_api::PlatformResult;

use crate::cdp::{JsonValue, encode, object, parse, string, unsigned};

use super::*;

const REQUEST_ID: &str = "save-request";
const WORKBOOK_PATH: &str = r"C:\work\book.xlsx";

fn digest(byte: char) -> String {
    format!("sha256:{}", byte.to_string().repeat(64))
}

fn valid_receipt() -> RecoverySaveReceipt {
    RecoverySaveReceipt {
        receipt_id: REQUEST_ID.to_owned(),
        workbook_path: WORKBOOK_PATH.to_owned(),
        resolved_range: RecoveryResolvedRange::A1 {
            worksheet: RecoveryWorksheet::Name("Sheet1".to_owned()),
            a1_address: "$A$1:$B$2".to_owned(),
            rows: 2,
            columns: 2,
            cell_count: 4,
        },
        scalar_kind: "text".to_owned(),
        scalar_readback_verified: true,
        workbook_fingerprint_before: digest('b'),
        workbook_fingerprint_after: digest('c'),
        pre_file_sha256: digest('a'),
        post_file_sha256: digest('d'),
        shadow_id: "a".repeat(64),
        shadow_file_sha256: digest('a'),
        value2_sha256: digest('e'),
        formula_sha256: digest('f'),
        saved_at_utc: 1_796_890_000,
    }
}

fn assert_receipt_rejected(receipt: &RecoverySaveReceipt) {
    let value = encode_recovery_save_receipt_for_tests(receipt);
    assert!(parse_recovery_save_receipt(&value, REQUEST_ID, WORKBOOK_PATH).is_err());
}

fn encode_resolved_range(range: &RecoveryResolvedRange) -> JsonValue {
    match range {
        RecoveryResolvedRange::A1 {
            worksheet,
            a1_address,
            rows,
            columns,
            cell_count,
        } => object([
            ("kind", string("a1")),
            ("worksheet", encode_worksheet(worksheet)),
            ("a1_address", string(a1_address.clone())),
            ("rows", unsigned(u64::from(*rows))),
            ("columns", unsigned(u64::from(*columns))),
            ("cell_count", unsigned(u64::from(*cell_count))),
        ]),
        RecoveryResolvedRange::NamedRange {
            name,
            scope,
            a1_address,
            rows,
            columns,
            cell_count,
        } => object([
            ("kind", string("named_range")),
            ("name", string(name.clone())),
            ("scope", encode_scope(scope)),
            ("a1_address", string(a1_address.clone())),
            ("rows", unsigned(u64::from(*rows))),
            ("columns", unsigned(u64::from(*columns))),
            ("cell_count", unsigned(u64::from(*cell_count))),
        ]),
    }
}

fn encode_worksheet(worksheet: &RecoveryWorksheet) -> JsonValue {
    match worksheet {
        RecoveryWorksheet::Name(name) => {
            object([("kind", string("name")), ("value", string(name.clone()))])
        }
        RecoveryWorksheet::Ordinal(ordinal) => object([
            ("kind", string("ordinal")),
            ("value", unsigned(u64::from(*ordinal))),
        ]),
    }
}

fn encode_scope(scope: &RecoveryNamedScope) -> JsonValue {
    match scope {
        RecoveryNamedScope::Workbook => object([("kind", string("workbook"))]),
        RecoveryNamedScope::Worksheet(name) => object([
            ("kind", string("worksheet")),
            ("value", string(name.clone())),
        ]),
    }
}

/// Encode a valid receipt fixture as canonical JSON for round-trip tests.
///
/// This pure test helper has no side effects and is idempotent for one receipt.
pub fn encode_recovery_save_receipt_for_tests(receipt: &RecoverySaveReceipt) -> JsonValue {
    object([
        ("receipt_id", string(receipt.receipt_id.clone())),
        ("workbook_path", string(receipt.workbook_path.clone())),
        (
            "resolved_range",
            encode_resolved_range(&receipt.resolved_range),
        ),
        ("scalar_kind", string(receipt.scalar_kind.clone())),
        (
            "scalar_readback_verified",
            JsonValue::Bool(receipt.scalar_readback_verified),
        ),
        (
            "workbook_fingerprint_before",
            string(receipt.workbook_fingerprint_before.clone()),
        ),
        (
            "workbook_fingerprint_after",
            string(receipt.workbook_fingerprint_after.clone()),
        ),
        ("pre_file_sha256", string(receipt.pre_file_sha256.clone())),
        ("post_file_sha256", string(receipt.post_file_sha256.clone())),
        ("shadow_id", string(receipt.shadow_id.clone())),
        (
            "shadow_file_sha256",
            string(receipt.shadow_file_sha256.clone()),
        ),
        ("value2_sha256", string(receipt.value2_sha256.clone())),
        ("formula_sha256", string(receipt.formula_sha256.clone())),
        ("saved_at_utc", unsigned(receipt.saved_at_utc)),
    ])
}

#[test]
fn test_recovery_save_receipt_round_trips_a1_and_named_range() -> PlatformResult<()> {
    let a1 = valid_receipt();
    let encoded = encode_recovery_save_receipt_for_tests(&a1);
    assert_eq!(
        parse_recovery_save_receipt(&encoded, REQUEST_ID, WORKBOOK_PATH)?,
        a1
    );

    let mut named = valid_receipt();
    named.resolved_range = RecoveryResolvedRange::NamedRange {
        name: "SalesData".to_owned(),
        scope: RecoveryNamedScope::Worksheet("Sheet1".to_owned()),
        a1_address: "$C$3:$D$4".to_owned(),
        rows: 2,
        columns: 2,
        cell_count: 4,
    };
    let encoded = encode_recovery_save_receipt_for_tests(&named);
    assert_eq!(
        parse_recovery_save_receipt(&encoded, REQUEST_ID, WORKBOOK_PATH)?,
        named
    );
    Ok(())
}

#[test]
fn test_recovery_save_receipt_rejects_binding_and_digest_drift() {
    let receipt = valid_receipt();
    let encoded = encode_recovery_save_receipt_for_tests(&receipt);
    assert!(parse_recovery_save_receipt(&encoded, "other", WORKBOOK_PATH).is_err());
    assert!(parse_recovery_save_receipt(&encoded, REQUEST_ID, r"C:\work\other.xlsx").is_err());

    let mut drifted = receipt.clone();
    drifted.shadow_file_sha256 = digest('9');
    assert_receipt_rejected(&drifted);

    let mut drifted = receipt.clone();
    drifted.scalar_readback_verified = false;
    assert_receipt_rejected(&drifted);

    let mut drifted = receipt.clone();
    drifted.scalar_kind = "formula".to_owned();
    assert_receipt_rejected(&drifted);

    let mut drifted = receipt.clone();
    drifted.shadow_id = "../escape".to_owned();
    assert_receipt_rejected(&drifted);

    let mut drifted = receipt;
    drifted.formula_sha256 = "sha256:ABCDEF".to_owned();
    assert_receipt_rejected(&drifted);
}

#[test]
fn test_recovery_save_receipt_rejects_range_and_shape_drift() -> PlatformResult<()> {
    let mut receipt = valid_receipt();
    receipt.resolved_range = RecoveryResolvedRange::A1 {
        worksheet: RecoveryWorksheet::Ordinal(1),
        a1_address: "$A$1:$B$2".to_owned(),
        rows: 3,
        columns: 2,
        cell_count: 6,
    };
    assert_receipt_rejected(&receipt);

    receipt.resolved_range = RecoveryResolvedRange::A1 {
        worksheet: RecoveryWorksheet::Name("Sheet1".to_owned()),
        a1_address: "$A$1:$B$2049".to_owned(),
        rows: 2_049,
        columns: 2,
        cell_count: 4_098,
    };
    assert_receipt_rejected(&receipt);

    receipt.resolved_range = RecoveryResolvedRange::NamedRange {
        name: String::new(),
        scope: RecoveryNamedScope::Workbook,
        a1_address: "$A$1".to_owned(),
        rows: 1,
        columns: 1,
        cell_count: 1,
    };
    assert_receipt_rejected(&receipt);

    receipt.resolved_range = RecoveryResolvedRange::A1 {
        worksheet: RecoveryWorksheet::Name("Sheet1".to_owned()),
        a1_address: "$A$01".to_owned(),
        rows: 1,
        columns: 1,
        cell_count: 1,
    };
    assert_receipt_rejected(&receipt);

    let valid = valid_receipt();
    let encoded = encode(&encode_recovery_save_receipt_for_tests(&valid));
    let extra = encoded.replace(
        "\"receipt_id\":\"save-request\"",
        "\"receipt_id\":\"save-request\",\"unexpected\":1",
    );
    let value = parse(extra.as_bytes())?;
    assert!(parse_recovery_save_receipt(&value, REQUEST_ID, WORKBOOK_PATH).is_err());
    Ok(())
}
