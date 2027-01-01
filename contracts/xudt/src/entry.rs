use crate::{
    access,
    error::Error,
    extensions::{self, Operation},
};
use ckb_std::{ckb_constants::Source, error::SysError, high_level::load_cell_capacity};
use core::cmp::Ordering;
use standard_udt_script_utils::{
    amount::collect_group_amount,
    authority::require_authority,
    cells::load_hash_arg,
    meta::{load_current_meta, load_meta},
};
use standard_udt_types::metadata::XudtMeta;

pub fn main() -> Result<(), Error> {
    let meta_type_hash = load_hash_arg(Error::InvalidArgs)?;
    let input_amount = collect_group_amount(Source::GroupInput)?;
    let output_amount = collect_group_amount(Source::GroupOutput)?;

    // An empty output group implies at least one input in this type group.
    // A zero-valued output is still a transfer and requires the usual checks.
    if input_amount == 0 && output_amount == 0 {
        match load_cell_capacity(0, Source::GroupOutput) {
            Err(SysError::IndexOutOfBound) => return Ok(()),
            Err(error) => return Err(error.into()),
            Ok(_) => {}
        }
    }

    match output_amount.cmp(&input_amount) {
        Ordering::Equal => {
            let current =
                load_current_meta::<XudtMeta>(&meta_type_hash)?.ok_or(Error::MetaMissing)?;
            validate_transfer(&meta_type_hash, &current.meta)
        }
        Ordering::Greater => validate_mint(&meta_type_hash),
        Ordering::Less => validate_decrease(&meta_type_hash, output_amount),
    }
}

fn validate_transfer(hash: &[u8; 32], meta: &XudtMeta) -> Result<(), Error> {
    if meta.is_paused() {
        return Err(Error::MetaStateMismatch);
    }
    validate_holders(hash, meta, Operation::Transfer)
}

fn validate_mint(hash: &[u8; 32]) -> Result<(), Error> {
    let Some(current) = load_current_meta::<XudtMeta>(hash)? else {
        // Initial issuance is validated by the newly created Meta.
        load_meta::<XudtMeta>(hash, Source::Output)?.ok_or(Error::MetaMissing)?;
        return Ok(());
    };
    let meta = &current.meta;
    if meta.is_paused() {
        return Err(Error::MetaStateMismatch);
    }
    if meta.is_supply_tracked() {
        if current.source != Source::Input {
            return Err(Error::MetaInputMissing);
        }
    } else {
        require_authority(meta.mint_authority.as_ref())?;
    }
    validate_holders(hash, meta, Operation::Mint)
}

fn validate_decrease(hash: &[u8; 32], output_amount: u128) -> Result<(), Error> {
    match load_meta::<XudtMeta>(hash, Source::Input)? {
        // A tracked Meta input takes precedence even when the entire amount is burned.
        Some(meta) if meta.is_supply_tracked() => {
            validate_holders(hash, &meta, Operation::ProtocolBurn)
        }
        // Full holder destruction needs neither a dependency nor a holder proof.
        _ if output_amount == 0 => Ok(()),
        Some(meta) => validate_transfer(hash, &meta),
        None => {
            let meta = load_meta::<XudtMeta>(hash, Source::CellDep)?.ok_or(Error::MetaMissing)?;
            validate_transfer(hash, &meta)
        }
    }
}

fn validate_holders(hash: &[u8; 32], meta: &XudtMeta, operation: Operation) -> Result<(), Error> {
    access::validate_if_enabled(hash, meta)?;
    extensions::run_extensions(operation, &meta.extensions)
}
