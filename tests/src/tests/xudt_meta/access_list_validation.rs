use super::*;

#[test]
fn access_mode_changes_reject_matching_args_with_the_wrong_code_hash() {
    for enabling in [true, false] {
        let case = update_meta_tx(|context, lock, meta| {
            let role = input_lock_authority(lock.script_hash);
            let disabled = access_meta(0, role.clone());
            let active = access_meta(CONFIG_ACCESS_ENABLED, role);
            let fake = fake_data2_script(context, meta.script_hash);
            if enabling {
                let output = ExtraCell::Output {
                    lock: lock.script.clone(),
                    type_script: fake.script.clone(),
                    data: full_domain_shard(),
                    cell_dep: fake,
                };
                (disabled, active, vec![output])
            } else {
                let input = ExtraCell::Input {
                    previous_output: create_typed_cell(
                        context,
                        &lock.script,
                        &fake.script,
                        100_000_000_000,
                        full_domain_shard(),
                    ),
                    cell_dep: fake,
                };
                (active, disabled, vec![input])
            }
        });
        expect_tx_fail_with_code(&case.context, &case.tx, "error code 60");
    }
}

#[test]
fn another_assets_valid_list_cannot_enable_this_meta() {
    let case = update_meta_tx(|context, lock, _| {
        let role = input_lock_authority(lock.script_hash);
        let other = fake_data2_script(context, [41; 32]);
        let list = access_list_script(context, other.script_hash);
        let active = access_meta(CONFIG_ACCESS_ENABLED, role.clone());
        (
            access_meta(0, role),
            active.clone(),
            vec![
                ExtraCell::Output {
                    lock: lock.script.clone(),
                    type_script: other.script.clone(),
                    data: active,
                    cell_dep: other,
                },
                ExtraCell::Output {
                    lock: lock.script.clone(),
                    type_script: list.script.clone(),
                    data: full_domain_shard(),
                    cell_dep: list,
                },
            ],
        )
    });
    expect_tx_fail_with_code(&case.context, &case.tx, "error code 60");
}

#[test]
fn a_bound_shard_in_cell_deps_cannot_trigger_a_mode_change() {
    let case = update_meta_tx(|context, lock, meta| {
        let role = input_lock_authority(lock.script_hash);
        let mut list = access_list_script(context, meta.script_hash);
        list.out_point = create_typed_cell(
            context,
            &lock.script,
            &list.script,
            100_000_000_000,
            full_domain_shard(),
        );
        (
            access_meta(CONFIG_ACCESS_ENABLED, role.clone()),
            access_meta(0, role),
            vec![ExtraCell::Dep { cell_dep: list }],
        )
    });
    expect_tx_fail_with_code(&case.context, &case.tx, "error code 60");
}

#[test]
fn xudt_meta_disabled_to_blacklist_rejects_overlapping_access_list_outputs() {
    let case = update_meta_tx(|context, lock, meta| {
        let authority = input_lock_authority(lock.script_hash);
        let access_list = access_list_script(context, meta.script_hash);
        let overlapping_access_list = access_list_script(context, meta.script_hash);
        (
            access_meta(0, authority.clone()),
            access_meta(CONFIG_ACCESS_ENABLED, authority),
            vec![
                ExtraCell::Output {
                    lock: lock.script.clone(),
                    type_script: access_list.script.clone(),
                    data: full_domain_shard(),
                    cell_dep: access_list,
                },
                ExtraCell::Output {
                    lock: lock.script.clone(),
                    type_script: overlapping_access_list.script.clone(),
                    data: build_access_list_shard_bytes([0u8; 32], [0xffu8; 32], Vec::new()),
                    cell_dep: overlapping_access_list,
                },
            ],
        )
    });

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 61");
}

#[test]
fn xudt_meta_disabled_to_whitelist_rejects_access_list_start_after_end() {
    let case = update_meta_tx(|context, lock, meta| {
        let authority = input_lock_authority(lock.script_hash);
        let access_list = access_list_script(context, meta.script_hash);
        let mut start = [0u8; 32];
        start[31] = 0x10;
        (
            access_meta(0, authority.clone()),
            access_meta(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, authority),
            vec![ExtraCell::Output {
                lock: lock.script.clone(),
                type_script: access_list.script.clone(),
                data: build_access_list_shard_bytes(start, [0u8; 32], Vec::new()),
                cell_dep: access_list,
            }],
        )
    });

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 60");
}

#[test]
fn xudt_meta_disabled_to_whitelist_rejects_access_list_extra_table_field() {
    let case = update_meta_tx(|context, lock, meta| {
        let authority = input_lock_authority(lock.script_hash);
        let access_list = access_list_script(context, meta.script_hash);
        (
            access_meta(0, authority.clone()),
            access_meta(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, authority),
            vec![ExtraCell::Output {
                lock: lock.script.clone(),
                type_script: access_list.script.clone(),
                data: access_list_shard_with_extra_field(),
                cell_dep: access_list,
            }],
        )
    });

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 60");
}

