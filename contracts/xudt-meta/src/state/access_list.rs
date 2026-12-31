use ckb_std::{ckb_constants::Source, error::SysError, high_level::load_cell_type_hash};
use standard_udt_types::metadata::AccessListRange;

use crate::{constants::ACCESS_LIST_CODE_HASH, error::Error};
use standard_udt_script_utils::cells::{bound_type_hash, load_access_list_range};

pub fn has_full_domain_access_list_inputs(meta_type_hash: &[u8; 32]) -> Result<bool, Error> {
    has_full_domain_access_list_cells(meta_type_hash, Source::Input)
}

pub fn has_full_domain_access_list_outputs(meta_type_hash: &[u8; 32]) -> Result<bool, Error> {
    has_full_domain_access_list_cells(meta_type_hash, Source::Output)
}

pub fn has_bound_access_list_outputs(meta_type_hash: &[u8; 32]) -> Result<bool, Error> {
    has_bound_access_list_cells(meta_type_hash, Source::Output)
}

fn has_bound_access_list_cells(meta_type_hash: &[u8; 32], source: Source) -> Result<bool, Error> {
    let expected_type_hash = bound_type_hash(meta_type_hash, &ACCESS_LIST_CODE_HASH);
    let mut index = 0;

    loop {
        match load_cell_type_hash(index, source) {
            Ok(Some(type_hash)) if type_hash == expected_type_hash => return Ok(true),
            Ok(_) => index += 1,
            Err(SysError::IndexOutOfBound) => return Ok(false),
            Err(error) => return Err(error.into()),
        }
    }
}

fn has_full_domain_access_list_cells(
    meta_type_hash: &[u8; 32],
    source: Source,
) -> Result<bool, Error> {
    let mut coverage: Option<AccessListRange> = None;
    let expected_type_hash = bound_type_hash(meta_type_hash, &ACCESS_LIST_CODE_HASH);
    let mut index = 0;

    loop {
        match load_cell_type_hash(index, source) {
            Ok(Some(type_hash)) if type_hash == expected_type_hash => {
                // Bound inputs and outputs run access-list, which validates the entries.
                let range =
                    load_access_list_range(index, source)?.ok_or(Error::AccessListRequired)?;
                coverage = Some(match coverage {
                    None => range,
                    Some(previous) => previous.join(range).ok_or(Error::AccessListRequired)?,
                });
                index += 1;
            }
            Ok(_) => index += 1,
            Err(SysError::IndexOutOfBound) => break,
            Err(error) => return Err(error.into()),
        }
    }

    Ok(coverage == Some(AccessListRange::FULL))
}
