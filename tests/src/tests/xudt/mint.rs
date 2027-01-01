use super::*;

fn tracked_mint_tx(
    fixture: &mut XudtFixture,
    authority: Authority,
    previous_supply: u128,
    amount: u128,
    new_supply: u128,
) -> TransactionView {
    let meta_input = fixture.live_meta_input_with_authority(
        CONFIG_SUPPLY_TRACKED,
        previous_supply,
        Some(authority.clone()),
    );
    let funding = create_funding_input(&mut fixture.context, &fixture.lock.script, 100_000_000_000);

    let tx = TransactionBuilder::default()
        .input(meta_input)
        .input(funding)
        .output(typed_output(
            &fixture.lock.script,
            &fixture.meta.script,
            100_000_000_000,
        ))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(
            xudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                new_supply,
                Some(authority),
                Vec::new(),
            )
            .pack(),
        )
        .output_data(udt_amount_bytes(amount).pack())
        .build();
    fixture.complete(tx)
}

#[test]
fn xudt_tracked_mint_updates_supply() {
    let mut fixture = XudtFixture::new();
    let authority = input_lock_authority(fixture.lock.script_hash);
    let tx = tracked_mint_tx(&mut fixture, authority, 0, 50, 50);

    expect_tx_pass(&fixture.context, &tx);
    let input = tx.inputs().get(0).unwrap().previous_output();
    let redundant = tx.as_advanced_builder().cell_dep(cell_dep(input)).build();
    expect_tx_pass(&fixture.context, &redundant);
}

#[test]
fn xudt_tracked_mint_adds_to_existing_supply() {
    let mut fixture = XudtFixture::new();
    let authority = input_lock_authority(fixture.lock.script_hash);
    let tx = tracked_mint_tx(&mut fixture, authority, 100, 25, 125);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_tracked_mint_updates_supply_with_many_outputs() {
    let mut fixture = XudtFixture::new();
    let output_count = 20u128;
    let meta_input = fixture.live_meta_input(CONFIG_SUPPLY_TRACKED, 0, true);
    let funding = create_funding_input(
        &mut fixture.context,
        &fixture.lock.script,
        3_000_000_000_000,
    );

    let mut builder = TransactionBuilder::default()
        .input(meta_input)
        .input(funding)
        .output(typed_output(
            &fixture.lock.script,
            &fixture.meta.script,
            100_000_000_000,
        ))
        .output_data(
            xudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                output_count,
                Some(input_lock_authority(fixture.lock.script_hash)),
                Vec::new(),
            )
            .pack(),
        );
    for _ in 0..output_count {
        builder = builder
            .output(typed_output(
                &fixture.lock.script,
                &fixture.xudt.script,
                100_000_000_000,
            ))
            .output_data(udt_amount_bytes(1).pack());
    }
    let tx = fixture.complete(builder.build());

    expect_tx_pass(&fixture.context, &tx);
}

fn xudt_mint_with_plugin_authority(kind: AuthorityPlugin, error: Option<i8>) {
    xudt_mint_with_plugin_authority_args(kind, Bytes::from_static(b"allow"), error)
}

fn xudt_mint_with_plugin_authority_args(kind: AuthorityPlugin, args: Bytes, error: Option<i8>) {
    let mut fixture = XudtFixture::new();
    let (plugin, authority) = kind.deploy(&mut fixture.context, args);
    let tx = tracked_mint_tx(&mut fixture, authority, 0, 50, 50)
        .as_advanced_builder()
        .cell_dep(cell_dep_for_script(&plugin))
        .build();

    if let Some(code) = error {
        crate::assertions::expect_input_type_failure(
            &fixture.context,
            &tx,
            0,
            &fixture.meta.script,
            code,
        );
    } else {
        expect_tx_pass(&fixture.context, &tx);
    }
}

#[test]
fn xudt_mint_with_dynamic_linking_authority_passes() {
    xudt_mint_with_plugin_authority(AuthorityPlugin::DynamicLinking("authority-dl-allow"), None);
}

