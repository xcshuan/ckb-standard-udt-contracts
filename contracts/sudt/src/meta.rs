use ckb_std::{ckb_constants::Source, high_level::load_script};
use standard_udt_script_utils::{
    amount,
    authority::check_authority,
    error::ScriptError,
    meta::{find_current_meta, load_unique_meta},
};
use standard_udt_types::metadata::{SudtMeta, is_supply_tracked};

use crate::error::Error;

pub fn load_meta_type_hash_arg() -> Result<[u8; 32], Error> {
    let script = load_script()?;
    let args = script.args().raw_data();
    if args.len() != 32 {
        return Err(Error::InvalidArgs);
    }
    let mut hash = [0; 32];
    hash.copy_from_slice(&args);
    Ok(hash)
}

pub fn collect_group_amount(source: Source) -> Result<u128, Error> {
    amount::collect_group_amount(source).map_err(|error| match error {
        ScriptError::AmountEncoding => Error::AmountEncoding,
        ScriptError::AmountOverflow => Error::AmountOverflow,
        _ => Error::SyscallUnknown,
    })
}

pub fn validate_mint(meta_type_hash: &[u8; 32]) -> Result<(), Error> {
    let current = find_current_meta(|source| find_meta_in_source(meta_type_hash, source))?;
    let Some(current) = current else {
        // Initial issuance is validated by the newly created Meta.
        find_meta_in_source(meta_type_hash, Source::Output)?.ok_or(Error::MetaMissing)?;
        return Ok(());
    };

    if is_supply_tracked(current.meta.config_flags) {
        // The consumed Meta verifies the mint authority and the supply delta.
        return match current.source {
            Source::Input => Ok(()),
            _ => Err(Error::MetaInputMissing),
        };
    }

    let authority = current
        .meta
        .mint_authority
        .as_ref()
        .ok_or(Error::AuthorityMissing)?;
    match check_authority(authority) {
        Ok(true) => Ok(()),
        Ok(false) | Err(ScriptError::AuthorityFailed) => Err(Error::AuthorityFailed),
        Err(ScriptError::InvalidAuthority) => Err(Error::InvalidMetaData),
        Err(_) => Err(Error::SyscallUnknown),
    }
}

fn find_meta_in_source(
    meta_type_hash: &[u8; 32],
    source: Source,
) -> Result<Option<SudtMeta>, Error> {
    let Some(data) = load_unique_meta(meta_type_hash, source, Error::MetaNotUnique, Error::from)?
    else {
        return Ok(None);
    };
    Ok(Some(SudtMeta::from_slice(&data)?))
}
