use alloc::vec::Vec;

use crate::molecule::prelude::{Builder, Entity, Reader};

use crate::{error::Error, generated};

use super::{
    authority::{pack_authority_opt, unpack_authority_opt, Authority},
    config::{
        validate_max_supply, validate_sudt_config, validate_xudt_config, AccessMode,
        MAX_METADATA_EXTRA_DATA_BYTES, MAX_METADATA_NAME_BYTES, MAX_METADATA_SYMBOL_BYTES,
        MAX_METADATA_URI_BYTES,
    },
    extension::{pack_extension_vec, unpack_extension_vec, Extension},
};

#[derive(Clone, Debug, PartialEq)]
pub struct SudtMeta {
    pub config_flags: u8,
    pub decimals: u8,
    pub current_supply: u128,
    pub max_supply: Option<u128>,
    pub admin_authority: Option<Authority>,
    pub mint_authority: Option<Authority>,
    pub metadata_authority: Option<Authority>,
    pub name: Vec<u8>,
    pub symbol: Vec<u8>,
    pub uri: Vec<u8>,
    pub extra_data: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct XudtMeta {
    pub config_flags: u8,
    pub decimals: u8,
    pub current_supply: u128,
    pub max_supply: Option<u128>,
    pub admin_authority: Option<Authority>,
    pub mint_authority: Option<Authority>,
    pub metadata_authority: Option<Authority>,
    pub access_authority: Option<Authority>,
    pub extensions: Vec<Extension>,
    pub name: Vec<u8>,
    pub symbol: Vec<u8>,
    pub uri: Vec<u8>,
    pub extra_data: Vec<u8>,
}

impl SudtMeta {
    pub fn is_supply_tracked(&self) -> bool {
        super::is_supply_tracked(self.config_flags)
    }

    pub fn display_changed(&self, other: &Self) -> bool {
        self.name != other.name
            || self.symbol != other.symbol
            || self.uri != other.uri
            || self.extra_data != other.extra_data
    }

    pub fn from_slice(data: &[u8]) -> Result<Self, Error> {
        Self::try_from(data)
    }

    pub fn to_molecule(&self) -> Result<generated::metadata::SudtMeta, Error> {
        validate_sudt_config(self.config_flags, self.current_supply)?;
        validate_max_supply(self.config_flags, self.current_supply, self.max_supply)?;
        validate_metadata_sizes(&self.name, &self.symbol, &self.uri, &self.extra_data)?;
        Ok(generated::metadata::SudtMeta::new_builder()
            .config_flags(self.config_flags.into())
            .decimals(self.decimals.into())
            .current_supply(pack_u128(self.current_supply))
            .max_supply(pack_max_supply(self.max_supply))
            .admin_authority(pack_authority_opt(&self.admin_authority)?)
            .mint_authority(pack_authority_opt(&self.mint_authority)?)
            .metadata_authority(pack_authority_opt(&self.metadata_authority)?)
            .name(pack_bytes(&self.name))
            .symbol(pack_bytes(&self.symbol))
            .uri(pack_bytes(&self.uri))
            .extra_data(pack_bytes(&self.extra_data))
            .build())
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        Ok(self.to_molecule()?.as_slice().to_vec())
    }
}

impl TryFrom<&[u8]> for SudtMeta {
    type Error = Error;

    fn try_from(data: &[u8]) -> Result<Self, Self::Error> {
        let raw = generated::metadata::SudtMetaReader::from_slice(data)?;
        let meta = Self {
            config_flags: raw.config_flags().as_slice()[0],
            decimals: raw.decimals().as_slice()[0],
            current_supply: unpack_u128(raw.current_supply()),
            max_supply: raw.max_supply().to_opt().map(unpack_u128),
            admin_authority: unpack_authority_opt(raw.admin_authority())?,
            mint_authority: unpack_authority_opt(raw.mint_authority())?,
            metadata_authority: unpack_authority_opt(raw.metadata_authority())?,
            name: unpack_limited_bytes(raw.name(), MAX_METADATA_NAME_BYTES)?,
            symbol: unpack_limited_bytes(raw.symbol(), MAX_METADATA_SYMBOL_BYTES)?,
            uri: unpack_limited_bytes(raw.uri(), MAX_METADATA_URI_BYTES)?,
            extra_data: unpack_limited_bytes(raw.extra_data(), MAX_METADATA_EXTRA_DATA_BYTES)?,
        };
        validate_sudt_config(meta.config_flags, meta.current_supply)?;
        validate_max_supply(meta.config_flags, meta.current_supply, meta.max_supply)?;
        Ok(meta)
    }
}

impl XudtMeta {
    pub fn is_supply_tracked(&self) -> bool {
        super::is_supply_tracked(self.config_flags)
    }

