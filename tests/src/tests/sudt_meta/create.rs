use super::*;

fn create_meta_tx(
    current_supply: u128,
    outputs: Vec<Bytes>,
    fake_amount: Option<u128>,
    valid_type_id: bool,
) -> (Context, TransactionView) {
    let mut context = Context::default();
    let lock = always_success_lock(&mut context);
    let input = create_funding_input(&mut context, &lock.script, 1_000_000_000_000);
    let type_id = if valid_type_id {
        calculate_type_id(&input, 0)
    } else {
        [1; 32]
    };
    let meta = meta_script(&mut context, Bytes::from(type_id.to_vec()));
    let udt = udt_script(&mut context, meta.script_hash);
    let mut tx = TransactionBuilder::default()
        .input(input)
        .output(typed_output(&lock.script, &meta.script, 100_000_000_000))
        .output_data(tracked_meta_data(current_supply).pack())
        .cell_dep(cell_dep_for_script(&lock))
        .cell_dep(cell_dep_for_script(&meta))
        .cell_dep(cell_dep_for_script(&udt));
    for data in outputs {
        tx = tx
            .output(typed_output(&lock.script, &udt.script, 100_000_000_000))
            .output_data(data.pack());
    }
    if let Some(amount) = fake_amount {
        let fake = fake_data2_script(&mut context, meta.script_hash);
        tx = tx
            .output(typed_output(&lock.script, &fake.script, 100_000_000_000))
            .output_data(udt_amount_bytes(amount).pack())
            .cell_dep(cell_dep_for_script(&fake));
    }
    let tx = context.complete_tx(tx.build());
    (context, tx)
}

#[test]
fn sudt_meta_create_tracked_supply_matches_initial_outputs() {
    let (context, tx) = create_meta_tx(100, vec![udt_amount_bytes(100)], None, true);

    expect_tx_pass(&context, &tx);
}

#[test]
fn sudt_meta_create_tracked_supply_mismatch_rejects() {
    let (context, tx) = create_meta_tx(101, vec![udt_amount_bytes(100)], None, true);

    expect_tx_fail_with_code(&context, &tx, 31);
}

#[test]
fn sudt_meta_create_ignores_fake_data2_udt_outputs() {
    let (context, tx) = create_meta_tx(100, vec![], Some(100), true);

    expect_tx_fail_with_code(&context, &tx, 31);
}

#[test]
fn sudt_meta_create_rejects_short_same_token_udt_data() {
    let (context, tx) = create_meta_tx(0, vec![Bytes::from(vec![0u8; 15])], None, true);

    expect_tx_fail_with_any_code(&context, &tx, &[30, 31]);
}

#[test]
fn sudt_meta_create_rejects_same_token_udt_sum_overflow() {
    let (context, tx) = create_meta_tx(
        0,
        vec![udt_amount_bytes(u128::MAX), udt_amount_bytes(1)],
        None,
        true,
    );

    expect_tx_fail_with_code(&context, &tx, 31);
}

#[test]
fn sudt_meta_create_rejects_type_id_mismatch() {
    let (context, tx) = create_meta_tx(100, vec![udt_amount_bytes(100)], None, false);

    expect_tx_fail_with_code(&context, &tx, 10);
}

#[test]
fn sudt_meta_rejects_supply_tracking_bit_change() {
    let (context, tx) = update_meta_tx(
        tracked_meta_data(0),
        build_sudt_meta_bytes(0, 0, None, None),
    );

    expect_tx_fail_with_code(&context, &tx, 32);
}

#[test]
fn sudt_meta_rejects_untracked_nonzero_supply() {
    let mut context = Context::default();
    let lock = always_success_lock(&mut context);
    let meta_out_point = context.deploy_cell(load_binary("sudt-meta"));
    let input = create_funding_input(&mut context, &lock.script, 1_000_000_000_000);
    let type_id = calculate_type_id(&input, 0);
    let meta_script = context
        .build_script_with_hash_type(
            &meta_out_point,
            ScriptHashType::Data2,
            Bytes::from(type_id.to_vec()),
        )
        .expect("build meta script");
    let meta_script_hash = script_hash(&meta_script);
    let meta = DeployedScript {
        out_point: meta_out_point,
        script: meta_script,
        script_hash: meta_script_hash,
    };
    let udt = udt_script(&mut context, meta.script_hash);
    let tx = TransactionBuilder::default()
        .input(input)
        .output(typed_output(&lock.script, &meta.script, 100_000_000_000))
        .output_data(untracked_nonzero_meta_data(100).pack())
        .cell_dep(cell_dep_for_script(&lock))
        .cell_dep(cell_dep_for_script(&meta))
        .cell_dep(cell_dep_for_script(&udt))
        .build();
    let tx = context.complete_tx(tx);

    expect_tx_fail_with_code(&context, &tx, 31);
}
