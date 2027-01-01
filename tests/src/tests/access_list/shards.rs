use super::*;

#[test]
fn shard_headers_are_checked_on_both_sides() {
    let valid = full_domain_shard(vec![entry(1)]);
    let mut wrong_count = valid.to_vec();
    wrong_count[76] = 2;
    let mut reversed = valid.to_vec();
    reversed[12] = 1;
    reversed[44] = 0;
    for invalid in [valid.slice(..79), wrong_count.into(), reversed.into()] {
        for (input, output) in [(invalid.clone(), valid.clone()), (valid.clone(), invalid)] {
            let case =
                access_list_update_tx(CONFIG_ACCESS_ENABLED, true, vec![input], vec![output]);
            expect_tx_fail_with_code(&case.context, &case.tx, 60);
        }
    }
}

#[test]
fn shard_entries_are_scanned_only_on_output() {
    let valid = custom_shard([0; 32], prefix_end(0x7f), vec![entry(1), entry(2)]);
    for second in [entry(1), entry(0), prefix_entry(0x80)] {
        // Keep the header intact. Duplicate, unsorted and out-of-range entries
        // must never become live through this type script.
        let mut raw = valid.to_vec();
        raw[112..144].copy_from_slice(&second);
        let invalid = Bytes::from(raw);
        let write = access_list_update_tx(
            CONFIG_ACCESS_ENABLED,
            true,
            vec![valid.clone()],
            vec![invalid.clone()],
        );
        expect_tx_fail_with_code(&write.context, &write.tx, 60);

        // Only the mock context can inject this input. It isolates the header-only read.
        let read = access_list_update_tx(
            CONFIG_ACCESS_ENABLED,
            true,
            vec![invalid],
            vec![valid.clone()],
        );
        expect_tx_pass(&read.context, &read.tx);
    }
}

