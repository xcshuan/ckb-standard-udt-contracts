mod cells;
mod parser;

use ckb_std::high_level::load_script;

use crate::error::Error;

use cells::find_meta_in_source;
use ckb_std::ckb_constants::Source;
use standard_udt_types::metadata::Authority;

pub struct MetaContext {
    pub input_config_flags: Option<u8>,
    pub output_config_flags: Option<u8>,
    pub required_authority: Option<Authority>,
}

pub fn load_meta_type_hash_arg() -> Result<[u8; 32], Error> {
    let script = load_script()?;
    let args = script.args().raw_data();
    if args.len() != 32 {
        return Err(Error::InvalidArgs);
    }

    let mut meta_type_hash = [0u8; 32];
    meta_type_hash.copy_from_slice(&args);
    Ok(meta_type_hash)
}

pub fn load_meta_context(meta_type_hash: &[u8; 32]) -> Result<MetaContext, Error> {
    let input = find_meta_in_source(meta_type_hash, Source::Input)?;
    let output = find_meta_in_source(meta_type_hash, Source::Output)?;
    // CellDep is read-only context for local edits. It cannot supply the missing
    // side of a creation or reclamation transaction.
    let (before, after, authority) = match (input, output) {
        (Some(old), Some(new)) => (
            Some(old.config_flags),
            Some(new.config_flags),
            old.access_authority,
        ),
        (Some(old), None) => (Some(old.config_flags), None, old.admin_authority),
        (None, Some(new)) => (None, Some(new.config_flags), new.access_authority),
        (None, None) => {
            let meta =
                find_meta_in_source(meta_type_hash, Source::CellDep)?.ok_or(Error::MetaMissing)?;
            (
                Some(meta.config_flags),
                Some(meta.config_flags),
                meta.access_authority,
            )
        }
    };
    Ok(MetaContext {
        input_config_flags: before,
        output_config_flags: after,
        required_authority: authority,
    })
}
