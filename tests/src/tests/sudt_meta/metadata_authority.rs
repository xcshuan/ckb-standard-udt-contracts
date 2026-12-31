use super::*;

#[test]
fn sudt_meta_update_metadata_change_requires_metadata_authority() {
    let (context, tx) = update_meta_tx(
        tracked_meta_data(0),
        sudt_meta_data(
            CONFIG_SUPPLY_TRACKED,
            0,
            None,
            None,
            b"new name".to_vec(),
            Vec::new(),
        ),
    );

    expect_tx_fail_with_code(&context, &tx, "error code 50");
}

#[test]
fn sudt_meta_update_rejects_duplicate_output_meta_cells() {
    let (context, tx) = update_meta_tx_with_duplicate_outputs();

    expect_tx_fail_with_code(&context, &tx, "error code 21");
}

#[test]
fn sudt_meta_rejects_noop_update_without_authority() {
    let mut context = Context::default();
    let lock = always_success_lock(&mut context);
    let meta = meta_script(&mut context, Bytes::from(vec![2u8; 32]));
    let meta_data = tracked_meta_data(0);
    let input_out_point = create_typed_cell(
        &mut context,
        &lock.script,
        &meta.script,
        100_000_000_000,
        meta_data.clone(),
    );

    let tx = TransactionBuilder::default()
        .input(
            CellInput::new_builder()
                .previous_output(input_out_point)
                .build(),
        )
        .output(typed_output(&lock.script, &meta.script, 100_000_000_000))
        .output_data(meta_data.pack())
        .cell_dep(cell_dep_for_script(&lock))
        .cell_dep(cell_dep_for_script(&meta))
        .build();
    let tx = context.complete_tx(tx);

    expect_tx_fail_with_code(&context, &tx, "error code 50");
}

#[test]
fn sudt_meta_update_metadata_change_with_input_lock_authority_passes() {
    let (context, tx) = update_meta_tx_with_data(|lock_hash, _| {
        let authority = input_lock_authority(lock_hash);
        (
            sudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                0,
                None,
                Some(authority.clone()),
                Vec::new(),
                Vec::new(),
            ),
            sudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                0,
                None,
                Some(authority),
                b"new name".to_vec(),
                Vec::new(),
            ),
        )
    });

    expect_tx_pass(&context, &tx);
}

#[test]
fn sudt_meta_mint_authority_cannot_update_metadata() {
    let (context, tx) = update_meta_tx_with_data(|lock_hash, _| {
        let authority = input_lock_authority(lock_hash);
        (
            sudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                0,
                Some(authority.clone()),
                None,
                Vec::new(),
                Vec::new(),
            ),
            sudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                0,
                Some(authority),
                None,
                b"new name".to_vec(),
                Vec::new(),
            ),
        )
    });

    expect_tx_fail_with_code(&context, &tx, "error code 50");
}

#[test]
fn sudt_meta_mint_authority_cannot_bypass_broken_metadata_authority() {
    let (context, tx) = update_meta_tx_with_locks(|context, lock_hash, _| {
        let output_lock = always_success_lock(context);
        let plugin =
            deploy_data_script(context, "authority-dl-allow", Bytes::from_static(b"allow"));
        let mint_authority = input_lock_authority(lock_hash);
        let metadata_authority = deployed_dynamic_linking_authority(&plugin);
        (
            output_lock,
            sudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                0,
                Some(mint_authority.clone()),
                Some(metadata_authority.clone()),
                Vec::new(),
                Vec::new(),
            ),
            sudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                0,
                Some(mint_authority),
                Some(metadata_authority),
                b"new name".to_vec(),
                Vec::new(),
            ),
        )
    });

    expect_tx_fail_with_code(&context, &tx, "error code 51");
}

#[test]
fn sudt_meta_rejects_non_whitelisted_output_lock() {
    let (context, tx) = update_meta_tx_with_locks(|context, lock_hash, _| {
        let output_lock = non_whitelisted_lock(context);
        let authority = input_lock_authority(lock_hash);
        (
            output_lock,
            sudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                0,
                None,
                Some(authority.clone()),
                Vec::new(),
                Vec::new(),
            ),
            sudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                0,
                None,
                Some(authority),
                b"new name".to_vec(),
                Vec::new(),
            ),
        )
    });

    expect_tx_fail_with_code(&context, &tx, "error code 20");
}

#[test]
fn sudt_meta_rejects_data_hash_type_output_lock() {
    let (context, tx) = update_meta_tx_with_locks(|context, lock_hash, _| {
        let output_lock =
            always_success_lock_with_hash_type(context, ScriptHashType::Data, Bytes::new());
        let authority = input_lock_authority(lock_hash);
        (
            output_lock,
            sudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                0,
                None,
                Some(authority.clone()),
                Vec::new(),
                Vec::new(),
            ),
            sudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                0,
                None,
                Some(authority),
                b"new name".to_vec(),
                Vec::new(),
            ),
        )
    });

    expect_tx_fail_with_code(&context, &tx, "error code 20");
}

