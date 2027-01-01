use super::{deploy_data2_script, deploy_data_script, DeployedScript};
use ckb_testtool::context::Context;
use ckb_testtool::{
    ckb_hash::new_blake2b,
    ckb_types::{bytes::Bytes, packed::CellInput, prelude::*},
};
use ckb_types::{packed::Script as MetadataScript, prelude::Entity as CkbEntity};
use standard_udt_types::metadata::{
    Authority, AuthorityType, Extension, ExtensionType, SudtMeta, XudtMeta,
};

pub fn calculate_type_id(input: &CellInput, output_index: u64) -> [u8; 32] {
    let mut type_id = [0u8; 32];
    let mut hasher = new_blake2b();
    hasher.update(input.as_slice());
    hasher.update(&output_index.to_le_bytes());
    hasher.finalize(&mut type_id);
    type_id
}

pub fn input_lock_authority(script_hash: [u8; 32]) -> Authority {
    Authority {
        authority_type: AuthorityType::InputLock,
        script_hash,
        script: None,
    }
}

pub fn dynamic_linking_authority(deployed: &DeployedScript) -> Authority {
    Authority {
        authority_type: AuthorityType::DynamicLinking,
        script_hash: deployed.script_hash,
        script: Some(metadata_script(deployed)),
    }
}

pub enum AuthorityPlugin {
    DynamicLinking(&'static str),
    Spawn(&'static str),
}

impl AuthorityPlugin {
    pub fn deploy(self, context: &mut Context, args: Bytes) -> (DeployedScript, Authority) {
        let (plugin, authority_type) = match self {
            Self::DynamicLinking(name) => (
                deploy_data_script(context, name, args),
                AuthorityType::DynamicLinking,
            ),
            Self::Spawn(name) => (
                deploy_data2_script(context, name, args),
                AuthorityType::Spawn,
            ),
        };
        let authority = Authority {
            authority_type,
            script_hash: plugin.script_hash,
            script: Some(metadata_script(&plugin)),
        };
        (plugin, authority)
    }
}

pub fn extension_attr(extension_type: ExtensionType, deployed: &DeployedScript) -> Extension {
    Extension {
        extension_type,
        script: metadata_script(deployed),
    }
}

fn metadata_script(deployed: &DeployedScript) -> MetadataScript {
    MetadataScript::from_slice(deployed.script.as_slice()).expect("convert script")
}

pub fn build_sudt_meta_bytes(
    config_flags: u8,
    current_supply: u128,
    mint_authority: Option<Authority>,
    metadata_authority: Option<Authority>,
) -> Bytes {
    let metadata = SudtMeta {
        config_flags,
        current_supply,
        max_supply: None,
        admin_authority: None,
        decimals: 0,
        name: Vec::new(),
        symbol: Vec::new(),
        uri: Vec::new(),
        extra_data: Vec::new(),
        mint_authority,
        metadata_authority,
    };
    Bytes::from(metadata.to_bytes().expect("build SudtMeta bytes"))
}

pub fn xudt_meta_data(
    config_flags: u8,
    current_supply: u128,
    mint_authority: Option<Authority>,
    extensions: Vec<Extension>,
) -> Bytes {
    xudt_meta_data_with_authorities(
        config_flags,
        current_supply,
        mint_authority,
        None,
        None,
        extensions,
    )
}

pub fn xudt_meta_data_with_authorities(
    config_flags: u8,
    current_supply: u128,
    mint_authority: Option<Authority>,
    metadata_authority: Option<Authority>,
    access_authority: Option<Authority>,
    extensions: Vec<Extension>,
) -> Bytes {
    let metadata = XudtMeta {
        mint_authority,
        metadata_authority,
        access_authority,
        extensions,
        ..empty_xudt_meta(config_flags, current_supply)
    };
    Bytes::from(metadata.to_bytes().expect("build XudtMeta bytes"))
}

pub fn with_xudt_admin(data: Bytes, admin: Option<Authority>) -> Bytes {
    let mut meta = XudtMeta::from_slice(&data).unwrap();
    meta.admin_authority = admin;
    meta.to_bytes().unwrap().into()
}

pub fn udt_amount_bytes(amount: u128) -> Bytes {
    Bytes::from(amount.to_le_bytes().to_vec())
}

pub fn empty_xudt_meta(config_flags: u8, current_supply: u128) -> XudtMeta {
    XudtMeta {
        config_flags,
        current_supply,
        max_supply: None,
        admin_authority: None,
        decimals: 0,
        name: Vec::new(),
        symbol: Vec::new(),
        uri: Vec::new(),
        extra_data: Vec::new(),
        mint_authority: None,
        metadata_authority: None,
        access_authority: None,
        extensions: vec![],
    }
}
