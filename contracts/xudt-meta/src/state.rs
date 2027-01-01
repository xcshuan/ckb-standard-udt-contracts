use ckb_std::{
    ckb_constants::Source,
    error::SysError,
    high_level::{load_cell_data, load_cell_type_hash, load_script, load_script_hash},
    type_id::check_type_id,
};
use standard_udt_script_utils::{
    authority::AuthorityVerifier,
    cells::{bound_type_hash, is_allowed_state_lock},
    error::ScriptError,
    token::sum_token_amount,
};
use standard_udt_types::metadata::{XudtMeta, access_enabled, is_supply_tracked, paused};

use crate::{
    constants::{ACCESS_LIST_CODE_HASH, XUDT_CODE_HASH},
    error::Error,
};

pub struct MetaGroup {
    pub input: Option<XudtMeta>,
    pub output: Option<XudtMeta>,
    pub meta_type_hash: [u8; 32],
}

pub fn load_meta_group() -> Result<MetaGroup, Error> {
    Ok(MetaGroup {
        input: load_group_meta(Source::GroupInput)?,
        output: load_group_meta(Source::GroupOutput)?,
        meta_type_hash: load_script_hash()?,
    })
}

pub fn validate_type_args() -> Result<(), Error> {
    let script = load_script()?;
    if script.args().raw_data().len() != 32 {
        return Err(Error::InvalidArgs);
    }
    Ok(())
}

pub fn validate_create_type_id() -> Result<(), Error> {
    check_type_id(0, 32).map_err(Error::from)
}

fn load_group_meta(source: Source) -> Result<Option<XudtMeta>, Error> {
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
                found = Some(XudtMeta::from_slice(&data)?);
                index += 1;
            }
            Err(SysError::IndexOutOfBound) => return Ok(found),
            Err(error) => return Err(error.into()),
        }
    }
}

pub fn validate_create(output_meta: &XudtMeta, meta_type_hash: &[u8; 32]) -> Result<(), Error> {
    if is_supply_tracked(output_meta.config_flags) {
        let initial_supply = sum_token_amount(Source::Output, meta_type_hash, &XUDT_CODE_HASH)
            .map_err(map_supply_error)?;
        if output_meta.current_supply != initial_supply {
            return Err(Error::InvalidSupply);
        }
    }

    if paused(output_meta.config_flags) {
        AuthorityVerifier::new()
            .require(output_meta.admin_authority.as_ref())
            .map_err(Error::from_authority)?;
    }
    if access_enabled(output_meta.config_flags) {
        require_access_list(meta_type_hash, Source::Output)?;
    }

    Ok(())
}

pub fn has_bound_xudt_cells(meta_type_hash: &[u8; 32]) -> Result<bool, Error> {
    has_bound_cells(
        meta_type_hash,
        &XUDT_CODE_HASH,
        &[Source::Input, Source::Output],
    )
}

pub fn has_bound_xudt_outputs(meta_type_hash: &[u8; 32]) -> Result<bool, Error> {
    has_bound_cells(meta_type_hash, &XUDT_CODE_HASH, &[Source::Output])
}

// One exact type hash match schedules the entire bound access-list group.
// Its script enforces shard coverage, the opposite side and authorization.
pub fn require_access_list(meta_type_hash: &[u8; 32], source: Source) -> Result<(), Error> {
    if has_bound_cells(meta_type_hash, &ACCESS_LIST_CODE_HASH, &[source])? {
        Ok(())
    } else {
        Err(Error::AccessListRequired)
    }
}

fn has_bound_cells(
    meta_type_hash: &[u8; 32],
    code_hash: &[u8; 32],
    sources: &[Source],
) -> Result<bool, Error> {
    let expected = bound_type_hash(meta_type_hash, code_hash);
    for source in sources {
        let mut index = 0;
        loop {
            match load_cell_type_hash(index, *source) {
                Ok(Some(hash)) if hash == expected => return Ok(true),
                Ok(_) => index += 1,
                Err(SysError::IndexOutOfBound) => break,
                Err(error) => return Err(error.into()),
            }
        }
    }
    Ok(false)
}

fn map_supply_error(error: ScriptError) -> Error {
    match error {
        ScriptError::AmountEncoding | ScriptError::AmountOverflow => Error::InvalidSupply,
        ScriptError::SyscallUnknown => Error::SyscallUnknown,
        _ => Error::SyscallUnknown,
    }
}
