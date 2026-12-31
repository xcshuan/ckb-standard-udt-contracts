use ckb_std::{ckb_constants::Source, error::SysError, high_level::load_cell_data};
use standard_udt_types::metadata::{AccessListRange, AccessListShard};

use crate::{error::Error, mode::AccessMode};

/// Keep only the current cell and the accumulated interval. Joining also
/// rejects holes, overlaps, reversed order and any cell following ff..ff.
pub fn group_coverage(source: Source) -> Result<Option<AccessListRange>, Error> {
    let mut coverage: Option<AccessListRange> = None;
    let mut index = 0;
    loop {
        match load_cell_data(index, source) {
            Ok(data) => {
                let range =
                    AccessListShard::validated_range(&data).map_err(|_| Error::InvalidShardData)?;
                coverage = Some(match coverage {
                    None => range,
                    Some(previous) => previous.join(range).ok_or(Error::InvalidShardSet)?,
                });
                index += 1;
            }
            Err(SysError::IndexOutOfBound) => return Ok(coverage),
            Err(error) => return Err(error.into()),
        }
    }
}

pub fn validate_shards_for_modes(
    input_mode: AccessMode,
    output_mode: AccessMode,
    input: Option<AccessListRange>,
    output: Option<AccessListRange>,
) -> Result<(), Error> {
    use AccessMode::Disabled;
    let full = Some(AccessListRange::FULL);
    let valid = match (input_mode, output_mode) {
        (Disabled, Disabled) => false,
        (Disabled, _) => input.is_none() && output == full,
        (_, Disabled) => input == full && output.is_none(),
        (old, new) if old == new => input.is_some() && input == output,
        _ => input == full && output == full,
    };
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidShardSet)
    }
}
