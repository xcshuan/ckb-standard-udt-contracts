use super::*;

#[test]
fn xudt_meta_rejects_invalid_config_flags() {
    let case = update_meta_tx(|_, _, _| {
        let input = xudt_meta_data(0, 0, None, None, None, Vec::new());
        let output = with_config_flags(input.clone(), CONFIG_ACCESS_WHITELIST);
        (input, output, Vec::new())
    });

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 30");
}

#[test]
fn xudt_meta_rejects_malformed_name_bytes_field() {
    let case = update_meta_tx(|_, _, _| {
        let data = malformed_name_meta_data();
        (data.clone(), data, Vec::new())
    });

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 30");
}

#[test]
fn xudt_meta_rejects_oversized_name_field() {
    let case = update_meta_tx(|_, _, _| {
        let data = oversized_name_meta_data();
        (data.clone(), data, Vec::new())
    });

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 30");
}

#[test]
fn xudt_meta_rejects_non_whitelisted_output_lock() {
    let case = update_meta_tx_with_output_lock(non_whitelisted_lock);

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 20");
}

#[test]
fn xudt_meta_rejects_data_hash_type_output_lock() {
    let case = update_meta_tx_with_output_lock(|context| {
        always_success_lock_with_hash_type(context, ScriptHashType::Data, Bytes::new())
    });

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 20");
}

#[test]
fn xudt_meta_update_rejects_duplicate_output_meta_cells() {
    let case = update_meta_tx_with_duplicate_outputs();

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 21");
}