#[test]
fn sudt_meta_update_rejects_metadata_authority_recreation() {
    let (context, tx) = update_meta_tx_with_data(|lock_hash, _| {
        (
            tracked_meta_data(0),
            sudt_meta_data(
                CONFIG_SUPPLY_TRACKED,
                0,
                None,
                Some(input_lock_authority(lock_hash)),
                Vec::new(),
                Vec::new(),
            ),
        )
    });

    expect_tx_fail_with_code(&context, &tx, "error code 50");
}

#[test]
fn sudt_meta_decimals_are_immutable_even_for_authorized_edits() {
    for flags in [0, CONFIG_SUPPLY_TRACKED] {
        for issuer in [false, true] {
            for decimals in [0, 8, u8::MAX] {
                let (context, tx) = update_meta_tx_with_data(|lock_hash, _| {
                    let authority = input_lock_authority(lock_hash);
                    let data = build_sudt_meta_bytes(
                        flags,
                        0,
                        issuer.then_some(authority.clone()),
                        Some(authority),
                    );
                    let mut meta = SudtMeta::from_slice(&data).unwrap();
                    meta.decimals = 8;
                    let input = meta.to_bytes().unwrap();
                    meta.name = b"updated".to_vec();
                    meta.decimals = decimals;
                    (input.into(), meta.to_bytes().unwrap().into())
                });
                if decimals == 8 {
                    expect_tx_pass(&context, &tx);
                } else {
                    expect_tx_fail_with_code(&context, &tx, "error code 37");
                }
            }
        }
    }
}

#[test]
fn sudt_mint_cannot_assign_an_absent_editor() {
    let (context, tx) = update_meta_tx_with_data(|lock_hash, _| {
        let mint = Some(input_lock_authority(lock_hash));
        let editor = Some(input_lock_authority([42; 32]));
        (
            build_sudt_meta_bytes(0, 0, mint.clone(), None),
            build_sudt_meta_bytes(0, 0, mint, editor),
        )
    });
    expect_tx_fail_with_code(&context, &tx, "error code 50");
}

#[test]
fn sudt_business_roles_can_transfer_or_clear_only_without_admin() {
    for mint in [false, true] {
        for clear in [false, true] {
            for governed in [false, true] {
                let (context, tx) = update_meta_tx_with_data(|lock_hash, _| {
                    let mut meta = SudtMeta::from_slice(&tracked_meta_data(0)).unwrap();
                    meta.admin_authority = governed.then(|| input_lock_authority([44; 32]));
                    let mut data = |role| {
                        if mint {
                            meta.mint_authority = role;
                        } else {
                            meta.metadata_authority = role;
                        }
                        meta.to_bytes().unwrap().into()
                    };
                    (
                        data(Some(input_lock_authority(lock_hash))),
                        data((!clear).then(|| input_lock_authority([42; 32]))),
                    )
                });
                if governed {
                    expect_tx_fail_with_code(&context, &tx, "error code 51");
                } else {
                    expect_tx_pass(&context, &tx);
                }
            }
        }
    }
}

#[test]
fn sudt_admin_changes_use_only_the_input_admin() {
    for (before, after, err) in [
        (1, 2, None),
        (2, 1, Some("error code 51")),
        (0, 1, Some("error code 50")),
        (1, 0, None),
        (2, 0, Some("error code 51")),
        (1, 1, None),
    ] {
        let (context, tx) = update_meta_tx_with_data(|lock_hash, _| {
            let data = |role| {
                let mut meta = SudtMeta::from_slice(&tracked_meta_data(0)).unwrap();
                meta.admin_authority = match role {
                    0 => None,
                    1 => Some(input_lock_authority(lock_hash)),
                    _ => Some(input_lock_authority([42; 32])),
                };
                meta.to_bytes().unwrap().into()
            };
            (data(before), data(after))
        });
        if let Some(code) = err {
            expect_tx_fail_with_code(&context, &tx, code)
        } else {
            expect_tx_pass(&context, &tx);
        }
    }
}

#[test]
fn sudt_admin_can_reappoint_mint_but_cannot_use_new_editor_in_same_tx() {
    for edit in [true, false] {
        let (context, tx) = update_meta_tx_with_data(|hash, _| {
            let mut meta = SudtMeta::from_slice(&tracked_meta_data(0)).unwrap();
            meta.admin_authority = Some(input_lock_authority(hash));
            let input = meta.to_bytes().unwrap();
            meta.mint_authority = Some(input_lock_authority([44; 32]));
            meta.metadata_authority = meta.admin_authority.clone();
            if edit {
                meta.name = b"new".to_vec();
            }
            (input.into(), meta.to_bytes().unwrap().into())
        });
        if edit {
            expect_tx_fail_with_code(&context, &tx, "error code 50");
        } else {
            expect_tx_pass(&context, &tx);
        }
    }
}

#[test]
fn sudt_mint_alone_cannot_destroy_or_rebuild_meta() {
    let data = |hash| {
        build_sudt_meta_bytes(
            CONFIG_SUPPLY_TRACKED,
            0,
            Some(input_lock_authority(hash)),
            None,
        )
    };
    let (context, tx) = destroy_meta_tx_with_data(data);
    expect_tx_fail_with_code(&context, &tx, "error code 50");
    let (context, tx) = update_meta_tx_with_data(|hash, _| (data(hash), data(hash)));
    expect_tx_fail_with_code(&context, &tx, "error code 50");
}
