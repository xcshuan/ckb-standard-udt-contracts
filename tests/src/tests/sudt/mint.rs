use super::*;

#[test]
fn sudt_mint_with_dynamic_linking_authority_passes() {
    sudt_mint_with_plugin_authority(AuthorityPlugin::DynamicLinking("authority-dl-allow"), None);
}

#[test]
fn sudt_mint_with_dynamic_linking_authority_denies() {
    sudt_mint_with_plugin_authority(
        AuthorityPlugin::DynamicLinking("authority-dl-deny"),
        Some(51),
    );
}

#[test]
fn sudt_mint_with_spawn_authority_passes() {
    sudt_mint_with_plugin_authority(AuthorityPlugin::Spawn("authority-spawn-allow"), None);
}

#[test]
fn sudt_mint_with_spawn_authority_denies() {
    sudt_mint_with_plugin_authority(AuthorityPlugin::Spawn("authority-spawn-deny"), Some(51));
}

#[test]
fn sudt_mint_requires_meta_and_untracked_mint_authority() {
    let mut fixture = SudtFixture::new();
    let tx = TransactionBuilder::default()
        .input(fixture.live_udt_input(10))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.udt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(11).pack())
        .build();
    let tx = fixture.complete(tx);

    crate::assertions::expect_input_type_failure(&fixture.context, &tx, 0, &fixture.udt.script, 41);

    for (mint, code) in [(None, 50), (Some(input_lock_authority([42; 32])), 51)] {
        let meta = create_typed_cell(
            &mut fixture.context,
            &fixture.lock.script,
            &fixture.meta.script,
            100_000_000_000,
            untracked_meta_data(mint),
        );
        let with_meta = tx.as_advanced_builder().cell_dep(cell_dep(meta)).build();
        crate::assertions::expect_input_type_failure(
            &fixture.context,
            &with_meta,
            0,
            &fixture.udt.script,
            code,
        );
    }
}

#[test]
fn sudt_tracked_mint_requires_meta_input() {
    let mut fixture = SudtFixture::new();
    let meta_dep = fixture.live_meta_input(0, false);
    let funding = create_funding_input(&mut fixture.context, &fixture.lock.script, 100_000_000_000);

    let tx = TransactionBuilder::default()
        .input(funding)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.udt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(50).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, 43);
}

#[test]
fn sudt_mint_allows_visible_meta_with_non_whitelisted_lock() {
    let mut fixture = SudtFixture::new();
    let meta_lock = non_whitelisted_lock(&mut fixture.context);
    let meta_dep = create_typed_cell(
        &mut fixture.context,
        &meta_lock.script,
        &fixture.meta.script,
        100_000_000_000,
        untracked_meta_data(Some(input_lock_authority(fixture.lock.script_hash))),
    );
    let funding = create_funding_input(&mut fixture.context, &fixture.lock.script, 100_000_000_000);

    let tx = TransactionBuilder::default()
        .input(funding)
        .cell_dep(cell_dep(meta_dep))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.udt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(50).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn sudt_tracked_mint_updates_supply() {
    let mut fixture = SudtFixture::new();
    for (mint, expected) in [
        (None, Some(50)),
        (Some([42; 32]), Some(51)),
        (Some(fixture.lock.script_hash), None),
    ] {
        let meta_input = fixture.live_meta_input_with_authority(0, mint.map(input_lock_authority));
        let funding =
            create_funding_input(&mut fixture.context, &fixture.lock.script, 100_000_000_000);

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
                &fixture.udt.script,
                100_000_000_000,
            ))
            .output_data(tracked_meta_data(50, mint).pack())
            .output_data(udt_amount_bytes(50).pack())
            .build();
        let tx = fixture.complete(tx);

        if let Some(code) = expected {
            crate::assertions::expect_input_type_failure(
                &fixture.context,
                &tx,
                0,
                &fixture.meta.script,
                code,
            );
        } else {
            expect_tx_pass(&fixture.context, &tx);
            let input = tx.inputs().get(0).unwrap().previous_output();
            let redundant = tx.as_advanced_builder().cell_dep(cell_dep(input)).build();
            expect_tx_pass(&fixture.context, &redundant);
        }
    }
}

#[test]
fn sudt_tracked_mint_adds_to_existing_supply() {
    let mut fixture = SudtFixture::new();
    let meta_input = fixture.live_meta_input(100, true);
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
            &fixture.udt.script,
            100_000_000_000,
        ))
        .output_data(tracked_meta_data(125, Some(fixture.lock.script_hash)).pack())
        .output_data(udt_amount_bytes(25).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn sudt_tracked_mint_updates_supply_with_many_outputs() {
    let mut fixture = SudtFixture::new();
    let output_count = 20u128;
    let meta_input = fixture.live_meta_input(0, true);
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
        .output_data(tracked_meta_data(output_count, Some(fixture.lock.script_hash)).pack());
    for _ in 0..output_count {
        builder = builder
            .output(typed_output(
                &fixture.lock.script,
                &fixture.udt.script,
                100_000_000_000,
            ))
            .output_data(udt_amount_bytes(1).pack());
    }
    let tx = fixture.complete(builder.build());

    expect_tx_pass(&fixture.context, &tx);
}
