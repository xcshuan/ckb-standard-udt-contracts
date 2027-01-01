use ckb_testtool::{
    ckb_error::Error,
    ckb_script::{ScriptError, TransactionScriptError},
    ckb_types::{
        core::{Cycle, TransactionView},
        packed::Script,
    },
    context::Context,
};
use std::{env, fs, path::Path};

pub const MAX_CYCLES: u64 = 10_000_000;

pub fn verify_and_dump_failed_tx(
    context: &Context,
    tx: &TransactionView,
    max_cycles: u64,
) -> Result<Cycle, Error> {
    let result = context.verify_tx(tx, max_cycles);
    if result.is_err() && env::var("DUMP_FAILED_TXS").as_deref() == Ok("1") {
        if let Err(err) = dump_tx(context, tx) {
            eprintln!("Failed to dump tx {:#x}: {err}", tx.hash());
        }
    }
    result
}

fn dump_tx(context: &Context, tx: &TransactionView) -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("failed_txs");
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("0x{:x}.json", tx.hash()));
    let json = serde_json::to_string_pretty(&context.dump_tx(tx)?)?;
    fs::write(&path, json)?;
    println!("Failed tx written to {}", path.display());
    Ok(())
}

#[track_caller]
pub fn expect_tx_pass(context: &Context, tx: &TransactionView) {
    verify_and_dump_failed_tx(context, tx, MAX_CYCLES).expect("tx should pass");
}

#[track_caller]
fn script_failure(context: &Context, tx: &TransactionView) -> TransactionScriptError {
    let err = verify_and_dump_failed_tx(context, tx, MAX_CYCLES).expect_err("tx should fail");
    let Some(failure) = err.root_cause().downcast_ref::<TransactionScriptError>() else {
        panic!("expected a script error, got {err}");
    };
    failure.clone()
}

#[track_caller]
pub fn expect_input_type_failure(
    context: &Context,
    tx: &TransactionView,
    index: usize,
    script: &Script,
    code: i8,
) {
    let expected = ScriptError::validation_failure(script, code).input_type_script(index);
    assert_eq!(script_failure(context, tx), expected);
}

#[track_caller]
pub fn expect_tx_fail_with_code(context: &Context, tx: &TransactionView, code: i8) {
    expect_tx_fail_with_any_code(context, tx, &[code]);
}

#[track_caller]
pub fn expect_tx_fail_with_any_code(context: &Context, tx: &TransactionView, codes: &[i8]) {
    let failure = script_failure(context, tx);
    let ScriptError::ValidationFailure(_, code) = failure.script_error() else {
        panic!("expected a validation failure, got {failure}");
    };
    assert!(
        codes.contains(code),
        "expected one of {codes:?}, got {failure}"
    );
}