    pub fn display_changed(&self, other: &Self) -> bool {
        self.name != other.name
            || self.symbol != other.symbol
            || self.uri != other.uri
            || self.extra_data != other.extra_data
    }

    pub fn is_paused(&self) -> bool {
        super::paused(self.config_flags)
    }

    pub fn access_mode(&self) -> Result<AccessMode, Error> {
        AccessMode::from_flags(self.config_flags)
    }

    pub fn from_slice(data: &[u8]) -> Result<Self, Error> {
        Self::try_from(data)
    }

    pub fn to_molecule(&self) -> Result<generated::metadata::XudtMeta, Error> {
        validate_xudt_config(self.config_flags, self.current_supply)?;
        validate_max_supply(self.config_flags, self.current_supply, self.max_supply)?;
        validate_metadata_sizes(&self.name, &self.symbol, &self.uri, &self.extra_data)?;
        let extensions = pack_extension_vec(&self.extensions)?;
        Ok(generated::metadata::XudtMeta::new_builder()
            .config_flags(self.config_flags.into())
            .decimals(self.decimals.into())
            .current_supply(pack_u128(self.current_supply))
            .max_supply(pack_max_supply(self.max_supply))
            .admin_authority(pack_authority_opt(&self.admin_authority)?)
            .mint_authority(pack_authority_opt(&self.mint_authority)?)
            .metadata_authority(pack_authority_opt(&self.metadata_authority)?)
            .access_authority(pack_authority_opt(&self.access_authority)?)
            .extensions(extensions)
            .name(pack_bytes(&self.name))
            .symbol(pack_bytes(&self.symbol))
            .uri(pack_bytes(&self.uri))
            .extra_data(pack_bytes(&self.extra_data))
            .build())
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        Ok(self.to_molecule()?.as_slice().to_vec())
    }
}

impl TryFrom<&[u8]> for XudtMeta {
    type Error = Error;

    fn try_from(data: &[u8]) -> Result<Self, Self::Error> {
        let raw = generated::metadata::XudtMetaReader::from_slice(data)?;
        let meta = Self {
            config_flags: raw.config_flags().as_slice()[0],
            decimals: raw.decimals().as_slice()[0],
            current_supply: unpack_u128(raw.current_supply()),
            max_supply: raw.max_supply().to_opt().map(unpack_u128),
            admin_authority: unpack_authority_opt(raw.admin_authority())?,
            mint_authority: unpack_authority_opt(raw.mint_authority())?,
            metadata_authority: unpack_authority_opt(raw.metadata_authority())?,
            access_authority: unpack_authority_opt(raw.access_authority())?,
            extensions: unpack_extension_vec(raw.extensions())?,
            name: unpack_limited_bytes(raw.name(), MAX_METADATA_NAME_BYTES)?,
            symbol: unpack_limited_bytes(raw.symbol(), MAX_METADATA_SYMBOL_BYTES)?,
            uri: unpack_limited_bytes(raw.uri(), MAX_METADATA_URI_BYTES)?,
            extra_data: unpack_limited_bytes(raw.extra_data(), MAX_METADATA_EXTRA_DATA_BYTES)?,
        };
        validate_xudt_config(meta.config_flags, meta.current_supply)?;
        validate_max_supply(meta.config_flags, meta.current_supply, meta.max_supply)?;
        Ok(meta)
    }
}

fn pack_bytes(data: &[u8]) -> generated::blockchain::Bytes {
    data.iter().copied().collect()
}

fn unpack_limited_bytes(
    raw: generated::blockchain::BytesReader<'_>,
    max_len: usize,
) -> Result<Vec<u8>, Error> {
    let data = raw.raw_data();
    if data.len() > max_len {
        return Err(Error::MetadataTooLarge);
    }
    Ok(data.to_vec())
}

fn validate_metadata_sizes(
    name: &[u8],
    symbol: &[u8],
    uri: &[u8],
    extra_data: &[u8],
) -> Result<(), Error> {
    if name.len() > MAX_METADATA_NAME_BYTES
        || symbol.len() > MAX_METADATA_SYMBOL_BYTES
        || uri.len() > MAX_METADATA_URI_BYTES
        || extra_data.len() > MAX_METADATA_EXTRA_DATA_BYTES
    {
        return Err(Error::MetadataTooLarge);
    }
    Ok(())
}

fn pack_u128(value: u128) -> generated::metadata::Uint128 {
    generated::metadata::Uint128::from(value.to_le_bytes())
}

fn unpack_u128(raw: generated::metadata::Uint128Reader<'_>) -> u128 {
    u128::from_le_bytes(*<&[u8; 16]>::from(raw))
}

fn pack_max_supply(max_supply: Option<u128>) -> generated::metadata::Uint128Opt {
    generated::metadata::Uint128Opt::new_builder()
        .set(max_supply.map(pack_u128))
        .build()
}
