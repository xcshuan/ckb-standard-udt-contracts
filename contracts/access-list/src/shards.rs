use ckb_std::{ckb_constants::Source, error::SysError, high_level::load_cell_data};
use standard_udt_script_utils::cells::{is_allowed_state_lock, load_access_list_range};
use standard_udt_types::metadata::{AccessListRange, AccessListShard, AccessMode};

use crate::error::Error;

pub fn validate(input_mode: AccessMode, output_mode: AccessMode) -> Result<(), Error> {
    use AccessMode::Disabled;

    let input = group_coverage(Source::GroupInput)?;
    let output = group_coverage(Source::GroupOutput)?;
    let full = Some(AccessListRange::FULL);
    let valid = match (input_mode, output_mode) {
        (Disabled, Disabled) => false,
        (Disabled, _) => input.is_none() && output == full,
        (_, Disabled) => input == full && output.is_none(),
        (old, new) if old == new => input.is_some() && input == output,
        _ => input == full && output == full,
    };
    if !valid {
        return Err(Error::InvalidShardSet);
    }
    Ok(())
}

/// Keep only the current cell and the accumulated interval. Joining also
/// rejects holes, overlaps, reversed order and any cell following ff..ff.
fn group_coverage(source: Source) -> Result<Option<AccessListRange>, Error> {
    let mut coverage: Option<AccessListRange> = None;
    for index in 0.. {
        // A live input passed this same type script's full output checks at creation.
        // Recheck its header and coverage, but only scan entries for new outputs.
        let loaded = match source {
            Source::GroupInput => load_access_list_range(index, source),
            Source::GroupOutput => load_cell_data(index, source)
                .map(|data| AccessListShard::validated_range(&data).ok()),
            _ => return Err(Error::InvalidArgs),
        };
        let range = match loaded {
            Ok(Some(range)) => range,
            Ok(None) => return Err(Error::InvalidShardData),
            Err(SysError::IndexOutOfBound) => break,
            Err(error) => return Err(error.into()),
        };
        if source == Source::GroupOutput && !is_allowed_state_lock(index)? {
            return Err(Error::InvalidArgs);
        }
        coverage = Some(match coverage {
            None => range,
            Some(previous) => previous.join(range).ok_or(Error::InvalidShardSet)?,
        });
    }
    Ok(coverage)
}
