use super::*;

#[test]
fn xudt_meta_blacklist_to_whitelist_requires_full_domain_inputs_and_outputs() {
    let missing_input = access_mode_transition_tx(
        CONFIG_ACCESS_ENABLED,
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        false,
        true,
    );
    expect_tx_fail_with_any_code(
        &missing_input.context,
        &missing_input.tx,
        &["error code 60", "error code 61"],
    );

    let missing_output = access_mode_transition_tx(
        CONFIG_ACCESS_ENABLED,
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        true,
        false,
    );
    expect_tx_fail_with_any_code(
        &missing_output.context,
        &missing_output.tx,
        &["error code 60", "error code 61"],
    );

    let full_replace = access_mode_transition_tx(
        CONFIG_ACCESS_ENABLED,
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        true,
        true,
    );
    expect_tx_pass(&full_replace.context, &full_replace.tx);
}

#[test]
fn xudt_meta_whitelist_to_blacklist_requires_full_domain_inputs_and_outputs() {
    let missing_input = access_mode_transition_tx(
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        CONFIG_ACCESS_ENABLED,
        false,
        true,
    );
    expect_tx_fail_with_any_code(
        &missing_input.context,
        &missing_input.tx,
        &["error code 60", "error code 61"],
    );

    let missing_output = access_mode_transition_tx(
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        CONFIG_ACCESS_ENABLED,
        true,
        false,
    );
    expect_tx_fail_with_any_code(
        &missing_output.context,
        &missing_output.tx,
        &["error code 60", "error code 61"],
    );

    let full_replace = access_mode_transition_tx(
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        CONFIG_ACCESS_ENABLED,
        true,
        true,
    );
    expect_tx_pass(&full_replace.context, &full_replace.tx);
}

#[test]
fn xudt_meta_whitelist_to_disabled_requires_full_domain_inputs() {
    let missing_input = access_mode_transition_tx(
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        0,
        false,
        false,
    );
    expect_tx_fail_with_code(&missing_input.context, &missing_input.tx, "error code 60");

    let full_input = access_mode_transition_tx(
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        0,
        true,
        false,
    );
    expect_tx_pass(&full_input.context, &full_input.tx);
}

#[test]
fn xudt_meta_active_transition_rejects_partial_access_list_domain() {
    let partial_input = update_meta_tx(|context, lock, meta| {
        let authority = input_lock_authority(lock.script_hash);
        let input_access_list = access_list_script(context, meta.script_hash);
        let output_access_list = access_list_script(context, meta.script_hash);
        (
            access_meta(
                CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
                authority.clone(),
            ),
            access_meta(CONFIG_ACCESS_ENABLED, authority),
            vec![
                ExtraCell::Input {
                    previous_output: create_typed_cell(
                        context,
                        &lock.script,
                        &input_access_list.script,
                        100_000_000_000,
                        half_domain_shard(),
                    ),
                    cell_dep: input_access_list,
                },
                ExtraCell::Output {
                    lock: lock.script.clone(),
                    type_script: output_access_list.script.clone(),
                    data: full_domain_shard(),
                    cell_dep: output_access_list,
                },
            ],
        )
    });

    expect_tx_fail_with_any_code(
        &partial_input.context,
        &partial_input.tx,
        &["error code 60", "error code 61"],
    );
}

#[test]
fn xudt_meta_disabled_to_blacklist_requires_full_domain_shards() {
    let missing_shard = update_meta_tx(|_, lock, _| {
        let authority = input_lock_authority(lock.script_hash);
        (
            access_meta(0, authority.clone()),
            access_meta(CONFIG_ACCESS_ENABLED, authority),
            Vec::new(),
        )
    });
    expect_tx_fail_with_code(&missing_shard.context, &missing_shard.tx, "error code 60");

    let with_shard = update_meta_tx(|context, lock, meta| {
        let authority = input_lock_authority(lock.script_hash);
        let access_list = access_list_script(context, meta.script_hash);
        (
            access_meta(0, authority.clone()),
            access_meta(CONFIG_ACCESS_ENABLED, authority),
            vec![ExtraCell::Output {
                lock: lock.script.clone(),
                type_script: access_list.script.clone(),
                data: full_domain_shard(),
                cell_dep: access_list,
            }],
        )
    });
    expect_tx_pass(&with_shard.context, &with_shard.tx);
}

