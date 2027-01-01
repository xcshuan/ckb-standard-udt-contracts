use super::*;

#[test]
fn xudt_input_lock_extension_requires_matching_input_lock() {
    let mut fixture = PluginFixture::new();
    let extension = extension_attr(ExtensionType::InputLock, &fixture.lock);
    let meta_input = fixture.live_meta_input(0, 0, vec![extension]);
    let udt_input = fixture.live_udt_input(100);
    let tx = fixture.transfer_tx(meta_input, udt_input);

    expect_tx_pass(&fixture.context, &tx);

    let mut missing = PluginFixture::new();
    let other_lock = always_success_lock(&mut missing.context, Bytes::from_static(b"other-lock"));
    let extension = extension_attr(ExtensionType::InputLock, &other_lock);
    let meta_input = missing.live_meta_input(0, 0, vec![extension]);
    let udt_input = missing.live_udt_input(100);
    let tx = missing.transfer_tx(meta_input, udt_input);

    expect_tx_fail_with_code(&missing.context, &tx, 70);
}

#[test]
fn xudt_input_type_extension_requires_matching_input_type() {
    let mut fixture = PluginFixture::new();
    let extension = extension_attr(ExtensionType::InputType, &fixture.xudt);
    let meta_input = fixture.live_meta_input(0, 0, vec![extension]);
    let udt_input = fixture.live_udt_input(100);
    let tx = fixture.transfer_tx(meta_input, udt_input);

    expect_tx_pass(&fixture.context, &tx);

    let mut missing = PluginFixture::new();
    let other_lock = always_success_lock(&mut missing.context, Bytes::from_static(b"other-type"));
    let extension = extension_attr(ExtensionType::InputType, &other_lock);
    let meta_input = missing.live_meta_input(0, 0, vec![extension]);
    let udt_input = missing.live_udt_input(100);
    let tx = missing.transfer_tx(meta_input, udt_input);

    expect_tx_fail_with_code(&missing.context, &tx, 70);
}

#[test]
fn xudt_output_type_extension_requires_matching_output_type() {
    let mut fixture = PluginFixture::new();
    let extension = extension_attr(ExtensionType::OutputType, &fixture.xudt);
    let meta_input = fixture.live_meta_input(0, 0, vec![extension]);
    let udt_input = fixture.live_udt_input(100);
    let tx = fixture.transfer_tx(meta_input, udt_input);

    expect_tx_pass(&fixture.context, &tx);

    let mut missing = PluginFixture::new();
    let other_lock = always_success_lock(&mut missing.context, Bytes::from_static(b"other-type"));
    let extension = extension_attr(ExtensionType::OutputType, &other_lock);
    let meta_input = missing.live_meta_input(0, 0, vec![extension]);
    let udt_input = missing.live_udt_input(100);
    let tx = missing.transfer_tx(meta_input, udt_input);

    expect_tx_fail_with_code(&missing.context, &tx, 70);
}

#[test]
fn xudt_presence_extensions_apply_to_mint() {
    let mut fixture = PluginFixture::new();
    let extensions = vec![
        extension_attr(ExtensionType::InputLock, &fixture.lock),
        extension_attr(ExtensionType::InputType, &fixture.meta),
        extension_attr(ExtensionType::OutputType, &fixture.xudt),
    ];
    let meta_input = fixture.live_meta_input(CONFIG_SUPPLY_TRACKED, 0, extensions.clone());
    let tx = fixture.mint_tx(meta_input, extensions);

    expect_tx_pass(&fixture.context, &tx);

    let mut missing = PluginFixture::new();
    let other_lock = always_success_lock(&mut missing.context, Bytes::from_static(b"other-lock"));
    let extensions = vec![extension_attr(ExtensionType::InputLock, &other_lock)];
    let meta_input = missing.live_meta_input(CONFIG_SUPPLY_TRACKED, 0, extensions.clone());
    let tx = missing.mint_tx(meta_input, extensions);

    expect_tx_fail_with_code(&missing.context, &tx, 70);
}

#[test]
fn xudt_presence_extensions_apply_to_protocol_burn() {
    let mut fixture = PluginFixture::new();
    let extensions = vec![
        extension_attr(ExtensionType::InputLock, &fixture.lock),
        extension_attr(ExtensionType::InputType, &fixture.xudt),
        extension_attr(ExtensionType::OutputType, &fixture.xudt),
    ];
    let meta_input = fixture.live_meta_input(CONFIG_SUPPLY_TRACKED, 100, extensions.clone());
    let tx = fixture.protocol_burn_tx(meta_input, extensions);

    expect_tx_pass(&fixture.context, &tx);

    let mut missing = PluginFixture::new();
    let other_lock = always_success_lock(&mut missing.context, Bytes::from_static(b"other-type"));
    let extensions = vec![extension_attr(ExtensionType::OutputType, &other_lock)];
    let meta_input = missing.live_meta_input(CONFIG_SUPPLY_TRACKED, 100, extensions.clone());
    let tx = missing.protocol_burn_tx(meta_input, extensions);

    expect_tx_fail_with_code(&missing.context, &tx, 70);
}

#[test]
fn xudt_user_destruction_skips_presence_extensions() {
    let mut fixture = PluginFixture::new();
    let other_lock = always_success_lock(&mut fixture.context, Bytes::from_static(b"other-lock"));
    let meta_dep = fixture.live_meta_input(
        0,
        0,
        vec![extension_attr(ExtensionType::InputLock, &other_lock)],
    );
    let udt_input = fixture.live_udt_input(100);

    let tx = TransactionBuilder::default()
        .input(udt_input)
        .cell_dep(cell_dep(meta_dep.previous_output()))
        .build();
    let tx = fixture.complete(tx);

    expect_tx_pass(&fixture.context, &tx);
}
