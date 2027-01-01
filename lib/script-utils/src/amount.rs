use ckb_std::{ckb_constants::Source, error::SysError, syscalls};

use crate::error::ScriptError;

const UDT_AMOUNT_LEN: usize = 16;

pub(crate) fn load_cell_amount(index: usize, source: Source) -> Result<Option<u128>, ScriptError> {
    let mut raw = [0u8; UDT_AMOUNT_LEN];
    decode_loaded_amount(syscalls::load_cell_data(&mut raw, 0, index, source), &raw)
}

fn decode_loaded_amount(
    result: Result<usize, SysError>,
    raw: &[u8; UDT_AMOUNT_LEN],
) -> Result<Option<u128>, ScriptError> {
    // A longer cell still fills the buffer with its 16-byte amount prefix.
    let len = match result {
        Ok(len) | Err(SysError::LengthNotEnough(len)) => len,
        Err(SysError::IndexOutOfBound) => return Ok(None),
        Err(_) => return Err(ScriptError::SyscallUnknown),
    };
    if len < UDT_AMOUNT_LEN {
        return Err(ScriptError::AmountEncoding);
    }
    Ok(Some(u128::from_le_bytes(*raw)))
}

pub fn collect_group_amount(source: Source) -> Result<u128, ScriptError> {
    let mut total = 0u128;
    for index in 0.. {
        let Some(amount) = load_cell_amount(index, source)? else {
            break;
        };
        total = total
            .checked_add(amount)
            .ok_or(ScriptError::AmountOverflow)?;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_little_endian_u128_amount() {
        let amount = 0x1122_3344_5566_7788_99aa_bbcc_ddee_ff00u128;

        assert_eq!(
            decode_loaded_amount(Ok(16), &amount.to_le_bytes()),
            Ok(Some(amount))
        );
    }

    #[test]
    fn rejects_amount_data_shorter_than_sixteen_bytes() {
        assert_eq!(
            decode_loaded_amount(Ok(15), &[0u8; 16]),
            Err(ScriptError::AmountEncoding)
        );
    }

    #[test]
    fn only_end_of_group_stops_the_scan() {
        let raw = [0; UDT_AMOUNT_LEN];
        assert_eq!(
            decode_loaded_amount(Err(SysError::IndexOutOfBound), &raw),
            Ok(None)
        );
        assert_eq!(
            decode_loaded_amount(Err(SysError::ItemMissing), &raw),
            Err(ScriptError::SyscallUnknown)
        );
    }

    #[test]
    fn maps_length_not_enough_to_amount_prefix() {
        let amount = 0x1122_3344_5566_7788_99aa_bbcc_ddee_ff00u128;
        let raw = amount.to_le_bytes();

        assert_eq!(
            decode_loaded_amount(Err(SysError::LengthNotEnough(24)), &raw),
            Ok(Some(amount))
        );
        assert_eq!(
            decode_loaded_amount(Err(SysError::LengthNotEnough(15)), &raw),
            Err(ScriptError::AmountEncoding)
        );
    }
}
