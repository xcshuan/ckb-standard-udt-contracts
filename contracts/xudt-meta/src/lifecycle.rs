#[path = "../../meta_governance.rs"]
mod governance;

use crate::{
    constants::{ACCESS_LIST_CODE_HASH, XUDT_CODE_HASH},
    error::Error,
};
use ckb_std::{ckb_constants::Source, type_id::check_type_id};
use standard_udt_script_utils::{
    authority::{AuthorityVerifier, require_authority},
    cells::has_bound_cells,
    supply::{sum_token_amount, transaction_token_amounts},
};
use standard_udt_types::metadata::{AccessMode, XudtMeta};

pub fn validate_create(output: &XudtMeta, meta_type_hash: &[u8; 32]) -> Result<(), Error> {
    check_type_id(0, 32)?;
    if output.is_supply_tracked() {
        let initial_supply = sum_token_amount(Source::Output, meta_type_hash, &XUDT_CODE_HASH)?;
        if output.current_supply != initial_supply {
            return Err(Error::InvalidSupply);
        }
    }

    if output.is_paused() {
        require_authority(output.admin_authority.as_ref())?;
    }

    if output.access_mode()? != AccessMode::Disabled {
        require_access_list(meta_type_hash, Source::Output)?;
    }

    Ok(())
}

pub fn validate_update(
    input: &XudtMeta,
    output: &XudtMeta,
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

    // A tracked update already scans both sides. Reuse its presence result
    // for mode changes, including groups whose token amount is zero.
    let tracked_presence = if input.is_supply_tracked() {
        let amounts = transaction_token_amounts(meta_type_hash, &XUDT_CODE_HASH)?;
        let expected_supply = amounts.expected_supply(input.current_supply)?;
        if output.current_supply != expected_supply {
            return Err(Error::InvalidSupply);
        }
        Some(amounts.has_cells())
    } else {
        None
    };

    let mut verifier = AuthorityVerifier::default();
    let admin = input.admin_authority.as_ref();
    if input.admin_authority != output.admin_authority
        || input.is_paused() != output.is_paused()
        || input.extensions != output.extensions
        || input == output
    {
        verifier.require(admin)?;
    }
    governance::require_role_changes(
        &mut verifier,
        admin,
        &[
            (&input.mint_authority, &output.mint_authority),
            (&input.metadata_authority, &output.metadata_authority),
            (&input.access_authority, &output.access_authority),
        ],
    )?;

    if input.display_changed(output) {
        verifier.require(input.metadata_authority.as_ref())?;
    }

    if input.current_supply != output.current_supply {
        verifier.require(input.mint_authority.as_ref())?;
    }

    validate_access_mode_transition(input, output, meta_type_hash, tracked_presence)
}

pub fn validate_destroy(input: &XudtMeta, meta_type_hash: &[u8; 32]) -> Result<(), Error> {
    if !input.is_supply_tracked() || input.current_supply != 0 {
        return Err(Error::InvalidSupply);
    }

    if has_bound_cells(meta_type_hash, &XUDT_CODE_HASH, &[Source::Output])? {
        return Err(Error::InvalidSupply);
    }

    if input.access_mode()? != AccessMode::Disabled {
        require_access_list(meta_type_hash, Source::Input)?;
    }

    require_authority(input.admin_authority.as_ref())?;
    Ok(())
}

fn validate_access_mode_transition(
    input: &XudtMeta,
    output: &XudtMeta,
    meta_type_hash: &[u8; 32],
    tracked_presence: Option<bool>,
) -> Result<(), Error> {
    let before = input.access_mode()?;
    if before == output.access_mode()? {
        return Ok(());
    }

    let has_tokens = match tracked_presence {
        Some(present) => present,
        None => has_bound_cells(
            meta_type_hash,
            &XUDT_CODE_HASH,
            &[Source::Input, Source::Output],
        )?,
    };
    if has_tokens {
        return Err(Error::AccessModeTokenCells);
    }

    // Enabling creates shards. Switching modes or disabling consumes them.
    let source = if before != AccessMode::Disabled {
        Source::Input
    } else {
        Source::Output
    };
    require_access_list(meta_type_hash, source)
}

// One exact type hash match schedules the entire bound access-list group.
// Its script enforces shard coverage, the opposite side and authorization.
fn require_access_list(meta_type_hash: &[u8; 32], source: Source) -> Result<(), Error> {
    if has_bound_cells(meta_type_hash, &ACCESS_LIST_CODE_HASH, &[source])? {
        Ok(())
    } else {
        Err(Error::AccessListRequired)
    }
}