#[test]
fn xudt_meta_disabled_to_whitelist_requires_one_shard() {
    let missing_shard = update_meta_tx(|_, lock, _| {
        let authority = input_lock_authority(lock.script_hash);
        (
            access_meta(0, authority.clone()),
            access_meta(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, authority),
            Vec::new(),
        )
    });
    expect_tx_fail_with_code(&missing_shard.context, &missing_shard.tx, "error code 60");

    let with_shard = update_meta_tx(|context, lock, meta| {
        let authority = input_lock_authority(lock.script_hash);
        let access_list = access_list_script(context, meta.script_hash);
        (
            access_meta(0, authority.clone()),
            access_meta(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, authority),
            vec![ExtraCell::Output {
                lock: lock.script.clone(),
                type_script: access_list.script.clone(),
                data: full_domain_shard(),
                cell_dep: access_list,
            }],
        )
    });
    expect_tx_pass(&with_shard.context, &with_shard.tx);
}

#[test]
fn xudt_meta_access_mode_switch_rejects_same_token_xudt_cells() {
    let black = CONFIG_ACCESS_ENABLED;
    let white = black | CONFIG_ACCESS_WHITELIST;
    for (from, to) in [(0, black), (black, white), (white, black), (white, 0)] {
        let UpdateCase { mut context, tx } =
            access_mode_transition_tx(from, to, from != 0, to != 0);
        expect_tx_pass(&context, &tx);
        let output = tx.outputs().get(0).unwrap();
        let meta = output.type_().to_opt().unwrap();

        // Full holder destruction needs no list proofs. Change only the token identity.
        for (hash, same_token) in [(script_hash(&meta), true), ([33; 32], false)] {
            let token = xudt_script(&mut context, hash);
            let cell = create_typed_cell(
                &mut context,
                &output.lock(),
                &token.script,
                100_000_000_000,
                udt_amount_bytes(1),
            );
            let mixed = tx
                .as_advanced_builder()
                .input(CellInput::new(cell, 0))
                .cell_dep(cell_dep_for_script(&token))
                .build();
            if same_token {
                crate::fixtures::expect_input_type_failure(&context, &mixed, 0, &meta, 61);
            } else {
                expect_tx_pass(&context, &mixed);
            }
        }
    }
}

#[test]
fn tracked_mode_change_counts_zero_amount_inputs_even_when_supply_is_unchanged() {
    let tracked = CONFIG_SUPPLY_TRACKED;
    let UpdateCase { mut context, tx } =
        access_mode_transition_tx(tracked, tracked | CONFIG_ACCESS_ENABLED, false, true);
    expect_tx_pass(&context, &tx);
    let output = tx.outputs().get(0).unwrap();
    let meta = output.type_().to_opt().unwrap();
    let token = xudt_script(&mut context, script_hash(&meta));
    let cell = create_typed_cell(
        &mut context,
        &output.lock(),
        &token.script,
        100_000_000_000,
        udt_amount_bytes(0),
    );
    let mixed = tx
        .as_advanced_builder()
        .input(CellInput::new(cell, 0))
        .cell_dep(cell_dep_for_script(&token))
        .build();
    crate::fixtures::expect_input_type_failure(&context, &mixed, 0, &meta, 61);
}

#[test]
fn xudt_meta_pause_requires_admin() {
    let without_authority = update_meta_tx(|_, _, _| {
        (
            xudt_meta_data(0, 0, None, None, None, Vec::new()),
            xudt_meta_data(CONFIG_PAUSED, 0, None, None, None, Vec::new()),
            Vec::new(),
        )
    });
    expect_tx_fail_with_code(
        &without_authority.context,
        &without_authority.tx,
        "error code 50",
    );

    let admin_only = update_meta_tx(|_, lock, _| {
        let admin = input_lock_authority(lock.script_hash);
        (
            governed_meta(0, admin.clone()),
            governed_meta(CONFIG_PAUSED, admin),
            vec![],
        )
    });
    expect_tx_pass(&admin_only.context, &admin_only.tx);
}

#[test]
fn xudt_meta_combined_pause_and_list_activation_needs_both_roles() {
    for (admin, access) in [(true, false), (false, true), (true, true)] {
        let case = update_meta_tx(|context, lock, meta| {
            let list = access_list_script(context, meta.script_hash);
            let role = |signed| {
                Some(input_lock_authority(if signed {
                    lock.script_hash
                } else {
                    [77; 32]
                }))
            };
            let data = |flags| {
                crate::test_helpers::with_xudt_admin(
                    xudt_meta_data(flags, 0, None, None, role(access), vec![]),
                    role(admin),
                )
            };
            (
                data(0),
                data(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST | CONFIG_PAUSED),
                vec![ExtraCell::Output {
                    lock: lock.script.clone(),
                    type_script: list.script.clone(),
                    data: full_domain_shard(),
                    cell_dep: list,
                }],
            )
        });
        if admin && access {
            expect_tx_pass(&case.context, &case.tx);
        } else {
            expect_tx_fail_with_code(&case.context, &case.tx, "error code 51");
        }
    }
}

