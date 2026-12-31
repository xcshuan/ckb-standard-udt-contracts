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

    expect_tx_fail_with_code(&fixture.context, &tx, "error code 61");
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

    expect_tx_fail_with_code(&fixture.context, &tx, "error code 60");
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

    expect_tx_fail_with_code(&fixture.context, &tx, "error code 61");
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

    expect_tx_fail_with_code(&fixture.context, &tx, "error code 61");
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

    expect_tx_fail_with_code(&fixture.context, &tx, "error code 61");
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
                    crate::fixtures::expect_input_type_failure(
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

    expect_tx_fail_with_code(&fixture.context, &tx, "error code 61");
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

    expect_tx_fail_with_code(&fixture.context, &tx, "error code 61");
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

    expect_tx_fail_with_code(&fixture.context, &tx, "error code 61");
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

    expect_tx_fail_with_code(&fixture.context, &tx, "error code 61");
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

    expect_tx_fail_with_code(&fixture.context, &tx, "error code 60");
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

    expect_tx_fail_with_code(&fixture.context, &tx, "error code 60");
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

#[test]
fn xudt_partial_user_destruction_checks_blacklisted_input_lock() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED, 0, false);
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
        .output_data(udt_amount_bytes(99).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, "error code 61");
}

#[test]
fn xudt_partial_user_destruction_checks_whitelisted_output_lock() {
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
        .output_data(udt_amount_bytes(99).pack())
        .build();
    let tx = fixture.complete(tx);

    expect_tx_fail_with_code(&fixture.context, &tx, "error code 61");
}

#[test]
fn xudt_pure_user_destruction_skips_holder_access() {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 0, false);
    let udt_input = fixture.live_udt_input(100);

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_whitelist_accepts_many_output_locks_in_batches() {
    let mut fixture = XudtFixture::new();
    let output_count = 70u128;
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 0, false);
    let udt_input = fixture.live_udt_input(output_count);
    let mut output_locks = Vec::new();
    let mut entries = vec![fixture.lock.script_hash];
    for index in 0..output_count {
        let lock = always_success_lock(&mut fixture.context, Bytes::from(vec![index as u8 + 10]));
        entries.push(lock.script_hash);
        output_locks.push(lock);
    }
    entries.sort();
    let proof = fixture.live_access_list_input(full_domain_shard(entries));

    let mut builder = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(proof.previous_output()));
    for lock in &output_locks {
        builder = builder
            .output(typed_output(
                &lock.script,
                &fixture.xudt.script,
                100_000_000_000,
            ))
            .output_data(udt_amount_bytes(1).pack());
    }
    let tx = fixture.complete(builder.build());

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_whitelist_accepts_sixty_five_checked_locks() {
    let mut fixture = XudtFixture::new();
    let output_count = 64u128;
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 0, false);
    let udt_input = fixture.live_udt_input(output_count);
    let mut output_locks = Vec::new();
    let mut entries = vec![fixture.lock.script_hash];
    for index in 0..output_count {
        let lock = always_success_lock(&mut fixture.context, Bytes::from(vec![index as u8 + 90]));
        entries.push(lock.script_hash);
        output_locks.push(lock);
    }
    entries.sort();
    let proof = fixture.live_access_list_input(full_domain_shard(entries));

    let mut builder = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(proof.previous_output()));
    for lock in &output_locks {
        builder = builder
            .output(typed_output(
                &lock.script,
                &fixture.xudt.script,
                100_000_000_000,
            ))
            .output_data(udt_amount_bytes(1).pack());
    }
    let tx = fixture.complete(builder.build());

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_blacklist_accepts_many_unlisted_output_locks_in_batches() {
    let mut fixture = XudtFixture::new();
    let output_count = 70u128;
    let meta_dep = fixture.live_meta_dep(CONFIG_ACCESS_ENABLED, 0, false);
    let udt_input = fixture.live_udt_input(output_count);
    let proof = fixture.live_access_list_input(full_domain_shard(Vec::new()));
    let mut output_locks = Vec::new();
    for index in 0..output_count {
        output_locks.push(always_success_lock(
            &mut fixture.context,
            Bytes::from(vec![index as u8 + 80]),
        ));
    }

    let mut builder = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .cell_dep(cell_dep(proof.previous_output()));
    for lock in &output_locks {
        builder = builder
            .output(typed_output(
                &lock.script,
                &fixture.xudt.script,
                100_000_000_000,
            ))
            .output_data(udt_amount_bytes(1).pack());
    }
    let tx = fixture.complete(builder.build());

    expect_tx_pass(&fixture.context, &tx);
}

