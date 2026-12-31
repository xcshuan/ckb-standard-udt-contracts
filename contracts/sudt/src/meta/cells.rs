use ckb_std::{ckb_constants::Source, high_level::load_script};

use crate::{error::Error, meta::parser::parse_meta};
use standard_udt_script_utils::{amount, error::ScriptError};
use standard_udt_types::metadata::SudtMeta;

pub(crate) type CurrentMeta = standard_udt_script_utils::meta::CurrentMeta<SudtMeta>;

pub fn load_meta_type_hash_arg() -> Result<[u8; 32], Error> {
    let script = load_script().map_err(Error::from)?;
    let args = script.args().raw_data();
    if args.len() != 32 {
        return Err(Error::InvalidArgs);
    }

    let mut meta_type_hash = [0u8; 32];
    meta_type_hash.copy_from_slice(&args);
    Ok(meta_type_hash)
}

pub fn collect_group_amount(source: Source) -> Result<u128, Error> {
    amount::collect_group_amount(source).map_err(map_amount_error)
}

pub(crate) fn find_current_meta(meta_type_hash: &[u8; 32]) -> Result<Option<CurrentMeta>, Error> {
    standard_udt_script_utils::meta::find_current_meta(|source| {
        find_meta_in_source(meta_type_hash, source)
    })
}

pub(crate) fn find_meta_in_source(
    meta_type_hash: &[u8; 32],
    source: Source,
) -> Result<Option<SudtMeta>, Error> {
    standard_udt_script_utils::meta::load_unique_meta(
        meta_type_hash,
        source,
        Error::MetaNotUnique,
        Error::from,
    )?
    .map(|data| parse_meta(&data))
    .transpose()
}

fn map_amount_error(error: ScriptError) -> Error {
    match error {
        ScriptError::AmountEncoding => Error::AmountEncoding,
        ScriptError::AmountOverflow => Error::AmountOverflow,
        ScriptError::SyscallUnknown => Error::SyscallUnknown,
        _ => Error::SyscallUnknown,
    }
}