#[test]
fn xudt_meta_mint_authority_cannot_update_access_state() {
    let case = update_meta_tx(|context, lock, meta| {
        let authority = input_lock_authority(lock.script_hash);
        let access_list = access_list_script(context, meta.script_hash);
        (
            xudt_meta_data(0, 0, Some(authority.clone()), None, None, Vec::new()),
            xudt_meta_data(
                CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST | CONFIG_PAUSED,
                0,
                Some(authority),
                None,
                None,
                Vec::new(),
            ),
            vec![ExtraCell::Output {
                lock: lock.script.clone(),
                type_script: access_list.script.clone(),
                data: full_domain_shard(),
                cell_dep: access_list,
            }],
        )
    });

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 50");
}

#[test]
fn xudt_meta_destroy_accepts_tracked_zero_supply_when_access_disabled() {
    let case = destroy_meta_tx(CONFIG_SUPPLY_TRACKED, 0, false);

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn xudt_meta_reclamation_ignores_redundant_meta_dep() {
    let case = destroy_meta_tx(CONFIG_SUPPLY_TRACKED | CONFIG_ACCESS_ENABLED, 0, true);
    expect_tx_pass(&case.context, &case.tx);
    let input = case.tx.inputs().get(0).unwrap().previous_output();
    let tx = case
        .tx
        .as_advanced_builder()
        .cell_dep(crate::fixtures::cell_dep(input))
        .build();
    expect_tx_pass(&case.context, &tx);
}

#[test]
fn xudt_meta_destroy_rejects_same_token_xudt_outputs() {
    let case =
        destroy_meta_tx_with_extra_cells(CONFIG_SUPPLY_TRACKED, 0, false, |context, lock, meta| {
            let xudt = xudt_script(context, meta.script_hash);
            vec![ExtraCell::Output {
                lock: lock.script.clone(),
                type_script: xudt.script.clone(),
                data: udt_amount_bytes(1),
                cell_dep: xudt,
            }]
        });

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 31");
}

#[test]
fn xudt_meta_destroy_rejects_metadata_authority_without_admin_authority() {
    let case = destroy_meta_tx_with_authorities(CONFIG_SUPPLY_TRACKED, 0, false, |lock_hash| {
        (None, Some(input_lock_authority(lock_hash)), None)
    });

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 50");
}

#[test]
fn xudt_meta_destroy_rejects_access_authority_without_admin_authority() {
    let case = destroy_meta_tx_with_authorities(CONFIG_SUPPLY_TRACKED, 0, false, |lock_hash| {
        (None, None, Some(input_lock_authority(lock_hash)))
    });

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 50");
}

#[test]
fn xudt_meta_destroy_rejects_tracked_nonzero_supply() {
    let case = destroy_meta_tx(CONFIG_SUPPLY_TRACKED, 1, false);

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 31");
}

#[test]
fn xudt_meta_destroy_rejects_active_access_without_full_domain_inputs() {
    let case = destroy_meta_tx(CONFIG_SUPPLY_TRACKED | CONFIG_ACCESS_ENABLED, 0, false);

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 60");
}

#[test]
fn xudt_meta_destroy_accepts_active_access_with_full_domain_inputs() {
    let case = destroy_meta_tx(CONFIG_SUPPLY_TRACKED | CONFIG_ACCESS_ENABLED, 0, true);

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn xudt_meta_destroy_rejects_access_list_outputs() {
    let case = destroy_meta_tx_with_extra_cells(
        CONFIG_SUPPLY_TRACKED | CONFIG_ACCESS_ENABLED,
        0,
        true,
        |context, lock, meta| {
            let access_list = access_list_script(context, meta.script_hash);
            vec![ExtraCell::Output {
                lock: lock.script.clone(),
                type_script: access_list.script.clone(),
                data: full_domain_shard(),
                cell_dep: access_list,
            }]
        },
    );

    // Both xudt-meta (60) and access-list (61) reject leftover shards.
    expect_tx_fail_with_any_code(&case.context, &case.tx, &["error code 60", "error code 61"]);
}
