use crate::error::Error;
use ckb_std::ckb_constants::Source;
use standard_udt_script_utils::{
    amount::collect_group_amount,
    authority::require_authority,
    cells::load_hash_arg,
    meta::{load_current_meta, load_meta},
};
use standard_udt_types::metadata::SudtMeta;

pub fn main() -> Result<(), Error> {
    let meta_type_hash = load_hash_arg(Error::InvalidArgs)?;
    let input_amount = collect_group_amount(Source::GroupInput)?;
    let output_amount = collect_group_amount(Source::GroupOutput)?;
    if output_amount <= input_amount {
        return Ok(());
    }

    let Some(current) = load_current_meta::<SudtMeta>(&meta_type_hash)? else {
        // Initial issuance is validated by the newly created Meta.
        load_meta::<SudtMeta>(&meta_type_hash, Source::Output)?.ok_or(Error::MetaMissing)?;
        return Ok(());
    };

    if !current.meta.is_supply_tracked() {
        return require_authority(current.meta.mint_authority.as_ref()).map_err(Error::from);
    }

    // The consumed Meta verifies both the supply delta and Mint.
    if current.source != Source::Input {
        return Err(Error::MetaInputMissing);
    }
    Ok(())
}
