use crate::{
    assertions::{expect_tx_fail_with_any_code, expect_tx_fail_with_code, expect_tx_pass},
    test_helpers::{
        access_list_script, always_success_lock_empty as always_success_lock,
        always_success_lock_with_hash_type, calculate_type_id, cell_dep_for_script,
        create_funding_input, create_typed_cell, custom_shard, deploy_data2_script,
        deploy_data_script, dynamic_linking_authority,
        empty_full_domain_shard as full_domain_shard, extension_attr, fake_data2_script,
        input_lock_authority, non_whitelisted_lock, script_hash, typed_output, udt_amount_bytes,
        xudt_meta_data_with_authorities as xudt_meta_data, xudt_meta_script as meta_script,
        xudt_script, AuthorityPlugin, DeployedScript,
    },
};
use ckb_testtool::{
    ckb_types::{
        bytes::Bytes,
        core::{ScriptHashType, TransactionBuilder, TransactionView},
        packed::{CellInput, Script},
        prelude::*,
    },
    context::Context,
};
use standard_udt_types::metadata::{
    Authority, ExtensionType, CONFIG_ACCESS_ENABLED, CONFIG_ACCESS_WHITELIST, CONFIG_PAUSED,
    CONFIG_SUPPLY_TRACKED,
};

mod creation;
mod fixture;
use self::fixture::*;

mod access_list_validation;
mod access_transitions;
mod destroy;
mod plugin_authority;
mod roles;
mod supply;
mod validation;
