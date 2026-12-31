use ckb_std::{
    ckb_constants::Source,
    error::SysError,
    high_level::{load_cell_data, load_cell_type_hash, load_script, load_script_hash},
    type_id::check_type_id,
};
use standard_udt_script_utils::{
    cells::bound_type_hash, error::ScriptError, token::sum_token_amount,
};
use standard_udt_types::metadata::{SudtMeta, is_supply_tracked as types_is_supply_tracked};

use crate::{constants::SUDT_CODE_HASH, error::Error};
use standard_udt_script_utils::cells::is_allowed_state_lock;

pub struct MetaGroup {
    pub input: Option<SudtMeta>,
    pub output: Option<SudtMeta>,
    pub meta_type_hash: [u8; 32],
}

pub fn load_meta_group() -> Result<MetaGroup, Error> {
    Ok(MetaGroup {
        input: load_group_meta(Source::GroupInput)?,
        output: load_group_meta(Source::GroupOutput)?,
        meta_type_hash: load_script_hash().map_err(Error::from)?,
    })
}

pub fn validate_type_args() -> Result<(), Error> {
    let script = load_script().map_err(Error::from)?;
    if script.args().raw_data().len() != 32 {
        return Err(Error::InvalidArgs);
    }
    Ok(())
}

pub fn validate_create_type_id() -> Result<(), Error> {
    check_type_id(0, 32).map_err(Error::from)
}

pub fn validate_create(output_meta: &SudtMeta, meta_type_hash: &[u8; 32]) -> Result<(), Error> {
    if is_supply_tracked(output_meta.config_flags) {
        let initial_supply = sum_token_amount(Source::Output, meta_type_hash, &SUDT_CODE_HASH)
            .map_err(map_token_error)?;
        if output_meta.current_supply != initial_supply {
            return Err(Error::InvalidSupply);
        }
    }

    Ok(())
}

pub fn has_bound_sudt_outputs(meta_type_hash: &[u8; 32]) -> Result<bool, Error> {
    let expected = bound_type_hash(meta_type_hash, &SUDT_CODE_HASH);
    let mut index = 0;
    loop {
        match load_cell_type_hash(index, Source::Output) {
            Ok(Some(hash)) if hash == expected => return Ok(true),
            Ok(_) => index += 1,
            Err(SysError::IndexOutOfBound) => return Ok(false),
            Err(error) => return Err(error.into()),
        }
    }
}

fn load_group_meta(source: Source) -> Result<Option<SudtMeta>, Error> {
    let mut found = None;
    let mut index = 0;

    loop {
        match load_cell_data(index, source) {
            Ok(data) => {
                if found.is_some() {
                    return Err(Error::DuplicateMetaCell);
                }
                if source == Source::GroupOutput && !is_allowed_state_lock(index)? {
                    return Err(Error::InvalidArgs);
                }
                found = Some(parse_meta(&data)?);
                index += 1;
            }
            Err(SysError::IndexOutOfBound) => return Ok(found),
            Err(error) => return Err(error.into()),
        }
    }
}

fn parse_meta(data: &[u8]) -> Result<SudtMeta, Error> {
    SudtMeta::from_slice(data).map_err(Error::from)
}

pub fn is_supply_tracked(config_flags: u8) -> bool {
    types_is_supply_tracked(config_flags)
}

fn map_token_error(error: ScriptError) -> Error {
    match error {
        ScriptError::AmountEncoding | ScriptError::AmountOverflow => Error::InvalidSupply,
        ScriptError::SyscallUnknown => Error::SyscallUnknown,
        _ => Error::SyscallUnknown,
    }
}
