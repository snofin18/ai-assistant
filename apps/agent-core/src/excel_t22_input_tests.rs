//! Open/write input-validation tests for the private Excel T2.2 handlers.

use super::*;

#[test]
fn test_open_writable_returns_exact_projection_and_rejects_second_open() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(Arc::clone(&clock));
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let path_text = workbook.path_text()?;
    let result = handlers.open_writable(&context, &open_arguments(&path_text)?)?;
    assert_eq!(
        keys_of(&result)?,
        BTreeSet::from([
            "expires_at_utc",
            "fingerprint",
            "fingerprint_scope",
            "previous_fingerprint",
            "session_id",
            "session_opened",
            "workbook",
        ])
    );
    assert!(result.is_untrusted());
    let data = result
        .data()
        .as_object()
        .ok_or_else(|| test_error("open result must be an object"))?;
    assert_eq!(
        data.get("session_opened").and_then(Value::as_bool),
        Some(true)
    );
    assert_eq!(
        data.get("fingerprint_scope").and_then(Value::as_str),
        Some("workbook_file")
    );
    assert_eq!(data.get("fingerprint"), data.get("previous_fingerprint"));
    assert_eq!(handlers.active_session_count()?, 1);
    assert_eq!(control.calls()?, vec!["start_and_open_writable".to_owned()]);

    let second = handlers.open_writable(&context, &open_arguments(&path_text)?);
    assert_eq!(
        second.err().map(|error| error.code()),
        Some(ErrorCode::TargetUnresponsive)
    );
    assert_eq!(control.calls()?.len(), 1);
    Ok(())
}

#[test]
fn test_open_writable_rejects_bad_path_and_cleans_up_post_open_drift() -> TestResult {
    let clock = test_clock();
    let (handlers, control) = make_handler_with_control(Arc::clone(&clock));
    let workbook = TestWorkbook::new()?;
    let context = call_context()?;
    let bad_path = workbook.path.with_extension("csv");
    let bad_result = handlers.open_writable(
        &context,
        &open_arguments(
            bad_path
                .to_str()
                .ok_or_else(|| test_error("bad path is not UTF-8"))?,
        )?,
    );
    assert_eq!(
        bad_result.err().map(|error| error.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );
    let relative_result = handlers.open_writable(&context, &open_arguments("relative/book.xlsx")?);
    assert_eq!(
        relative_result.err().map(|error| error.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );
    assert!(control.calls()?.is_empty());

    control.state()?.flags.insert(FakeFlag::DriftOnOpen);
    let drift_result = handlers.open_writable(&context, &open_arguments(&workbook.path_text()?)?);
    assert_eq!(
        drift_result.err().map(|error| error.code()),
        Some(ErrorCode::VerifyFailed)
    );
    assert_eq!(handlers.active_session_count()?, 0);
    assert_eq!(control.phase()?, None);
    assert_eq!(
        control.calls()?,
        vec![
            "start_and_open_writable".to_owned(),
            "close".to_owned(),
            "shutdown".to_owned(),
        ]
    );
    Ok(())
}

#[test]
fn test_write_and_save_validates_exact_input_bounds() -> TestResult {
    let clock = test_clock();
    let handlers = make_handler(clock);
    let context = call_context()?;
    let token = "excel-t22-session-token-0000000000000001";
    let unknown = object_from(&json!({
        "session_id": token,
        "range": a1_sheet1(),
        "scalar": {"kind": "text", "value": "ok"},
        "extra": true,
    }))?;
    assert_eq!(
        handlers
            .write_and_save(&context, &unknown)
            .err()
            .map(|e| e.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );
    for scalar in [
        json!({"kind": "text", "value": "=1+1"}),
        json!({"kind": "text", "value": "  \u{200B}+1"}),
        json!({"kind": "boolean", "value": true, "extra": false}),
        json!({"kind": "text"}),
    ] {
        let args = write_arguments(token, &a1_sheet1(), &scalar)?;
        assert_eq!(
            handlers
                .write_and_save(&context, &args)
                .err()
                .map(|e| e.code()),
            Some(ErrorCode::ToolInvalidArgs)
        );
    }
    let oversized = json!({
        "kind": "a1",
        "worksheet": {"kind": "name", "value": "Sheet1"},
        "start_row": 1,
        "start_column": 1,
        "end_row": 65,
        "end_column": 65,
    });
    let oversized_args = write_arguments(token, &oversized, &json!({"kind": "blank"}))?;
    assert_eq!(
        handlers
            .write_and_save(&context, &oversized_args)
            .err()
            .map(|error| error.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );
    let missing_scope = json!({"kind": "named_range", "name": "SalesData"});
    let missing_scope_args = write_arguments(token, &missing_scope, &json!({"kind": "blank"}))?;
    assert_eq!(
        handlers
            .write_and_save(&context, &missing_scope_args)
            .err()
            .map(|error| error.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );
    Ok(())
}

#[test]
fn test_write_and_save_rejects_short_token_and_oversized_or_extra_input() -> TestResult {
    let clock = test_clock();
    let handlers = make_handler(clock);
    let context = call_context()?;
    let token = "excel-t22-session-token-0000000000000001";
    let short_token = write_arguments("short-token", &a1_sheet1(), &json!({"kind": "blank"}))?;
    assert_eq!(
        handlers
            .write_and_save(&context, &short_token)
            .err()
            .map(|error| error.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );
    let oversized_text = json!({
        "kind": "text",
        "value": "a".repeat(MAX_RANGE_PAYLOAD_BYTES + 1),
    });
    let oversized_text_args = write_arguments(token, &a1_sheet1(), &oversized_text)?;
    assert_eq!(
        handlers
            .write_and_save(&context, &oversized_text_args)
            .err()
            .map(|error| error.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );
    let range_with_extra = json!({
        "kind": "a1",
        "worksheet": {"kind": "name", "value": "Sheet1"},
        "start_row": 1,
        "start_column": 1,
        "end_row": 1,
        "end_column": 1,
        "extra": true,
    });
    let range_with_extra_args =
        write_arguments(token, &range_with_extra, &json!({"kind": "blank"}))?;
    assert_eq!(
        handlers
            .write_and_save(&context, &range_with_extra_args)
            .err()
            .map(|error| error.code()),
        Some(ErrorCode::ToolInvalidArgs)
    );
    Ok(())
}
