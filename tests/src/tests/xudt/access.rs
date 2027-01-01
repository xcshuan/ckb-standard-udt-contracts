use super::*;

impl XudtFixture {
    fn live_access_meta_dep(&mut self, flags: u8) -> CellInput {
        let role = Some(input_lock_authority(self.lock.script_hash));
        let data = crate::test_helpers::with_xudt_admin(
            xudt_meta_data_with_authorities(flags, 0, None, None, role, vec![]),
            Some(input_lock_authority([77; 32])),
        );
        let point = create_typed_cell(
            &mut self.context,
            &self.lock.script,
            &self.meta.script,
            100_000_000_000,
            data,
        );
        CellInput::new_builder().previous_output(point).build()
    }
}

#[test]
fn xudt_blacklist_rejects_listed_input_lock() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED, 0, false);
    let udt_input = fixture.live_udt_input(100);
    let access_list =
        fixture.live_access_list_input(full_domain_shard(vec![fixture.lock.script_hash]));

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(access_list.previous_output()))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, 61);
}

#[test]
fn xudt_blacklist_rejects_missing_non_membership_proof() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED, 0, false);
    let udt_input = fixture.live_udt_input(100);
    let non_covering =
        fixture.live_access_list_input(custom_shard([0u8; 32], [0u8; 32], Vec::new()));

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(non_covering.previous_output()))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, 60);
}

#[test]
fn xudt_blacklist_accepts_covering_non_membership_proof() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED, 0, false);
    let udt_input = fixture.live_udt_input(100);
    let proof = fixture.live_access_list_input(exact_shard(fixture.lock.script_hash, Vec::new()));

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(proof.previous_output()))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_blacklist_rejects_blacklisted_output_lock() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED, 0, false);
    let udt_input = fixture.live_udt_input(100);
    let proof =
        fixture.live_access_list_input(full_domain_shard(vec![fixture.other_lock.script_hash]));

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(proof.previous_output()))
        .output(typed_output(
            &fixture.other_lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, 61);
}

#[test]
fn xudt_whitelist_rejects_missing_input_lock() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 0, false);
    let udt_input = fixture.live_udt_input(100);
    let access_list =
        fixture.live_access_list_input(full_domain_shard(vec![fixture.other_lock.script_hash]));

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(access_list.previous_output()))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, 61);
}

#[test]
fn xudt_whitelist_rejects_non_whitelisted_output_lock() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 0, false);
    let udt_input = fixture.live_udt_input(100);
    let proof = fixture.live_access_list_input(full_domain_shard(vec![fixture.lock.script_hash]));

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(proof.previous_output()))
        .output(typed_output(
            &fixture.other_lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, 61);
}

#[test]
fn xudt_whitelist_accepts_covering_membership_proof() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 0, false);
    let udt_input = fixture.live_udt_input(100);
    let proof = fixture.live_access_list_input(exact_shard(
        fixture.lock.script_hash,
        vec![fixture.lock.script_hash],
    ));

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(proof.previous_output()))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_whitelist_accepts_membership_proofs_across_multiple_shards() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 0, false);
    let udt_input = fixture.live_udt_input(100);
    let input_lock_hash = fixture.lock.script_hash;
    let input_shard_start = input_lock_hash[0] & 0xf0;
    let mut output_lock = None;

    for index in 0..32 {
        let lock = always_success_lock(&mut fixture.context, Bytes::from(vec![index as u8 + 30]));
        if lock.script_hash[0] & 0xf0 != input_shard_start {
            output_lock = Some(lock);
            break;
        }
    }

    let output_lock = output_lock.expect("distinct shard output lock");
    let input_proof =
        fixture.live_access_list_input(exact_shard(input_lock_hash, vec![input_lock_hash]));
    let output_proof = fixture.live_access_list_input(exact_shard(
        output_lock.script_hash,
        vec![output_lock.script_hash],
    ));
    let mut proof_deps = vec![
        input_proof.previous_output(),
        output_proof.previous_output(),
    ];
    proof_deps.sort_by_key(|out_point| {
        let lock_hash = if out_point == &input_proof.previous_output() {
            input_lock_hash
        } else {
            output_lock.script_hash
        };
        lock_hash[0] & 0xf0
    });

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(proof_deps[0].clone()))
        .cell_dep(cell_dep(proof_deps[1].clone()))
        .output(typed_output(
            &output_lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_whitelist_ignores_non_data2_access_list_shards() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 0, false);
    let udt_input = fixture.live_udt_input(100);
    let fake_access_list = fixture.live_access_list_input_with_hash_type(
        ScriptHashType::Data,
        full_domain_shard(vec![fixture.lock.script_hash]),
    );

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(fake_access_list.previous_output()))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, 61);
}

#[test]
fn xudt_whitelist_rejects_input_access_list_as_transfer_proof() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_access_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST);
    let udt_input = fixture.live_udt_input(100);
    let access_input =
        fixture.live_access_list_input(full_domain_shard(vec![fixture.lock.script_hash]));

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .input(access_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.access_list.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .output_data(full_domain_shard(vec![fixture.lock.script_hash]).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, 61);
}

#[test]
fn xudt_rejects_unordered_access_list_cell_dep_proofs() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 0, false);
    let udt_input = fixture.live_udt_input(100);
    let input_proof = fixture.live_access_list_input(exact_shard(
        fixture.lock.script_hash,
        vec![fixture.lock.script_hash],
    ));
    let output_proof = fixture.live_access_list_input(exact_shard(
        fixture.other_lock.script_hash,
        vec![fixture.other_lock.script_hash],
    ));

    let (first, second) = {
        let input_start = fixture.lock.script_hash[0] & 0xf0;
        let output_start = fixture.other_lock.script_hash[0] & 0xf0;
        if input_start <= output_start {
            (
                output_proof.previous_output(),
                input_proof.previous_output(),
            )
        } else {
            (
                input_proof.previous_output(),
                output_proof.previous_output(),
            )
        }
    };

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(first))
        .cell_dep(cell_dep(second))
        .output(typed_output(
            &fixture.other_lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, 60);
}

#[test]
fn xudt_rejects_overlapping_access_list_cell_dep_proofs() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 0, false);
    let udt_input = fixture.live_udt_input(100);
    let first = fixture.live_access_list_input(full_domain_shard(vec![fixture.lock.script_hash]));
    let second = fixture.live_access_list_input(full_domain_shard(Vec::new()));

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(first.previous_output()))
        .cell_dep(cell_dep(second.previous_output()))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, 60);
}

#[test]
fn xudt_transfer_allows_same_meta_access_list_update_with_cell_dep_proof() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_access_meta_dep(CONFIG_ACCESS_ENABLED);
    let udt_input = fixture.live_udt_input(100);
    let access_input = fixture.live_access_list_input(full_domain_shard(Vec::new()));
    let proof = fixture.live_access_list_input(full_domain_shard(Vec::new()));

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .input(access_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(proof.previous_output()))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.xudt.script,
            100_000_000_000,
        ))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.access_list.script,
            100_000_000_000,
        ))
        .output_data(udt_amount_bytes(100).pack())
        .output_data(full_domain_shard(Vec::new()).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_pure_user_destruction_allows_same_meta_access_list_update() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_access_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST);
    let udt_input = fixture.live_udt_input(100);
    let access_input =
        fixture.live_access_list_input(full_domain_shard(vec![fixture.lock.script_hash]));

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .input(access_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .output(typed_output(
            &fixture.lock.script,
            &fixture.access_list.script,
            100_000_000_000,
        ))
        .output_data(full_domain_shard(vec![fixture.lock.script_hash]).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}