#[derive(Clone, Copy)]
enum Proofs {
    Ordered,
    Missing,
    Reversed,
    Merged,
    Denied,
}

fn check_mixed_proofs(white: bool, total: u128, proofs: Proofs, error: Option<&str>) {
    use standard_udt_types::metadata::AccessListRange;
    let mut f = XudtFixture::new();
    let flags = CONFIG_ACCESS_ENABLED
        | CONFIG_SUPPLY_TRACKED
        | if white { CONFIG_ACCESS_WHITELIST } else { 0 };
    let mut hashes = [f.lock.script_hash, f.other_lock.script_hash];
    hashes.sort();
    let mut tx = TransactionBuilder::default().input(f.live_udt_input(100));
    let meta = f.live_meta_input(flags, 100, true);
    if total == 100 {
        tx = tx.cell_dep(cell_dep(meta.previous_output()));
    } else {
        tx = tx
            .input(meta)
            .output(typed_output(
                &f.lock.script,
                &f.meta.script,
                100_000_000_000,
            ))
            .output_data(
                f.output_meta_data(flags, total, Some(input_lock_authority(f.lock.script_hash)))
                    .pack(),
            );
    }
    for lock in [&f.lock, &f.other_lock] {
        tx = tx
            .output(typed_output(&lock.script, &f.xudt.script, 100_000_000_000))
            .output_data(udt_amount_bytes(total / 2).pack());
    }
    // Cut at the first differing bit, then refine only the low holder
    // down to a singleton. Missing intermediate CellDeps are legitimate.
    let mut common = AccessListRange::FULL;
    let (mut low, high) = loop {
        let (l, r) = common.split().unwrap();
        if hashes[1] <= l.end {
            common = l;
        } else if hashes[0] >= r.start {
            common = r;
        } else {
            break (l, r);
        }
    };
    while let Some((l, r)) = low.split() {
        low = if hashes[0] <= l.end { l } else { r };
    }
    let entries = |i: usize| {
        if white ^ (matches!(proofs, Proofs::Denied) && i == 1) {
            vec![hashes[i]]
        } else {
            vec![]
        }
    };
    let mut data = vec![
        custom_shard(low.start, low.end, entries(0)),
        custom_shard(high.start, high.end, entries(1)),
    ];
    match proofs {
        Proofs::Reversed => data.reverse(),
        Proofs::Missing => {
            data.pop();
        }
        Proofs::Merged => {
            data = vec![custom_shard(
                common.start,
                common.end,
                [entries(0), entries(1)].concat(),
            )]
        }
        _ => {}
    }
    for shard in data {
        tx = tx.cell_dep(cell_dep(f.live_access_list_input(shard).previous_output()));
    }
    let tx = f.complete(tx.build());
    match error {
        None => expect_tx_pass(&f.context, &tx),
        Some(reason) => expect_tx_fail_with_code(&f.context, &tx, reason),
    }
}

#[test]
fn mixed_depth_proofs_for_transfer_mint_and_protocol_burn() {
    for total in [100, 110, 90] {
        for white in [true, false] {
            check_mixed_proofs(white, total, Proofs::Ordered, None);
            check_mixed_proofs(white, total, Proofs::Merged, None);
            check_mixed_proofs(
                white,
                total,
                Proofs::Missing,
                Some(if white {
                    "error code 61"
                } else {
                    "error code 60"
                }),
            );
            check_mixed_proofs(white, total, Proofs::Reversed, Some("error code 60"));
            check_mixed_proofs(white, total, Proofs::Denied, Some("error code 61"));
        }
    }
}
