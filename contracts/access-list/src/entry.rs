use crate::{error::Error, shards};
use ckb_std::ckb_constants::Source;
use standard_udt_script_utils::{
    authority::require_authority, cells::load_hash_arg, meta::load_meta,
};
use standard_udt_types::metadata::{AccessMode, XudtMeta};

pub fn main() -> Result<(), Error> {
    let meta_type_hash = load_hash_arg(Error::InvalidArgs)?;
    let input = load_meta::<XudtMeta>(&meta_type_hash, Source::Input)?;
    let output = load_meta::<XudtMeta>(&meta_type_hash, Source::Output)?;

    let (input_mode, output_mode, authority) = match (input, output) {
        (None, Some(new)) => (
            AccessMode::Disabled,
            new.access_mode()?,
            new.access_authority,
        ),
        (Some(old), Some(new)) => (old.access_mode()?, new.access_mode()?, old.access_authority),
        (Some(old), None) => (
            old.access_mode()?,
            AccessMode::Disabled,
            old.admin_authority,
        ),
        // Only local shard edits use a CellDep. It cannot fill a missing Meta side.
        (None, None) => {
            let meta = load_meta::<XudtMeta>(&meta_type_hash, Source::CellDep)?
                .ok_or(Error::MetaMissing)?;
            let mode = meta.access_mode()?;
            (mode, mode, meta.access_authority)
        }
    };

    shards::validate(input_mode, output_mode)?;
    require_authority(authority.as_ref())?;
    Ok(())
}
