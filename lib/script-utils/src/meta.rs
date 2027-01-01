use ckb_std::{
    ckb_constants::Source,
    error::SysError,
    high_level::{load_cell_capacity, load_cell_data, load_cell_type_hash, load_script_hash},
};
use standard_udt_types::error::Error as TypesError;

use crate::cells::{is_allowed_state_lock, load_hash_arg};

#[derive(Debug)]
pub enum MetaError {
    Syscall(SysError),
    Decode(TypesError),
    InvalidArgs,
    Duplicate,
}

impl From<SysError> for MetaError {
    fn from(error: SysError) -> Self {
        Self::Syscall(error)
    }
}

/// A consumer must reject duplicate matches before decoding the first one.
pub fn load_meta<T>(hash: &[u8; 32], source: Source) -> Result<Option<T>, MetaError>
where
    T: for<'a> TryFrom<&'a [u8], Error = TypesError>,
{
    let mut found = None;
    for index in 0.. {
        match load_cell_type_hash(index, source) {
            Ok(Some(candidate)) if &candidate == hash => {
                if found.is_some() {
                    return Err(MetaError::Duplicate);
                }
                found = Some(load_cell_data(index, source)?);
            }
            Ok(_) => {}
            Err(SysError::IndexOutOfBound) => break,
            Err(error) => return Err(error.into()),
        }
    }
    let Some(data) = found else {
        return Ok(None);
    };
    let meta = T::try_from(data.as_slice()).map_err(MetaError::Decode)?;
    Ok(Some(meta))
}

pub struct CurrentMeta<T> {
    pub meta: T,
    pub source: Source,
}

/// Only an absent input permits a CellDep lookup. Input errors propagate immediately.
pub fn load_current_meta<T>(hash: &[u8; 32]) -> Result<Option<CurrentMeta<T>>, MetaError>
where
    T: for<'a> TryFrom<&'a [u8], Error = TypesError>,
{
    for source in [Source::Input, Source::CellDep] {
        if let Some(meta) = load_meta(hash, source)? {
            return Ok(Some(CurrentMeta { meta, source }));
        }
    }
    Ok(None)
}

pub struct MetaGroup<T> {
    pub input: Option<T>,
    pub output: Option<T>,
    pub meta_type_hash: [u8; 32],
}

pub fn load_meta_group<T>() -> Result<MetaGroup<T>, MetaError>
where
    T: for<'a> TryFrom<&'a [u8], Error = TypesError>,
{
    load_hash_arg(MetaError::InvalidArgs)?;
    Ok(MetaGroup {
        input: load_group_side(Source::GroupInput)?,
        output: load_group_side(Source::GroupOutput)?,
        meta_type_hash: load_script_hash()?,
    })
}

fn load_group_side<T>(source: Source) -> Result<Option<T>, MetaError>
where
    T: for<'a> TryFrom<&'a [u8], Error = TypesError>,
{
    let data = match load_cell_data(0, source) {
        Ok(data) => data,
        Err(SysError::IndexOutOfBound) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if source == Source::GroupOutput && !is_allowed_state_lock(0)? {
        return Err(MetaError::InvalidArgs);
    }
    // The group owner validates its first cell before checking for a second.
    let meta = T::try_from(data.as_slice()).map_err(MetaError::Decode)?;
    match load_cell_capacity(1, source) {
        Err(SysError::IndexOutOfBound) => Ok(Some(meta)),
        Ok(_) => Err(MetaError::Duplicate),
        Err(error) => Err(error.into()),
    }
}
