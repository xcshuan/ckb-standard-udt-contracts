use super::*;

fn create_meta_tx_with_udt_output_data(
    current_supply: u128,
    udt_outputs_data: Vec<Bytes>,
) -> UpdateCase {
    let mut context = Context::default();
    let lock = always_success_lock(&mut context);
    let input = create_funding_input(&mut context, &lock.script, 1_000_000_000_000);
    let type_id = calculate_type_id(&input, 0);
    let meta = deploy_data2_script(&mut context, "xudt-meta", Bytes::from(type_id.to_vec()));
    let xudt = xudt_script(&mut context, meta.script_hash);

    let mut outputs = vec![typed_output(&lock.script, &meta.script, 100_000_000_000)];
    let mut outputs_data = vec![xudt_meta_data(
        CONFIG_SUPPLY_TRACKED,
        current_supply,
        Some(input_lock_authority(lock.script_hash)),
        None,
        None,
        Vec::new(),
    )];
    for data in udt_outputs_data {
        outputs.push(typed_output(&lock.script, &xudt.script, 100_000_000_000));
        outputs_data.push(data);
    }

    let tx = TransactionBuilder::default()
        .input(input)
        .outputs(outputs)
        .outputs_data(outputs_data.pack())
        .cell_dep(cell_dep_for_script(&lock))
        .cell_dep(cell_dep_for_script(&meta))
        .cell_dep(cell_dep_for_script(&xudt))
        .build();
    let tx = context.complete_tx(tx);
    UpdateCase { context, tx }
}

fn create_meta_tx_with_access_outputs(
    config_flags: u8,
    include_full_access_list: bool,
) -> UpdateCase {
    create_meta_with_roles(config_flags, include_full_access_list, true, true)
}
fn create_meta_with_roles(
    config_flags: u8,
    include_full_access_list: bool,
    admin: bool,
    access: bool,
) -> UpdateCase {
    let mut context = Context::default();
    let lock = always_success_lock(&mut context);
    let input = create_funding_input(&mut context, &lock.script, 1_000_000_000_000);
    let type_id = calculate_type_id(&input, 0);
    let meta = deploy_data2_script(&mut context, "xudt-meta", Bytes::from(type_id.to_vec()));
    let authority = input_lock_authority(lock.script_hash);
    let output_meta_data = crate::test_helpers::with_xudt_admin(
        xudt_meta_data(
            config_flags,
            0,
            None,
            None,
            access.then_some(authority.clone()),
            vec![],
        ),
        admin.then_some(authority),
    );

    let mut builder = TransactionBuilder::default()
        .input(input)
        .output(typed_output(&lock.script, &meta.script, 100_000_000_000))
        .output_data(output_meta_data.pack())
        .cell_dep(cell_dep_for_script(&lock))
        .cell_dep(cell_dep_for_script(&meta));

    if include_full_access_list {
        let access_list = access_list_script(&mut context, meta.script_hash);
        builder = builder
            .output(typed_output(
                &lock.script,
                &access_list.script,
                100_000_000_000,
            ))
            .output_data(full_domain_shard().pack())
            .cell_dep(cell_dep_for_script(&access_list));
    }

    let tx = context.complete_tx(builder.build());
    UpdateCase { context, tx }
}

#[test]
fn xudt_meta_create_rejects_short_same_token_udt_data() {
    let case = create_meta_tx_with_udt_output_data(0, vec![Bytes::from(vec![0u8; 15])]);

    expect_tx_fail_with_any_code(&case.context, &case.tx, &[30, 31]);
}

#[test]
fn xudt_meta_create_rejects_same_token_udt_sum_overflow() {
    let case = create_meta_tx_with_udt_output_data(
        0,
        vec![udt_amount_bytes(u128::MAX), udt_amount_bytes(1)],
    );

    expect_tx_fail_with_code(&case.context, &case.tx, 31);
}

#[test]
fn xudt_meta_create_blacklist_requires_full_domain_access_list_outputs() {
    let case = create_meta_tx_with_access_outputs(CONFIG_ACCESS_ENABLED, false);

    expect_tx_fail_with_code(&case.context, &case.tx, 60);
}

#[test]
fn xudt_meta_create_whitelist_requires_full_domain_access_list_outputs() {
    let case =
        create_meta_tx_with_access_outputs(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, false);

    expect_tx_fail_with_code(&case.context, &case.tx, 60);
}

#[test]
fn xudt_meta_create_blacklist_accepts_full_domain_access_list_outputs() {
    let case = create_meta_tx_with_access_outputs(CONFIG_ACCESS_ENABLED, true);

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn xudt_meta_create_whitelist_accepts_full_domain_access_list_outputs() {
    let case =
        create_meta_tx_with_access_outputs(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, true);

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn xudt_creation_without_admin_allows_access_but_still_checks_active_flags() {
    for (flags, access) in [
        (0, false),
        (0, true),
        (CONFIG_ACCESS_ENABLED, true),
        (CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, true),
    ] {
        let case = create_meta_with_roles(flags, flags != 0, false, access);
        expect_tx_pass(&case.context, &case.tx);
    }
    for (flags, access) in [
        (CONFIG_PAUSED, false),
        (CONFIG_PAUSED | CONFIG_ACCESS_ENABLED, true),
        (CONFIG_ACCESS_ENABLED, false),
    ] {
        let case = create_meta_with_roles(flags, flags & CONFIG_ACCESS_ENABLED != 0, false, access);
        expect_tx_fail_with_code(&case.context, &case.tx, 50);
    }
    let missing_list = create_meta_with_roles(CONFIG_ACCESS_ENABLED, false, false, true);
    expect_tx_fail_with_code(&missing_list.context, &missing_list.tx, 60);
}

#[test]
fn xudt_initial_pause_without_list_needs_only_admin() {
    let case = create_meta_with_roles(CONFIG_PAUSED, false, true, false);
    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn xudt_initial_list_requires_access_even_with_admin() {
    for flags in [CONFIG_ACCESS_ENABLED, CONFIG_PAUSED | CONFIG_ACCESS_ENABLED] {
        let list = flags & CONFIG_ACCESS_ENABLED != 0;
        let missing = create_meta_with_roles(flags, list, true, false);
        expect_tx_fail_with_code(&missing.context, &missing.tx, 50);
        let signed = create_meta_with_roles(flags, list, true, true);
        expect_tx_pass(&signed.context, &signed.tx);
    }
}
