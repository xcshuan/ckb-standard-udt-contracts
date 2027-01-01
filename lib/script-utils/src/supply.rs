use ckb_std::{ckb_constants::Source, error::SysError, high_level::load_cell_type_hash};

use crate::{amount::load_cell_amount, cells::bound_type_hash, error::ScriptError};

pub fn sum_token_amount(
    source: Source,
    meta_type_hash: &[u8; 32],
    code_hash: &[u8; 32],
) -> Result<u128, ScriptError> {
    let type_hash = bound_type_hash(meta_type_hash, code_hash);
    Ok(sum_amount_by_type_hash(source, &type_hash)?.unwrap_or(0))
}

pub struct TokenAmounts {
    input: Option<u128>,
    output: Option<u128>,
}

pub fn transaction_token_amounts(
    meta_type_hash: &[u8; 32],
    code_hash: &[u8; 32],
) -> Result<TokenAmounts, ScriptError> {
    let type_hash = bound_type_hash(meta_type_hash, code_hash);
    Ok(TokenAmounts {
        input: sum_amount_by_type_hash(Source::Input, &type_hash)?,
        output: sum_amount_by_type_hash(Source::Output, &type_hash)?,
    })
}

impl TokenAmounts {
    /// A zero-valued cell still counts for access mode changes.
    pub fn has_cells(&self) -> bool {
        self.input.is_some() || self.output.is_some()
    }

    pub fn expected_supply(&self, current_supply: u128) -> Result<u128, ScriptError> {
        let input = self.input.unwrap_or(0);
        let output = self.output.unwrap_or(0);
        // Apply only the net change. Adding all outputs first could overflow.
        if output >= input {
            current_supply
                .checked_add(output - input)
                .ok_or(ScriptError::SupplyOverflow)
        } else {
            current_supply
                .checked_sub(input - output)
                .ok_or(ScriptError::SupplyUnderflow)
        }
    }
}

/// None means no matching cells, distinct from a sum of zero.
fn sum_amount_by_type_hash(
    source: Source,
    expected_type_hash: &[u8; 32],
) -> Result<Option<u128>, ScriptError> {
    let mut total = None;
    for index in 0.. {
        match load_cell_type_hash(index, source) {
            Ok(Some(hash)) if &hash == expected_type_hash => {}
            Ok(_) => continue,
            Err(SysError::IndexOutOfBound) => break,
            Err(_) => return Err(ScriptError::SyscallUnknown),
        }
        let amount = load_cell_amount(index, source)?.ok_or(ScriptError::SyscallUnknown)?;
        let sum = total
            .unwrap_or(0u128)
            .checked_add(amount)
            .ok_or(ScriptError::AmountOverflow)?;
        total = Some(sum);
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_only_the_net_change() {
        let amounts = TokenAmounts {
            input: Some(10),
            output: Some(25),
        };
        assert_eq!(amounts.expected_supply(100), Ok(115));
        let amounts = TokenAmounts {
            input: Some(25),
            output: Some(10),
        };
        assert_eq!(amounts.expected_supply(100), Ok(85));
        let amounts = TokenAmounts {
            input: Some(u128::MAX),
            output: Some(u128::MAX),
        };
        assert_eq!(amounts.expected_supply(u128::MAX), Ok(u128::MAX));
    }

    #[test]
    fn zero_amount_and_absent_cells_have_different_presence() {
        let empty = TokenAmounts {
            input: None,
            output: None,
        };
        assert!(!empty.has_cells());
        assert_eq!(empty.expected_supply(10), Ok(10));
        for amounts in [
            TokenAmounts {
                input: Some(0),
                output: None,
            },
            TokenAmounts {
                input: None,
                output: Some(0),
            },
        ] {
            assert!(amounts.has_cells());
            assert_eq!(amounts.expected_supply(10), Ok(10));
        }
    }

    #[test]
    fn rejects_supply_overflow_and_underflow() {
        let mint = TokenAmounts {
            input: None,
            output: Some(1),
        };
        let burn = TokenAmounts {
            input: Some(1),
            output: None,
        };
        assert_eq!(
            mint.expected_supply(u128::MAX),
            Err(ScriptError::SupplyOverflow)
        );
        assert_eq!(burn.expected_supply(0), Err(ScriptError::SupplyUnderflow));
    }
}