#[test]
fn xudt_mint_with_type_hash_dynamic_linking_authority_passes() {
    let mut fixture = XudtFixture::new();
    let plugin = deploy_type_hash_dynamic_library(
        &mut fixture.context,
        &fixture.lock.script,
        "authority-dl-allow",
        Bytes::from_static(b"allow"),
    );
    let authority = dynamic_linking_authority(&plugin);
    let tx = tracked_mint_tx(&mut fixture, authority, 0, 50, 50)
        .as_advanced_builder()
        .cell_dep(cell_dep_for_script(&plugin))
        .build();

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_mint_with_dynamic_linking_authority_validates_hash_context() {
    xudt_mint_with_plugin_authority_args(
        AuthorityPlugin::DynamicLinking("authority-dl-allow"),
        Bytes::from_static(b"require_hash"),
        None,
    );
}

#[test]
fn xudt_mint_rejects_nonzero_c_int_authority_result_outside_i8_range() {
    xudt_mint_with_plugin_authority(
        AuthorityPlugin::DynamicLinking("authority-dl-deny"),
        Some(51),
    );
}

#[test]
fn xudt_mint_with_spawn_authority_passes() {
    xudt_mint_with_plugin_authority(AuthorityPlugin::Spawn("authority-spawn-allow"), None);
}

#[test]
fn xudt_mint_with_spawn_authority_denies() {
    xudt_mint_with_plugin_authority(AuthorityPlugin::Spawn("authority-spawn-deny"), Some(51));
}

#[test]
fn xudt_mint_allows_visible_meta_with_non_whitelisted_lock() {
    let mut fixture = XudtFixture::new();
    let meta_lock = non_whitelisted_lock(&mut fixture.context);
    let authority = input_lock_authority(fixture.lock.script_hash);
    let meta_dep = create_typed_cell(
        &mut fixture.context,
        &meta_lock.script,
        &fixture.meta.script,
        100_000_000_000,
        xudt_meta_data(0, 0, Some(authority.clone()), Vec::new()),
    );
    let funding = create_funding_input(&mut fixture.context, &fixture.lock.script, 100_000_000_000);

    let tx = TransactionBuilder::default()
        .input(funding)
        .cell_dep(cell_dep(meta_dep))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(50).pack())
        .cell_dep(cell_dep_for_script(&meta_lock))
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_untracked_mint_with_meta_dep_does_not_require_meta_update() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(0, 0, true);
    let funding = create_funding_input(&mut fixture.context, &fixture.lock.script, 100_000_000_000);

    let tx = TransactionBuilder::default()
        .input(funding)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(50).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_initial_create_mint_uses_output_meta() {
    let mut context = Context::default();
    let lock = always_success_lock(&mut context, Bytes::from(vec![1u8]));
    let funding = create_funding_input(&mut context, &lock.script, 1_000_000_000_000);
    let type_id = calculate_type_id(&funding, 0);
    let meta = deploy_data2_script(&mut context, "xudt-meta", Bytes::from(type_id.to_vec()));
    let xudt = xudt_script(&mut context, meta.script_hash);

    let tx = TransactionBuilder::default()
        .input(funding)
        .output(typed_output(&lock.script, &meta.script, 100_000_000_000))
        .output(typed_output(&lock.script, &xudt.script, 100_000_000_000))
        .output_data(
            xudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                50,
                Some(input_lock_authority(lock.script_hash)),
                Vec::new(),
            )
            .pack(),
        )
        .output_data(udt_amount_bytes(50).pack())
        .cell_dep(cell_dep_for_script(&lock))
        .cell_dep(cell_dep_for_script(&meta))
        .cell_dep(cell_dep_for_script(&xudt))
        .build();
    let tx = context.complete_tx(tx);

    expect_tx_pass(&context, &tx);
}

#[test]
fn mint_with_existing_tokens_checks_input_and_output_holders() {
    for tracked in [false, true] {
        for white in [false, true] {
            for denied in [false, true] {
                let mut f = XudtFixture::new();
                let flags = CONFIG_ACCESS_ENABLED
                    | if tracked { CONFIG_SUPPLY_TRACKED } else { 0 }
                    | if white { CONFIG_ACCESS_WHITELIST } else { 0 };
                let mut entries = vec![];
                if white {
                    entries.push(f.other_lock.script_hash);
                }
                if white != denied {
                    entries.push(f.lock.script_hash);
                }
                entries.sort();
                let proof = f.live_access_list_input(full_domain_shard(entries));
                let mut tx = TransactionBuilder::default()
                    .input(f.live_udt_input(50))
                    .cell_dep(cell_dep(proof.previous_output()));
                if tracked {
                    tx = tx
                        .input(f.live_meta_input(flags, 50, true))
                        .output(typed_output(
                            &f.lock.script,
                            &f.meta.script,
                            100_000_000_000,
                        ))
                        .output_data(
                            f.output_meta_data(
                                flags,
                                60,
                                Some(input_lock_authority(f.lock.script_hash)),
                            )
                            .pack(),
                        );
                } else {
                    tx = tx.cell_dep(cell_dep(f.live_meta_dep(flags, 0, true).previous_output()));
                }
                let tx = f.complete(
                    tx.output(typed_output(
                        &f.other_lock.script,
                        &f.xudt.script,
                        100_000_000_000,
                    ))
                    .output_data(udt_amount_bytes(60).pack())
                    .build(),
                );
                if denied {
                    crate::assertions::expect_input_type_failure(
                        &f.context,
                        &tx,
                        0,
                        &f.xudt.script,
                        61,
                    );
                } else {
                    expect_tx_pass(&f.context, &tx);
                }
            }
        }
    }
}

#[test]
fn xudt_blacklist_mint_rejects_blacklisted_output_lock() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED, 0, true);
    let funding = create_funding_input(&mut fixture.context, &fixture.lock.script, 100_000_000_000);
    let proof =
        fixture.live_access_list_input(full_domain_shard(vec![fixture.other_lock.script_hash]));

    let tx = TransactionBuilder::default()
        .input(funding)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(proof.previous_output()))
        .output(typed_output(
            &fixture.other_lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(50).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, 61);
}

#[test]
fn xudt_whitelist_mint_rejects_non_whitelisted_output_lock() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 0, true);
    let funding = create_funding_input(&mut fixture.context, &fixture.lock.script, 100_000_000_000);
    let proof = fixture.live_access_list_input(full_domain_shard(vec![fixture.lock.script_hash]));

    let tx = TransactionBuilder::default()
        .input(funding)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(proof.previous_output()))
        .output(typed_output(
            &fixture.other_lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(50).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, 61);
}
