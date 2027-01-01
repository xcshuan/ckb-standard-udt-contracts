use crate::{
    constants::XUDT_CODE_HASH,
    error::Error,
    state::{has_bound_xudt_cells, has_bound_xudt_outputs, require_access_list},
};
use ckb_std::ckb_constants::Source;
use standard_udt_script_utils::{
    authority::AuthorityVerifier, error::ScriptError, supply::apply_supply_delta,
    token::transaction_token_changes,
};
use standard_udt_types::metadata::{
    XudtMeta, access_enabled, is_supply_tracked, paused, whitelist_mode,
};

pub fn validate_update(
    input: &XudtMeta,
    output: &XudtMeta,
    meta_type_hash: &[u8; 32],
) -> Result<(), Error> {
    if supply_mode_changed(input.config_flags, output.config_flags) {
        return Err(Error::ImmutableSupplyMode);
    }

    if input.max_supply != output.max_supply {
        return Err(Error::ImmutableMaxSupply);
    }

    if input.decimals != output.decimals {
        return Err(Error::ImmutableDecimals);
    }

    let tracked_presence = if is_supply_tracked(output.config_flags) {
        Some(validate_supply_delta(
            input.current_supply,
            output.current_supply,
            meta_type_hash,
        )?)
    } else {
        None
    };

    let mut verifier = AuthorityVerifier::new();
    let admin = input.admin_authority.as_ref();
    if input.admin_authority != output.admin_authority
        || paused(input.config_flags) != paused(output.config_flags)
        || input.extensions != output.extensions
        || input == output
    {
        verifier.require(admin).map_err(Error::from_authority)?;
    }
    verifier
        .require_role_changes(
            admin,
            &[
                (&input.mint_authority, &output.mint_authority),
                (&input.metadata_authority, &output.metadata_authority),
                (&input.access_authority, &output.access_authority),
            ],
        )
        .map_err(Error::from_authority)?;

    if input.name != output.name
        || input.symbol != output.symbol
        || input.uri != output.uri
        || input.extra_data != output.extra_data
    {
        verifier
            .require(input.metadata_authority.as_ref())
            .map_err(Error::from_authority)?;
    }

    if input.current_supply != output.current_supply {
        verifier
            .require(input.mint_authority.as_ref())
            .map_err(Error::from_authority)?;
    }

    validate_access_mode_transition(input, output, meta_type_hash, tracked_presence)
}

pub fn validate_destroy(input: &XudtMeta, meta_type_hash: &[u8; 32]) -> Result<(), Error> {
    if !is_supply_tracked(input.config_flags) || input.current_supply != 0 {
        return Err(Error::InvalidSupply);
    }

    if has_bound_xudt_outputs(meta_type_hash)? {
        return Err(Error::InvalidSupply);
    }

    if access_enabled(input.config_flags) {
        require_access_list(meta_type_hash, Source::Input)?;
    }

    let mut verifier = AuthorityVerifier::new();
    verifier
        .require(input.admin_authority.as_ref())
        .map_err(Error::from_authority)
}

fn validate_supply_delta(
    input_supply: u128,
    output_supply: u128,
    meta_type_hash: &[u8; 32],
) -> Result<bool, Error> {
    let changes =
        transaction_token_changes(meta_type_hash, &XUDT_CODE_HASH).map_err(map_supply_error)?;
    let expected = apply_supply_delta(input_supply, changes.delta).map_err(map_supply_error)?;
    if output_supply == expected {
        Ok(changes.has_cells)
    } else {
        Err(Error::InvalidSupply)
    }
}

fn map_supply_error(error: ScriptError) -> Error {
    match error {
        ScriptError::AmountEncoding
        | ScriptError::AmountOverflow
        | ScriptError::SupplyOverflow
        | ScriptError::SupplyUnderflow => Error::InvalidSupply,
        ScriptError::SyscallUnknown => Error::SyscallUnknown,
        _ => Error::SyscallUnknown,
    }
}

fn validate_access_mode_transition(
    input: &XudtMeta,
    output: &XudtMeta,
    meta_type_hash: &[u8; 32],
    tracked_presence: Option<bool>,
) -> Result<(), Error> {
    let input_enabled = access_enabled(input.config_flags);
    let output_enabled = access_enabled(output.config_flags);
    let input_whitelist = whitelist_mode(input.config_flags);
    let output_whitelist = whitelist_mode(output.config_flags);

    if input_enabled == output_enabled && input_whitelist == output_whitelist {
        return Ok(());
    }

    let has_tokens = match tracked_presence {
        Some(present) => present,
        None => has_bound_xudt_cells(meta_type_hash)?,
    };
    if has_tokens {
        return Err(Error::AccessModeTokenCells);
    }

    // Enabling creates shards. Switching modes or disabling consumes them.
    let source = if input_enabled {
        Source::Input
    } else {
        Source::Output
    };
    require_access_list(meta_type_hash, source)
}

fn supply_mode_changed(input_flags: u8, output_flags: u8) -> bool {
    is_supply_tracked(input_flags) != is_supply_tracked(output_flags)
}
