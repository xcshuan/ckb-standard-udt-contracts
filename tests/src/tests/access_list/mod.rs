use crate::{
    assertions::{expect_tx_fail_with_code, expect_tx_pass, verify_and_dump_failed_tx},
    test_helpers::{
        access_list_script, always_success_lock, always_success_lock_with_hash_type,
        bounded_suffix_shard as bounded_shard, cell_dep, cell_dep_for_script, create_funding_input,
        create_typed_cell, custom_shard, deploy_data_script, dynamic_linking_authority, entry,
        full_domain_shard, input_lock_authority, non_whitelisted_lock, numbered_entries,
        prefix_end, prefix_entry, prefix_start, suffix_shard as shard,
        tail_suffix_shard as tail_shard, typed_output,
        xudt_meta_data_with_authorities as build_xudt_meta_data, xudt_meta_script as meta_script,
        AuthorityPlugin, DeployedScript,
    },
};
use ckb_testtool::{
    ckb_types::{
        bytes::Bytes,
        core::{ScriptHashType, TransactionBuilder, TransactionView},
        packed::CellInput,
        prelude::*,
    },
    context::Context,
};
use standard_udt_types::metadata::{CONFIG_ACCESS_ENABLED, CONFIG_ACCESS_WHITELIST};

mod fixture;
use fixture::*;

mod authority;
mod lifecycle;
mod scale;
mod shards;