#[test]
fn access_list_whitelist_allows_same_range_insert_delete() {
    let case = access_list_transition_tx(
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        true,
        vec![custom_shard([0u8; 32], prefix_end(0x0f), vec![entry(0x10)])],
        vec![custom_shard(
            [0u8; 32],
            prefix_end(0x0f),
            vec![entry(0x10), entry(0x20)],
        )],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_whitelist_allows_same_range_delete() {
    let case = access_list_transition_tx(
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        true,
        vec![custom_shard(
            [0u8; 32],
            prefix_end(0x0f),
            vec![entry(0x10), entry(0x20)],
        )],
        vec![custom_shard([0u8; 32], prefix_end(0x0f), vec![entry(0x10)])],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_whitelist_allows_split() {
    let case = access_list_transition_tx(
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        true,
        vec![custom_shard(
            [0u8; 32],
            prefix_end(0x2f),
            vec![prefix_entry(0x08), prefix_entry(0x20)],
        )],
        vec![
            custom_shard([0u8; 32], prefix_end(0x0f), vec![prefix_entry(0x08)]),
            custom_shard(
                prefix_start(0x10),
                prefix_end(0x2f),
                vec![prefix_entry(0x20)],
            ),
        ],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_whitelist_allows_merge() {
    let case = access_list_transition_tx(
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        true,
        vec![
            custom_shard([0u8; 32], prefix_end(0x0f), vec![prefix_entry(0x08)]),
            custom_shard(
                prefix_start(0x10),
                prefix_end(0x2f),
                vec![prefix_entry(0x20)],
            ),
        ],
        vec![custom_shard(
            [0u8; 32],
            prefix_end(0x2f),
            vec![prefix_entry(0x08), prefix_entry(0x20)],
        )],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_whitelist_allows_split_that_changes_entries() {
    let case = access_list_transition_tx(
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        true,
        vec![custom_shard(
            [0u8; 32],
            prefix_end(0x2f),
            vec![prefix_entry(0x08)],
        )],
        vec![
            custom_shard([0u8; 32], prefix_end(0x0f), vec![prefix_entry(0x08)]),
            custom_shard(
                prefix_start(0x10),
                prefix_end(0x2f),
                vec![prefix_entry(0x20)],
            ),
        ],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_whitelist_allows_boundary_rewrite_with_entry_changes() {
    let case = access_list_transition_tx(
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        true,
        vec![
            custom_shard([0u8; 32], prefix_end(0x0f), vec![prefix_entry(0x08)]),
            custom_shard(
                prefix_start(0x10),
                prefix_end(0x2f),
                vec![prefix_entry(0x20)],
            ),
        ],
        vec![
            custom_shard(
                [0u8; 32],
                prefix_end(0x1f),
                vec![prefix_entry(0x08), prefix_entry(0x18)],
            ),
            custom_shard(
                prefix_start(0x20),
                prefix_end(0x2f),
                vec![prefix_entry(0x20)],
            ),
        ],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_blacklist_allows_local_same_range_insert_delete() {
    let case = access_list_transition_tx(
        CONFIG_ACCESS_ENABLED,
        CONFIG_ACCESS_ENABLED,
        true,
        vec![custom_shard([0u8; 32], prefix_end(0x0f), vec![entry(0x10)])],
        vec![custom_shard(
            [0u8; 32],
            prefix_end(0x0f),
            vec![entry(0x10), entry(0x20)],
        )],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_blacklist_allows_local_same_range_delete() {
    let case = access_list_transition_tx(
        CONFIG_ACCESS_ENABLED,
        CONFIG_ACCESS_ENABLED,
        true,
        vec![custom_shard(
            [0u8; 32],
            prefix_end(0x0f),
            vec![entry(0x10), entry(0x20)],
        )],
        vec![custom_shard([0u8; 32], prefix_end(0x0f), vec![entry(0x10)])],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_blacklist_allows_local_split() {
    let case = access_list_transition_tx(
        CONFIG_ACCESS_ENABLED,
        CONFIG_ACCESS_ENABLED,
        true,
        vec![custom_shard(
            [0u8; 32],
            prefix_end(0x2f),
            vec![prefix_entry(0x08), prefix_entry(0x20)],
        )],
        vec![
            custom_shard([0u8; 32], prefix_end(0x0f), vec![prefix_entry(0x08)]),
            custom_shard(
                prefix_start(0x10),
                prefix_end(0x2f),
                vec![prefix_entry(0x20)],
            ),
        ],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_blacklist_allows_local_merge() {
    let case = access_list_transition_tx(
        CONFIG_ACCESS_ENABLED,
        CONFIG_ACCESS_ENABLED,
        true,
        vec![
            custom_shard([0u8; 32], prefix_end(0x0f), vec![prefix_entry(0x08)]),
            custom_shard(
                prefix_start(0x10),
                prefix_end(0x2f),
                vec![prefix_entry(0x20)],
            ),
        ],
        vec![custom_shard(
            [0u8; 32],
            prefix_end(0x2f),
            vec![prefix_entry(0x08), prefix_entry(0x20)],
        )],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_blacklist_rejects_coverage_shrink() {
    let case = access_list_update_tx(
        CONFIG_ACCESS_ENABLED,
        true,
        vec![full_domain_shard(Vec::new())],
        vec![custom_shard([0; 32], prefix_end(0x7f), Vec::new())],
    );

    expect_tx_fail_with_code(&case.context, &case.tx, 61);
}

#[test]
fn access_list_blacklist_accepts_deep_cut() {
    let case = access_list_update_tx(
        CONFIG_ACCESS_ENABLED,
        true,
        vec![full_domain_shard(Vec::new())],
        vec![
            bounded_shard(0x00, 0x0f, Vec::new()),
            tail_shard(0x10, Vec::new()),
        ],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_rejects_overlapping_shards() {
    let case = access_list_update_tx(
        CONFIG_ACCESS_ENABLED,
        true,
        vec![full_domain_shard(Vec::new())],
        vec![
            custom_shard([0; 32], prefix_end(0x8f), Vec::new()),
            custom_shard(prefix_start(0x80), [255; 32], Vec::new()),
        ],
    );

    expect_tx_fail_with_code(&case.context, &case.tx, 61);
}

#[test]
fn access_list_blacklist_allows_same_range_insert_delete() {
    let case = access_list_update_tx(
        CONFIG_ACCESS_ENABLED,
        true,
        vec![full_domain_shard(vec![entry(0x10)])],
        vec![full_domain_shard(vec![entry(0x10), entry(0x20)])],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_blacklist_allows_same_range_delete() {
    let case = access_list_update_tx(
        CONFIG_ACCESS_ENABLED,
        true,
        vec![full_domain_shard(vec![entry(0x10), entry(0x20)])],
        vec![full_domain_shard(vec![entry(0x10)])],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_blacklist_allows_split() {
    let case = access_list_update_tx(
        CONFIG_ACCESS_ENABLED,
        true,
        vec![full_domain_shard(vec![
            prefix_entry(0x08),
            prefix_entry(0x20),
        ])],
        vec![
            custom_shard([0u8; 32], prefix_end(0x0f), vec![prefix_entry(0x08)]),
            custom_shard(prefix_start(0x10), [0xffu8; 32], vec![prefix_entry(0x20)]),
        ],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_blacklist_allows_merge() {
    let case = access_list_update_tx(
        CONFIG_ACCESS_ENABLED,
        true,
        vec![
            custom_shard([0u8; 32], prefix_end(0x0f), vec![prefix_entry(0x08)]),
            custom_shard(prefix_start(0x10), [0xffu8; 32], vec![prefix_entry(0x20)]),
        ],
        vec![full_domain_shard(vec![
            prefix_entry(0x08),
            prefix_entry(0x20),
        ])],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_blacklist_allows_split_that_changes_entries() {
    let case = access_list_update_tx(
        CONFIG_ACCESS_ENABLED,
        true,
        vec![full_domain_shard(vec![prefix_entry(0x08)])],
        vec![
            custom_shard([0u8; 32], prefix_end(0x0f), vec![prefix_entry(0x08)]),
            custom_shard(prefix_start(0x10), [0xffu8; 32], vec![prefix_entry(0x20)]),
        ],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_blacklist_allows_boundary_rewrite_with_entry_changes() {
    let case = access_list_update_tx(
        CONFIG_ACCESS_ENABLED,
        true,
        vec![
            custom_shard([0u8; 32], prefix_end(0x0f), vec![prefix_entry(0x08)]),
            custom_shard(prefix_start(0x10), [0xffu8; 32], vec![prefix_entry(0x20)]),
        ],
        vec![
            custom_shard(
                [0u8; 32],
                prefix_end(0x1f),
                vec![prefix_entry(0x08), prefix_entry(0x18)],
            ),
            custom_shard(prefix_start(0x20), [0xffu8; 32], vec![prefix_entry(0x20)]),
        ],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_blacklist_allows_large_split() {
    let entries = numbered_entries(4096);
    let mut first_half_end = [0xffu8; 32];
    first_half_end[0] = 0x7f;
    let mut second_half_start = [0u8; 32];
    second_half_start[0] = 0x80;

    let case = access_list_update_tx(
        CONFIG_ACCESS_ENABLED,
        true,
        vec![full_domain_shard(entries.clone())],
        vec![
            custom_shard([0u8; 32], first_half_end, entries),
            custom_shard(second_half_start, [0xffu8; 32], Vec::new()),
        ],
    );

    expect_tx_pass_with_cycles(&case.context, &case.tx, 100_000_000);
}

#[test]
fn access_list_deep_split_and_merge_preserve_all_boundary_entries() {
    use standard_udt_types::metadata::{AccessListRange, AccessListShard};
    for depth in [0, 4, 8, 15, 255] {
        let mut range = AccessListRange::FULL;
        for _ in 0..depth {
            range = range.split().unwrap().0;
        }
        let (l, r) = range.split().unwrap();
        let mut entries = vec![l.start, l.end, r.start, r.end];
        entries.dedup();
        let parent = AccessListShard { range, entries };
        let (a, b) = parent.clone().split().unwrap();
        let whole = vec![Bytes::from(parent.to_bytes().unwrap())];
        let pair = vec![
            Bytes::from(a.to_bytes().unwrap()),
            Bytes::from(b.to_bytes().unwrap()),
        ];
        for (input, output) in [(whole.clone(), pair.clone()), (pair, whole)] {
            let case = access_list_update_tx(CONFIG_ACCESS_ENABLED, true, input, output);
            expect_tx_pass(&case.context, &case.tx);
        }
    }
}

#[test]
fn access_list_rejects_discontinuity_on_either_side_and_wraparound() {
    let first = bounded_shard(0, 15, vec![]);
    let last = tail_shard(16, vec![]);
    let full = vec![full_domain_shard(vec![])];
    for bad in [
        vec![first.clone(), tail_shard(17, vec![])],
        vec![first.clone(), tail_shard(15, vec![])],
        vec![last, first.clone()],
        vec![full[0].clone(), first],
    ] {
        for (input, output) in [(bad.clone(), full.clone()), (full.clone(), bad)] {
            let case = access_list_update_tx(CONFIG_ACCESS_ENABLED, true, input, output);
            expect_tx_fail_with_code(&case.context, &case.tx, 61);
        }
    }
}

#[test]
fn access_list_local_edit_cannot_remove_the_last_output() {
    let case = access_list_update_tx(
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        true,
        vec![shard(0x00, 0x0f, Vec::new())],
        Vec::new(),
    );

    expect_tx_fail_with_code(&case.context, &case.tx, 61);
}
