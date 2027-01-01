use crate::{error::Error, lifecycle};
use standard_udt_script_utils::meta::load_meta_group;
use standard_udt_types::metadata::SudtMeta;

pub fn main() -> Result<(), Error> {
    let group = load_meta_group::<SudtMeta>()?;

    match (group.input.as_ref(), group.output.as_ref()) {
        (None, Some(output)) => lifecycle::validate_create(output, &group.meta_type_hash),
        (Some(input), Some(output)) => {
            lifecycle::validate_update(input, output, &group.meta_type_hash)
        }
        (Some(input), None) => lifecycle::validate_destroy(input, &group.meta_type_hash),
        (None, None) => Err(Error::InvalidArgs),
    }
}
