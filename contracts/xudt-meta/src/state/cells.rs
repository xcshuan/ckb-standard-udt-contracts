use ckb_std::{
    ckb_constants::Source,
    error::SysError,
    high_level::{load_cell_data, load_script, load_script_hash},
    type_id::check_type_id,
};

use crate::{error::Error, state::parser::parse_meta};
use standard_udt_script_utils::cells::is_allowed_state_lock;
use standard_udt_types::metadata::XudtMeta;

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
                found = Some(parse_meta(&data)?);
                index += 1;
            }
            Err(SysError::IndexOutOfBound) => return Ok(found),
            Err(error) => return Err(error.into()),
        }
    }
}
