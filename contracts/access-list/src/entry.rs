use crate::{
    error::Error,
    meta::{load_meta_context, load_meta_type_hash_arg},
    mode::AccessMode,
    shards::{group_coverage, validate_shards_for_modes},
};
use ckb_std::ckb_constants::Source;
use standard_udt_script_utils::{authority::AuthorityVerifier, error::ScriptError};

pub fn main() -> Result<(), Error> {
    let meta_type_hash = load_meta_type_hash_arg()?;
    let meta_context = load_meta_context(&meta_type_hash)?;
    let input_shards = group_coverage(Source::GroupInput)?;
    let output_shards = group_coverage(Source::GroupOutput)?;

    let input_mode = match meta_context.input_config_flags {
        Some(flags) => AccessMode::from_flags(flags)?,
        None => AccessMode::Disabled,
    };
    let output_mode = match meta_context.output_config_flags {
        Some(flags) => AccessMode::from_flags(flags)?,
        None => AccessMode::Disabled,
    };
    validate_shards_for_modes(input_mode, output_mode, input_shards, output_shards)?;

    AuthorityVerifier::new()
        .require(meta_context.required_authority.as_ref())
        .map_err(map_script_error)
}

fn map_script_error(error: ScriptError) -> Error {
    match error {
        ScriptError::AuthorityMissing => Error::AuthorityMissing,
        ScriptError::AuthorityFailed => Error::AuthorityFailed,
        ScriptError::InvalidAuthority => Error::InvalidMetaData,
        ScriptError::SyscallUnknown => Error::SyscallUnknown,
        _ => Error::SyscallUnknown,
    }
}
