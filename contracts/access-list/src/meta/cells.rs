use ckb_std::ckb_constants::Source;

use crate::error::Error;

use super::parser::parse_meta;
use standard_udt_types::metadata::XudtMeta;

pub(super) fn find_meta_in_source(
    meta_type_hash: &[u8; 32],
    source: Source,
) -> Result<Option<XudtMeta>, Error> {
    standard_udt_script_utils::meta::load_unique_meta(
        meta_type_hash,
        source,
        Error::MetaNotUnique,
        Error::from,
    )?
    .map(|data| parse_meta(&data))
    .transpose()
}
