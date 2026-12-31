#[cfg(feature = "no-std")]
use ckb_std::ckb_types::{core::ScriptHashType, packed::Script};
#[cfg(all(feature = "std", not(feature = "no-std")))]
use ckb_types::{core::ScriptHashType, packed::Script};

mod access_list;
mod authority;
mod codec;
mod config;
mod extension;
mod token;

#[cfg(test)]
mod tests;

pub use access_list::{AccessListProof, AccessListRange, AccessListShard};
pub use authority::{Authority, AuthorityType};
pub use config::{
    access_enabled, is_supply_tracked, paused, validate_sudt_config, validate_xudt_config,
    whitelist_mode, CONFIG_ACCESS_ENABLED, CONFIG_ACCESS_WHITELIST, CONFIG_PAUSED,
    CONFIG_SUPPLY_TRACKED, MAX_ACCESSLIST_ENTRIES, MAX_EXTENSIONS, MAX_METADATA_EXTRA_DATA_BYTES,
    MAX_METADATA_NAME_BYTES, MAX_METADATA_SYMBOL_BYTES, MAX_METADATA_URI_BYTES,
    SUDT_ALLOWED_CONFIG_MASK, XUDT_ALLOWED_CONFIG_MASK,
};
pub use extension::{Extension, ExtensionType};
pub use token::{SudtMeta, XudtMeta};

/// Keep metadata validation and both executable plugin loaders in sync.
pub fn executable_hash_type(script: &Script) -> Result<ScriptHashType, crate::error::Error> {
    match u8::from(script.hash_type()) {
        0 => Ok(ScriptHashType::Data),
        1 => Ok(ScriptHashType::Type),
        2 => Ok(ScriptHashType::Data1),
        4 => Ok(ScriptHashType::Data2),
        _ => Err(crate::error::Error::InvalidScriptHashType),
    }
}
