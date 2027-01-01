use super::*;

#[test]
fn xudt_meta_rejects_invalid_config_flags() {
    let case = update_meta_tx(|_, _, _| {
        let input = xudt_meta_data(0, 0, None, None, None, vec![]);
        let mut output = input.to_vec();
        let flags = u32::from_le_bytes(output[4..8].try_into().unwrap()) as usize;
        output[flags] = CONFIG_ACCESS_WHITELIST;
        (input, output.into(), vec![])
    });
    expect_tx_fail_with_code(&case.context, &case.tx, 30);
}

#[test]
fn xudt_meta_rejects_malformed_name_bytes_field() {
    let case = update_meta_tx(|_, _, _| {
        let mut raw = xudt_meta_data(0, 0, None, None, None, vec![]).to_vec();
        // The tenth field is an empty Bytes vector. Claim one byte without adding it.
        let name = u32::from_le_bytes(raw[40..44].try_into().unwrap()) as usize;
        raw[name..name + 4].copy_from_slice(&1u32.to_le_bytes());
        let data = Bytes::from(raw);
        (data.clone(), data, vec![])
    });
    expect_tx_fail_with_code(&case.context, &case.tx, 30);
}

#[test]
fn xudt_meta_rejects_oversized_name_field() {
    use standard_udt_types::molecule::prelude::{Builder, Entity};
    use standard_udt_types::{generated::metadata::XudtMeta, metadata::MAX_METADATA_NAME_BYTES};
    let case = update_meta_tx(|_, _, _| {
        let name = vec![0u8; MAX_METADATA_NAME_BYTES + 1];
        let raw = XudtMeta::new_builder()
            .name(name.into_iter().collect())
            .build();
        let data = Bytes::from(raw.as_slice().to_vec());
        (data.clone(), data, vec![])
    });
    expect_tx_fail_with_code(&case.context, &case.tx, 30);
}

#[test]
fn xudt_meta_rejects_non_whitelisted_output_lock() {
    let case = update_meta_tx_with_output_lock(non_whitelisted_lock);

    expect_tx_fail_with_code(&case.context, &case.tx, 20);
}

#[test]
fn xudt_meta_rejects_data_hash_type_output_lock() {
    let case = update_meta_tx_with_output_lock(|context| {
        always_success_lock_with_hash_type(context, ScriptHashType::Data, Bytes::new())
    });

    expect_tx_fail_with_code(&case.context, &case.tx, 20);
}

#[test]
fn xudt_meta_update_rejects_duplicate_output_meta_cells() {
    let case = update_meta_tx_with_duplicate_outputs();

    expect_tx_fail_with_code(&case.context, &case.tx, 21);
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

    expect_tx_fail_with_code(&context, &tx, 50);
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
            vec![extension_attr(ExtensionType::InputLock, lock)],
        );
        (input, output, Vec::new())
    });

    expect_tx_fail_with_code(&no_mint_authority.context, &no_mint_authority.tx, 50);

    let with_mint_authority = update_meta_tx(|_, lock, _| {
        let mint_authority = input_lock_authority(lock.script_hash);
        let input = xudt_meta_data(0, 0, Some(mint_authority.clone()), None, None, Vec::new());
        let output = xudt_meta_data(
            0,
            0,
            Some(mint_authority),
            None,
            None,
            vec![extension_attr(ExtensionType::InputLock, lock)],
        );
        (input, output, Vec::new())
    });

    expect_tx_fail_with_code(&with_mint_authority.context, &with_mint_authority.tx, 50);
    let admin = update_meta_tx(|_, lock, _| {
        let input = governed_meta(0, input_lock_authority(lock.script_hash));
        let mut meta = standard_udt_types::metadata::XudtMeta::from_slice(&input).unwrap();
        meta.extensions = vec![extension_attr(ExtensionType::InputLock, lock)];
        (input, meta.to_bytes().unwrap().into(), vec![])
    });
    expect_tx_pass(&admin.context, &admin.tx);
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
                    expect_tx_fail_with_code(&case.context, &case.tx, 37);
                }
            }
        }
    }
}