#[test]
fn xudt_meta_disabled_to_whitelist_rejects_duplicate_access_list_entries() {
    let case = update_meta_tx(|context, lock, meta| {
        let authority = input_lock_authority(lock.script_hash);
        let access_list = access_list_script(context, meta.script_hash);
        let entry = [1u8; 32];
        (
            access_meta(0, authority.clone()),
            access_meta(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, authority),
            vec![ExtraCell::Output {
                lock: lock.script.clone(),
                type_script: access_list.script.clone(),
                data: build_access_list_shard_bytes([0u8; 32], [0xffu8; 32], vec![entry, entry]),
                cell_dep: access_list,
            }],
        )
    });

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 60");
}

#[test]
fn xudt_meta_blacklist_to_whitelist_requires_legal_output_shard() {
    let missing_shard = update_meta_tx(|_, lock, _| {
        let authority = input_lock_authority(lock.script_hash);
        (
            access_meta(CONFIG_ACCESS_ENABLED, authority.clone()),
            access_meta(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, authority),
            Vec::new(),
        )
    });
    expect_tx_fail_with_code(&missing_shard.context, &missing_shard.tx, "error code 60");

    let with_shard = update_meta_tx(|context, lock, meta| {
        let authority = input_lock_authority(lock.script_hash);
        let input_access_list = access_list_script(context, meta.script_hash);
        let output_access_list = access_list_script(context, meta.script_hash);
        (
            access_meta(CONFIG_ACCESS_ENABLED, authority.clone()),
            access_meta(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, authority),
            vec![
                ExtraCell::Input {
                    previous_output: create_typed_cell(
                        context,
                        &lock.script,
                        &input_access_list.script,
                        100_000_000_000,
                        full_domain_shard(),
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
    expect_tx_pass(&with_shard.context, &with_shard.tx);
}

#[test]
fn xudt_meta_blacklist_to_whitelist_rejects_malformed_access_list_output() {
    let case = update_meta_tx(|context, lock, meta| {
        let authority = input_lock_authority(lock.script_hash);
        let input_access_list = access_list_script(context, meta.script_hash);
        let output_access_list = access_list_script(context, meta.script_hash);
        (
            access_meta(CONFIG_ACCESS_ENABLED, authority.clone()),
            access_meta(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, authority),
            vec![
                ExtraCell::Input {
                    previous_output: create_typed_cell(
                        context,
                        &lock.script,
                        &input_access_list.script,
                        100_000_000_000,
                        full_domain_shard(),
                    ),
                    cell_dep: input_access_list,
                },
                ExtraCell::Output {
                    lock: lock.script.clone(),
                    type_script: output_access_list.script.clone(),
                    data: access_list_shard_with_extra_field(),
                    cell_dep: output_access_list,
                },
            ],
        )
    });

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 60");
}

#[test]
fn xudt_meta_blacklist_to_disabled_requires_full_domain_access_list_inputs() {
    let missing_input = update_meta_tx(|_, lock, _| {
        let authority = input_lock_authority(lock.script_hash);
        (
            access_meta(CONFIG_ACCESS_ENABLED, authority.clone()),
            access_meta(0, authority),
            Vec::new(),
        )
    });
    expect_tx_fail_with_code(&missing_input.context, &missing_input.tx, "error code 60");

    let partial_input = update_meta_tx(|context, lock, meta| {
        let authority = input_lock_authority(lock.script_hash);
        let access_list = access_list_script(context, meta.script_hash);
        (
            access_meta(CONFIG_ACCESS_ENABLED, authority.clone()),
            access_meta(0, authority),
            vec![ExtraCell::Input {
                previous_output: create_typed_cell(
                    context,
                    &lock.script,
                    &access_list.script,
                    100_000_000_000,
                    build_access_list_shard_bytes([0u8; 32], [0x7fu8; 32], Vec::new()),
                ),
                cell_dep: access_list,
            }],
        )
    });
    expect_tx_fail_with_code(&partial_input.context, &partial_input.tx, "error code 61");

    let full_input = update_meta_tx(|context, lock, meta| {
        let authority = input_lock_authority(lock.script_hash);
        let access_list = access_list_script(context, meta.script_hash);
        (
            access_meta(CONFIG_ACCESS_ENABLED, authority.clone()),
            access_meta(0, authority),
            vec![ExtraCell::Input {
                previous_output: create_typed_cell(
                    context,
                    &lock.script,
                    &access_list.script,
                    100_000_000_000,
                    full_domain_shard(),
                ),
                cell_dep: access_list,
            }],
        )
    });
    expect_tx_pass(&full_input.context, &full_input.tx);
}