#[test]
fn xudt_meta_rejects_noop_update_without_authority() {
    let mut context = Context::default();
    let lock = always_success_lock(&mut context);
    let meta = meta_script(&mut context);
    let meta_data = xudt_meta_data(0, 0, None, None, None, Vec::new());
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
fn xudt_meta_extension_change_requires_admin_authority() {
    let no_mint_authority = update_meta_tx(|_, lock, _| {
        let metadata_authority = input_lock_authority(lock.script_hash);
        let input = xudt_meta_data(
            0,
            0,
            None,
            Some(metadata_authority.clone()),
            None,
            Vec::new(),
        );
        let output = xudt_meta_data(
            0,
            0,
            None,
            Some(metadata_authority),
            None,
            vec![presence_extension(ExtensionType::InputLock, &lock.script)],
        );
        (input, output, Vec::new())
    });

    expect_tx_fail_with_code(
        &no_mint_authority.context,
        &no_mint_authority.tx,
        "error code 50",
    );

    let with_mint_authority = update_meta_tx(|_, lock, _| {
        let mint_authority = input_lock_authority(lock.script_hash);
        let input = xudt_meta_data(0, 0, Some(mint_authority.clone()), None, None, Vec::new());
        let output = xudt_meta_data(
            0,
            0,
            Some(mint_authority),
            None,
            None,
            vec![presence_extension(ExtensionType::InputLock, &lock.script)],
        );
        (input, output, Vec::new())
    });

    expect_tx_fail_with_code(
        &with_mint_authority.context,
        &with_mint_authority.tx,
        "error code 50",
    );
    let admin = update_meta_tx(|_, lock, _| {
        let input = governed_meta(0, input_lock_authority(lock.script_hash));
        let mut meta = standard_udt_types::metadata::XudtMeta::from_slice(&input).unwrap();
        meta.extensions = vec![presence_extension(ExtensionType::InputLock, &lock.script)];
        (input, meta.to_bytes().unwrap().into(), vec![])
    });
    expect_tx_pass(&admin.context, &admin.tx);
}

fn presence_extension(extension_type: ExtensionType, script: &Script) -> Extension {
    Extension {
        extension_type,
        script: MetadataScript::from_slice(script.as_slice()).expect("convert script"),
    }
}

#[test]
fn xudt_meta_decimals_are_immutable_even_for_authorized_edits() {
    use standard_udt_types::metadata::XudtMeta;

    for flags in [0, CONFIG_SUPPLY_TRACKED] {
        for issuer in [false, true] {
            for decimals in [0, 8, u8::MAX] {
                let case = update_meta_tx(|_, lock, _| {
                    let authority = input_lock_authority(lock.script_hash);
                    let data = xudt_meta_data(
                        flags,
                        0,
                        issuer.then_some(authority.clone()),
                        Some(authority),
                        None,
                        Vec::new(),
                    );
                    let mut meta = XudtMeta::from_slice(&data).unwrap();
                    meta.decimals = 8;
                    let input = meta.to_bytes().unwrap();
                    meta.name = b"updated".to_vec();
                    meta.decimals = decimals;
                    (input.into(), meta.to_bytes().unwrap().into(), Vec::new())
                });
                if decimals == 8 {
                    expect_tx_pass(&case.context, &case.tx);
                } else {
                    expect_tx_fail_with_code(&case.context, &case.tx, "error code 37");
                }
            }
        }
    }
}

#[test]
fn xudt_mint_cannot_assign_absent_editor_and_access() {
    let case = update_meta_tx(|_, lock, _| {
        let mint = Some(input_lock_authority(lock.script_hash));
        let editor = Some(input_lock_authority([42; 32]));
        let access = Some(input_lock_authority([43; 32]));
        (
            xudt_meta_data(0, 0, mint.clone(), None, None, vec![]),
            xudt_meta_data(0, 0, mint, editor, access, vec![]),
            vec![],
        )
    });
    expect_tx_fail_with_code(&case.context, &case.tx, "error code 50");
}

#[test]
fn xudt_editor_and_access_together_cannot_restore_revoked_mint() {
    let case = update_meta_tx(|_, lock, _| {
        let signer = Some(input_lock_authority(lock.script_hash));
        let data = |mint| xudt_meta_data(0, 0, mint, signer.clone(), signer.clone(), vec![]);
        (data(None), data(signer.clone()), vec![])
    });
    expect_tx_fail_with_code(&case.context, &case.tx, "error code 50");
}

#[test]
fn xudt_editor_cannot_use_newly_assigned_access_for_pause() {
    let case = update_meta_tx(|_, lock, _| {
        let editor = Some(input_lock_authority(lock.script_hash));
        let old_access = Some(input_lock_authority([43; 32]));
        (
            xudt_meta_data(0, 0, None, editor.clone(), old_access, vec![]),
            xudt_meta_data(CONFIG_PAUSED, 0, None, editor.clone(), editor, vec![]),
            vec![],
        )
    });
    expect_tx_fail_with_code(&case.context, &case.tx, "error code 50");
}

#[test]
fn xudt_admin_can_pause_and_resume_but_cannot_enable_lists() {
    for (before, after, admin, allowed) in [
        (0, CONFIG_PAUSED, false, false),
        (CONFIG_PAUSED, 0, false, false),
        (0, CONFIG_PAUSED, true, true),
        (CONFIG_PAUSED, 0, true, true),
        (
            CONFIG_ACCESS_ENABLED,
            CONFIG_ACCESS_ENABLED | CONFIG_PAUSED,
            true,
            true,
        ),
        (
            CONFIG_ACCESS_ENABLED | CONFIG_PAUSED,
            CONFIG_ACCESS_ENABLED,
            false,
            false,
        ),
        (0, CONFIG_ACCESS_ENABLED, true, false),
    ] {
        let case = update_meta_tx(|_, lock, _| {
            let role = |matches| {
                Some(input_lock_authority(if matches {
                    lock.script_hash
                } else {
                    [44; 32]
                }))
            };
            let data = |flags| {
                crate::test_helpers::with_xudt_admin(
                    xudt_meta_data(flags, 0, None, None, role(!admin), vec![]),
                    role(admin),
                )
            };
            (data(before), data(after), vec![])
        });
        if allowed {
            expect_tx_pass(&case.context, &case.tx);
        } else {
            expect_tx_fail_with_code(&case.context, &case.tx, "error code 51");
        }
    }
}

#[test]
fn xudt_creation_without_admin_requires_recoverable_state() {
    for (flags, access) in [
        (CONFIG_PAUSED, false),
        (0, true),
        (CONFIG_ACCESS_ENABLED, false),
    ] {
        let case = create_meta_with_roles(flags, false, false, access);
        expect_tx_fail_with_code(&case.context, &case.tx, "error code 50");
    }
    let case = create_meta_with_roles(0, false, false, false);
    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn xudt_admin_can_delegate_all_roles_without_their_signatures_but_cannot_clear_admin() {
    for clear in [false, true] {
        let case = update_meta_tx(|_, lock, _| {
            let input = governed_meta(0, input_lock_authority(lock.script_hash));
            let mut meta = standard_udt_types::metadata::XudtMeta::from_slice(&input).unwrap();
            meta.admin_authority = (!clear).then(|| input_lock_authority([43; 32]));
            meta.access_authority = Some(input_lock_authority([44; 32]));
            meta.metadata_authority = Some(input_lock_authority([45; 32]));
            meta.mint_authority = Some(input_lock_authority([46; 32]));
            (input, meta.to_bytes().unwrap().into(), vec![])
        });
        if clear {
            expect_tx_fail_with_code(&case.context, &case.tx, "error code 53");
        } else {
            expect_tx_pass(&case.context, &case.tx);
        }
    }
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
        expect_tx_fail_with_code(&missing.context, &missing.tx, "error code 50");
        let signed = create_meta_with_roles(flags, list, true, true);
        expect_tx_pass(&signed.context, &signed.tx);
    }
}

#[test]
fn xudt_admin_can_replace_access_and_pause_without_prior_access() {
    for (admin, access) in [(true, false), (false, true), (true, true)] {
        let case = update_meta_tx(|_, lock, _| {
            let signer = lock.script_hash;
            let role = |authorized| {
                Some(input_lock_authority(if authorized {
                    signer
                } else {
                    [43; 32]
                }))
            };
            let data = |flags, access| {
                crate::test_helpers::with_xudt_admin(
                    xudt_meta_data(flags, 0, None, None, access, vec![]),
                    role(admin),
                )
            };
            (
                data(0, role(access)),
                data(CONFIG_PAUSED, role(!access)),
                vec![],
            )
        });
        if admin {
            expect_tx_pass(&case.context, &case.tx);
        } else {
            expect_tx_fail_with_code(&case.context, &case.tx, "error code 51");
        }
    }
}
