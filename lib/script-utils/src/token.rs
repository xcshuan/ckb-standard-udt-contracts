use ckb_std::{ckb_constants::Source, error::SysError, high_level::load_cell_type_hash};

use crate::{
    amount::load_cell_amount,
    cells::bound_type_hash,
    error::ScriptError,
    supply::{classify_supply_delta, SupplyDelta},
};

pub fn sum_token_amount(
    source: Source,
    meta_type_hash: &[u8; 32],
    code_hash: &[u8; 32],
) -> Result<u128, ScriptError> {
    let expected_type_hash = bound_type_hash(meta_type_hash, code_hash);
    sum_amount_by_type_hash(source, &expected_type_hash).map(|total| total.unwrap_or_default())
}

pub struct TokenChanges {
    pub delta: SupplyDelta,
    pub has_cells: bool,
}

pub fn transaction_token_changes(
    meta_type_hash: &[u8; 32],
    code_hash: &[u8; 32],
) -> Result<TokenChanges, ScriptError> {
    let expected_type_hash = bound_type_hash(meta_type_hash, code_hash);
    let input = sum_amount_by_type_hash(Source::Input, &expected_type_hash)?;
    let output = sum_amount_by_type_hash(Source::Output, &expected_type_hash)?;
    Ok(TokenChanges {
        delta: classify_supply_delta(input.unwrap_or_default(), output.unwrap_or_default())?,
        has_cells: input.is_some() || output.is_some(),
    })
}

/// None means no matching cells. A zero-valued cell still counts for mode changes.
fn sum_amount_by_type_hash(
    source: Source,
    expected_type_hash: &[u8; 32],
) -> Result<Option<u128>, ScriptError> {
    let mut total: Option<u128> = None;
    let mut index = 0;

    loop {
        let type_hash = match load_cell_type_hash(index, source) {
            Ok(type_hash) => type_hash,
            Err(SysError::IndexOutOfBound) => return Ok(total),
            Err(_) => return Err(ScriptError::SyscallUnknown),
        };

        if type_hash.as_ref() == Some(expected_type_hash) {
            let amount = load_cell_amount(index, source)?.ok_or(ScriptError::SyscallUnknown)?;
            total = Some(
                total
                    .unwrap_or_default()
                    .checked_add(amount)
                    .ok_or(ScriptError::AmountOverflow)?,
            );
        }

        index += 1;
    }
}
