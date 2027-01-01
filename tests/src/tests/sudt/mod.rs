use crate::{
    assertions::{expect_tx_fail_with_code, expect_tx_pass},
    test_helpers::{
        always_success_lock_empty as always_success_lock, build_sudt_meta_bytes, cell_dep,
        cell_dep_for_script, create_funding_input, create_typed_cell, input_lock_authority,
        non_whitelisted_lock, normal_output, sudt_meta_script as meta_script,
        sudt_script as udt_script, typed_output, udt_amount_bytes, AuthorityPlugin, DeployedScript,
    },
};
use ckb_testtool::{
    ckb_types::{
        bytes::Bytes,
        core::{TransactionBuilder, TransactionView},
        packed::CellInput,
        prelude::*,
    },
    context::Context,
};
use standard_udt_types::metadata::{Authority, CONFIG_SUPPLY_TRACKED};

mod fixture;
use self::fixture::*;

mod burn;
mod lifecycle;
mod mint;
