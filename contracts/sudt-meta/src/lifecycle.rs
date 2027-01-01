#[path = "../../meta_governance.rs"]
mod governance;

use crate::{constants::SUDT_CODE_HASH, error::Error};
use ckb_std::{ckb_constants::Source, type_id::check_type_id};
use standard_udt_script_utils::{
    authority::{AuthorityVerifier, require_authority},
    cells::has_bound_cells,
    supply::{sum_token_amount, transaction_token_amounts},
};
use standard_udt_types::metadata::SudtMeta;

pub fn validate_create(output: &SudtMeta, meta_type_hash: &[u8; 32]) -> Result<(), Error> {
    check_type_id(0, 32)?;
    if output.is_supply_tracked() {
        let initial_supply = sum_token_amount(Source::Output, meta_type_hash, &SUDT_CODE_HASH)?;
        if output.current_supply != initial_supply {
            return Err(Error::InvalidSupply);
        }
    }

    Ok(())
}

pub fn validate_update(
    input: &SudtMeta,
    output: &SudtMeta,
    meta_type_hash: &[u8; 32],
) -> Result<(), Error> {
    if input.is_supply_tracked() != output.is_supply_tracked() {
        return Err(Error::ImmutableSupplyMode);
    }

    if input.max_supply != output.max_supply {
        return Err(Error::ImmutableMaxSupply);
    }

    if input.decimals != output.decimals {
        return Err(Error::ImmutableDecimals);
    }

    if output.is_supply_tracked() {
        let amounts = transaction_token_amounts(meta_type_hash, &SUDT_CODE_HASH)?;
        let expected_supply = amounts.expected_supply(input.current_supply)?;
        if output.current_supply != expected_supply {
            return Err(Error::InvalidSupply);
        }
    }

    let mut verifier = AuthorityVerifier::default();
    let admin = input.admin_authority.as_ref();
    if input.admin_authority != output.admin_authority || input == output {
        verifier.require(admin)?;
    }
    governance::require_role_changes(
        &mut verifier,
        admin,
        &[
            (&input.mint_authority, &output.mint_authority),
            (&input.metadata_authority, &output.metadata_authority),
        ],
    )?;

    if input.display_changed(output) {
        verifier.require(input.metadata_authority.as_ref())?;
    }

    if input.current_supply != output.current_supply {
        verifier.require(input.mint_authority.as_ref())?;
    }

    Ok(())
}

pub fn validate_destroy(input: &SudtMeta, meta_type_hash: &[u8; 32]) -> Result<(), Error> {
    if !input.is_supply_tracked() || input.current_supply != 0 {
        return Err(Error::InvalidSupply);
    }

    if has_bound_cells(meta_type_hash, &SUDT_CODE_HASH, &[Source::Output])? {
        return Err(Error::InvalidSupply);
    }

    require_authority(input.admin_authority.as_ref())?;
    Ok(())
}
