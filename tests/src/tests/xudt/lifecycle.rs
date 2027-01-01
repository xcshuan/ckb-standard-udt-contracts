use super::*;

#[test]
fn zero_balance_cleanup_requires_an_empty_output_group() {
    for flags in [None, Some(CONFIG_PAUSED), Some(CONFIG_ACCESS_ENABLED)] {
        let mut f = XudtFixture::new();
        let mut tx = TransactionBuilder::default()
            .input(f.live_udt_input(0))
            .input(f.live_udt_input(0));
        if let Some(flags) = flags {
            tx = tx.cell_dep(cell_dep(f.live_meta_dep(flags, 0, false).previous_output()));
        }
        let cleanup = f.complete(tx.build());
        expect_tx_pass(&f.context, &cleanup);

        let transfer = cleanup
            .as_advanced_builder()
            .output(typed_output(
                &f.lock.script,
                &f.xudt.script,
                100_000_000_000,
            ))
            .output_data(udt_amount_bytes(0).pack())
            .build();
        let code = match flags {
            None => 41,
            Some(CONFIG_PAUSED) => 45,
            _ => 60,
        };
        crate::assertions::expect_input_type_failure(
            &f.context,
            &transfer,
            0,
            &f.xudt.script,
            code,
        );
    }
}

#[test]
fn xudt_transfer_requires_meta() {
    let mut fixture = XudtFixture::new();
    let udt_input = fixture.live_udt_input(100);

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, 41);
}

#[test]
fn xudt_transfer_can_split_amount_across_outputs() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(0, 0, true);
    let udt_input = fixture.live_udt_input(100);
    let funding = create_funding_input(&mut fixture.context, &fixture.lock.script, 100_000_000_000);

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .input(funding)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(50).pack())
        .output_data(udt_amount_bytes(50).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_paused_rejects_transfer_and_mint() {
    let mut transfer = XudtFixture::new();
    let meta_dep = transfer.live_meta_dep(CONFIG_PAUSED, 0, true);
    let udt_input = transfer.live_udt_input(100);
    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .output(typed_output(
            &transfer.lock.script,
            &transfer.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .build();
    let tx = transfer.complete(tx);
    expect_tx_fail_with_code(&transfer.context, &tx, 45);

    let mut mint = XudtFixture::new();
    let meta_input = mint.live_meta_input(CONFIG_SUPPLY_TRACKED | CONFIG_PAUSED, 0, true);
    let funding = create_funding_input(&mut mint.context, &mint.lock.script, 100_000_000_000);
    let tx = TransactionBuilder::default()
        .input(meta_input)
        .input(funding)
        .output(typed_output(
            &mint.lock.script,
            &mint.meta.script,
            100_000_000_000,
        ))
        .output(typed_output(
            &mint.lock.script,
            &mint.xudt.script,
            100_000_000_000,
        ))
        .output_data(
            xudt_meta_data(
                CONFIG_SUPPLY_TRACKED | CONFIG_PAUSED,
                50,
                Some(input_lock_authority(mint.lock.script_hash)),
                Vec::new(),
            )
            .pack(),
        )
        .output_data(udt_amount_bytes(50).pack())
        .build();
    let tx = mint.complete(tx);
    expect_tx_fail_with_code(&mint.context, &tx, 45);
}

#[test]
fn xudt_paused_allows_user_destruction() {
    let mut fixture = XudtFixture::new();
    let udt_input = fixture.live_udt_input(100);

    let meta = fixture.live_meta_dep(CONFIG_PAUSED, 0, true);
    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta.previous_output()))
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_user_destruction_allows_capacity_output() {
    let mut fixture = XudtFixture::new();
    let udt_input = fixture.live_udt_input(100);

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .output(normal_output(&fixture.lock.script, 100_000_000_000))
        .output_data(Bytes::new().pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_transfer_rejects_bad_meta_inputs_even_with_a_valid_dependency() {
    // Use a permissive Meta fixture so only the token script can reject the input.
    for (count, expected_error) in [(1, 40), (2, 42)] {
        let mut fixture = XudtFixture::new_with_always_success_meta();
        let dep = fixture.live_meta_dep(0, 0, false);
        let mut tx = TransactionBuilder::default()
            .input(fixture.live_udt_input(100))
            .cell_dep(cell_dep(dep.previous_output()))
            .output(typed_output(
                &fixture.lock.script,
                &fixture.xudt.script,
                100_000_000_000,
            ))
            .output_data(udt_amount_bytes(100).pack());
        // Duplicate matches take precedence over a decode error in the first cell.
        for _ in 0..count {
            let out_point = create_typed_cell(
                &mut fixture.context,
                &fixture.lock.script,
                &fixture.meta.script,
                100_000_000_000,
                Bytes::new(),
            );
            tx = tx.input(CellInput::new(out_point, 0));
        }
        let tx = fixture.complete(tx.build());
        expect_tx_fail_with_code(&fixture.context, &tx, expected_error);
    }
}
