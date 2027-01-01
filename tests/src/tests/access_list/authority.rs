use super::*;

#[test]
fn access_list_rejects_unauthorized_update() {
    let mut listed = [0u8; 32];
    listed[31] = 0x10;
    let case = access_list_update_tx(
        CONFIG_ACCESS_ENABLED,
        false,
        vec![full_domain_shard(Vec::new())],
        vec![full_domain_shard(vec![listed])],
    );

    expect_tx_fail_with_code(&case.context, &case.tx, 51);
}

#[test]
fn access_list_update_rejects_mint_authority() {
    let mut edit = LocalEdit::new(CONFIG_ACCESS_ENABLED);
    let mint = input_lock_authority(edit.authority.script_hash);
    edit.meta_data = build_xudt_meta_data(CONFIG_ACCESS_ENABLED, 0, Some(mint), None, None, vec![]);
    let case = edit.build(
        true,
        vec![full_domain_shard(vec![])],
        vec![full_domain_shard(vec![entry(0x10)])],
    );
    expect_tx_fail_with_code(&case.context, &case.tx, 50);
}

#[test]
fn access_list_mint_authority_cannot_bypass_broken_access_authority() {
    let mut edit = LocalEdit::new(CONFIG_ACCESS_ENABLED);
    let plugin = deploy_data_script(
        &mut edit.context,
        "authority-dl-allow",
        Bytes::from_static(b"allow"),
    );
    // Supply the Mint lock but deliberately omit the Access plugin dependency.
    edit.meta_data = build_xudt_meta_data(
        CONFIG_ACCESS_ENABLED,
        0,
        Some(input_lock_authority(edit.authority.script_hash)),
        None,
        Some(dynamic_linking_authority(&plugin)),
        vec![],
    );
    let case = edit.build(
        true,
        vec![full_domain_shard(vec![])],
        vec![full_domain_shard(vec![entry(0x10)])],
    );
    expect_tx_fail_with_code(&case.context, &case.tx, 51);
}

#[test]
fn access_list_rejects_noop_update_without_authority() {
    let data = full_domain_shard(vec![]);
    let case = access_list_update_tx(CONFIG_ACCESS_ENABLED, false, vec![data.clone()], vec![data]);
    expect_tx_fail_with_code(&case.context, &case.tx, 51);
}

#[test]
fn access_list_update_allows_visible_meta_with_non_whitelisted_lock() {
    let mut edit = LocalEdit::new(CONFIG_ACCESS_ENABLED);
    edit.meta_lock = Some(non_whitelisted_lock(&mut edit.context));
    let data = full_domain_shard(vec![entry(0x10)]);
    let case = edit.build(true, vec![data.clone()], vec![data]);
    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_rejects_non_whitelisted_output_lock() {
    let mut edit = LocalEdit::new(CONFIG_ACCESS_ENABLED);
    edit.output_lock = Some(non_whitelisted_lock(&mut edit.context));
    let data = full_domain_shard(vec![]);
    let case = edit.build(true, vec![data.clone()], vec![data]);
    expect_tx_fail_with_code(&case.context, &case.tx, 20);
}

#[test]
fn access_list_rejects_data_hash_type_output_lock() {
    let mut edit = LocalEdit::new(CONFIG_ACCESS_ENABLED);
    edit.output_lock = Some(always_success_lock_with_hash_type(
        &mut edit.context,
        ScriptHashType::Data,
        Bytes::new(),
    ));
    let data = full_domain_shard(vec![]);
    let case = edit.build(true, vec![data.clone()], vec![data]);
    expect_tx_fail_with_code(&case.context, &case.tx, 20);
}

#[test]
fn access_list_update_with_dynamic_linking_authority_passes() {
    let case = access_list_update_tx_with_plugin_authority(
        AuthorityPlugin::DynamicLinking("authority-dl-allow"),
        vec![full_domain_shard(vec![entry(0x10)])],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_update_with_dynamic_linking_authority_denies() {
    let case = access_list_update_tx_with_plugin_authority(
        AuthorityPlugin::DynamicLinking("authority-dl-deny"),
        vec![full_domain_shard(vec![entry(0x10)])],
    );

    expect_tx_fail_with_code(&case.context, &case.tx, 51);
}

#[test]
fn access_list_update_with_spawn_authority_passes() {
    let case = access_list_update_tx_with_plugin_authority(
        AuthorityPlugin::Spawn("authority-spawn-allow"),
        vec![full_domain_shard(vec![entry(0x10)])],
    );

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn access_list_update_with_spawn_authority_denies() {
    let case = access_list_update_tx_with_plugin_authority(
        AuthorityPlugin::Spawn("authority-spawn-deny"),
        vec![full_domain_shard(vec![entry(0x10)])],
    );

    expect_tx_fail_with_code(&case.context, &case.tx, 51);
}
