use super::*;

fn check_many_holders(flags: u8, output_count: u8, first_tag: u8) {
    let mut fixture = XudtFixture::new();
    let meta_dep = fixture.live_meta_dep(flags, 0, false);
    let input = fixture.live_udt_input(output_count.into());
    let mut holders = vec![fixture.lock.script_hash];
    let mut tx = TransactionBuilder::default()
        .input(input)
        .cell_dep(cell_dep(meta_dep.previous_output()));
    for tag in first_tag..first_tag + output_count {
        let lock = always_success_lock(&mut fixture.context, Bytes::from(vec![tag]));
        holders.push(lock.script_hash);
        tx = tx
            .output(typed_output(
                &lock.script,
                &fixture.xudt.script,
                100_000_000_000,
            ))
            .output_data(udt_amount_bytes(1).pack());
    }

    // Supply every holder for a whitelist and an empty covering proof for a blacklist.
    if flags & CONFIG_ACCESS_WHITELIST != 0 {
        holders.sort();
    } else {
        holders.clear();
    }
    let proof = fixture.live_access_list_input(full_domain_shard(holders));
    let tx = fixture.complete(tx.cell_dep(cell_dep(proof.previous_output())).build());
    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_whitelist_accepts_many_output_locks_in_batches() {
    check_many_holders(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 70, 10);
}

#[test]
fn xudt_whitelist_accepts_sixty_five_checked_locks() {
    check_many_holders(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 64, 90);
}

#[test]
fn xudt_blacklist_accepts_many_unlisted_output_locks_in_batches() {
    check_many_holders(CONFIG_ACCESS_ENABLED, 70, 80);
}

#[test]
fn xudt_whitelist_restarts_shard_scan_for_the_next_batch() {
    for include_low_proof in [true, false] {
        let mut f = XudtFixture::new();
        let meta = f.live_meta_dep(CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST, 0, false);
        let mut locks = [
            (f.lock.script_hash, f.lock.script.clone()),
            (f.other_lock.script_hash, f.other_lock.script.clone()),
        ];
        locks.sort_by_key(|(hash, _)| *hash);
        let [(low_hash, low), (high_hash, high)] = locks;
        let mut tx = TransactionBuilder::default()
            .input(f.live_udt_input_with_lock(&high, 64))
            .cell_dep(cell_dep(meta.previous_output()));
        if include_low_proof {
            let proof = f.live_access_list_input(custom_shard(low_hash, low_hash, vec![low_hash]));
            tx = tx.cell_dep(cell_dep(proof.previous_output()));
        }
        let proof = f.live_access_list_input(custom_shard(high_hash, high_hash, vec![high_hash]));
        tx = tx.cell_dep(cell_dep(proof.previous_output()));

        // The input and 63 outputs fill one batch before deduplication.
        for index in 0..64 {
            let lock = if index == 63 { &low } else { &high };
            tx = tx
                .output(typed_output(lock, &f.xudt.script, 100_000_000_000))
                .output_data(udt_amount_bytes(1).pack());
        }
        let tx = f.complete(tx.build());
        if include_low_proof {
            expect_tx_pass(&f.context, &tx);
        } else {
            expect_tx_fail_with_code(&f.context, &tx, 61);
        }
    }
}

#[derive(Clone, Copy)]
enum Proofs {
    Ordered,
    Missing,
    Reversed,
    Merged,
    Denied,
}

fn check_mixed_proofs(white: bool, total: u128, proofs: Proofs, error: Option<i8>) {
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
                Some(if white { 61 } else { 60 }),
            );
            check_mixed_proofs(white, total, Proofs::Reversed, Some(60));
            check_mixed_proofs(white, total, Proofs::Denied, Some(61));
        }
    }
}
