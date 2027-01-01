use super::*;

#[test]
fn xudt_extension_allow_plugin_passes() {
    let mut fixture = PluginFixture::new();
    let plugin = dynamic_library_script(&mut fixture.context, "dl-shared-allow", Bytes::new());
    let tx = fixture.transfer_with_plugin(ExtensionType::DynamicLinking, &plugin);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_dynamic_linking_extension_loads_type_hash_cell_dep() {
    let mut fixture = PluginFixture::new();
    let plugin = deploy_type_hash_dynamic_library(
        &mut fixture.context,
        &fixture.lock.script,
        "dl-shared-allow",
        Bytes::new(),
    );
    let tx = fixture.transfer_with_plugin(ExtensionType::DynamicLinking, &plugin);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_dynamic_extension_rejects_nonzero_c_int_outside_i8_range() {
    let mut fixture = PluginFixture::new();
    let plugin = dynamic_library_script(&mut fixture.context, "dl-shared-deny", Bytes::new());
    let tx = fixture.transfer_with_plugin(ExtensionType::DynamicLinking, &plugin);

    expect_tx_fail_with_code(&fixture.context, &tx, 70);
}

#[test]
fn xudt_executable_extension_index_counts_presence_extensions() {
    let mut fixture = PluginFixture::new();
    let plugin = dynamic_library_script(
        &mut fixture.context,
        "dl-shared-allow",
        Bytes::from_static(b"require_index_1"),
    );
    let extensions = vec![
        extension_attr(ExtensionType::InputLock, &fixture.lock),
        extension_attr(ExtensionType::DynamicLinking, &plugin),
    ];
    let meta_input = fixture.live_meta_input(0, 0, extensions);
    let udt_input = fixture.live_udt_input(100);

    let tx = fixture
        .transfer_tx(meta_input, udt_input)
        .as_advanced_builder()
        .cell_dep(cell_dep_for_script(&plugin))
        .build();

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_executable_dynamic_linking_fixture_fails_closed() {
    let mut fixture = PluginFixture::new();
    let plugin = deploy_type_script(&mut fixture.context, "dl-allow", Bytes::new());
    let tx = fixture.transfer_with_plugin(ExtensionType::DynamicLinking, &plugin);

    expect_tx_fail_with_code(&fixture.context, &tx, 70);
}

#[test]
fn xudt_spawn_extension_allow_plugin_passes() {
    let mut fixture = PluginFixture::new();
    let plugin = deploy_type_script(&mut fixture.context, "spawn-allow", Bytes::new());
    let tx = fixture.transfer_with_plugin(ExtensionType::Spawn, &plugin);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_spawn_extension_deny_plugin_rejects() {
    let mut fixture = PluginFixture::new();
    let plugin = deploy_type_script(&mut fixture.context, "spawn-deny", Bytes::new());
    let tx = fixture.transfer_with_plugin(ExtensionType::Spawn, &plugin);

    expect_tx_fail_with_code(&fixture.context, &tx, 70);
}

#[test]
fn xudt_dynamic_linking_extension_rejects_wrong_operation() {
    let mut fixture = PluginFixture::new();
    let plugin = dynamic_library_script(
        &mut fixture.context,
        "dl-shared-allow",
        Bytes::from_static(b"require_mint"),
    );
    let tx = fixture.transfer_with_plugin(ExtensionType::DynamicLinking, &plugin);

    expect_tx_fail_with_code(&fixture.context, &tx, 70);
}

#[test]
fn xudt_dynamic_linking_extension_checks_extension_index() {
    let mut fixture = PluginFixture::new();
    let plugin = dynamic_library_script(
        &mut fixture.context,
        "dl-shared-allow",
        Bytes::from_static(b"require_index_1"),
    );
    let tx = fixture.transfer_with_plugin(ExtensionType::DynamicLinking, &plugin);

    expect_tx_fail_with_code(&fixture.context, &tx, 70);
}

#[test]
fn xudt_dynamic_linking_extension_accepts_expected_operation_and_index() {
    let mut fixture = PluginFixture::new();
    let transfer_plugin = dynamic_library_script(
        &mut fixture.context,
        "dl-shared-allow",
        Bytes::from_static(b"require_transfer"),
    );
    let tx = fixture.transfer_with_plugin(ExtensionType::DynamicLinking, &transfer_plugin);

    expect_tx_pass(&fixture.context, &tx);

    let mut index_fixture = PluginFixture::new();
    let index_plugin = dynamic_library_script(
        &mut index_fixture.context,
        "dl-shared-allow",
        Bytes::from_static(b"require_index_0"),
    );
    let tx = index_fixture.transfer_with_plugin(ExtensionType::DynamicLinking, &index_plugin);

    expect_tx_pass(&index_fixture.context, &tx);
}

#[test]
fn xudt_spawn_extension_rejects_wrong_operation() {
    let mut fixture = PluginFixture::new();
    let plugin = deploy_type_script(
        &mut fixture.context,
        "spawn-allow",
        Bytes::from_static(b"require_mint"),
    );
    let tx = fixture.transfer_with_plugin(ExtensionType::Spawn, &plugin);

    expect_tx_fail_with_code(&fixture.context, &tx, 70);
}

#[test]
fn xudt_spawn_extension_accepts_expected_operation() {
    let mut fixture = PluginFixture::new();
    let plugin = deploy_type_script(
        &mut fixture.context,
        "spawn-allow",
        Bytes::from_static(b"require_transfer"),
    );
    let tx = fixture.transfer_with_plugin(ExtensionType::Spawn, &plugin);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_transfer_extension_receives_mint_authority_none() {
    let mut fixture = PluginFixture::new();
    let plugin = dynamic_library_script(
        &mut fixture.context,
        "dl-shared-allow",
        Bytes::from_static(b"require_mint_none"),
    );
    let tx = fixture.transfer_with_plugin(ExtensionType::DynamicLinking, &plugin);

    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_spawn_transfer_extension_receives_mint_authority_none() {
    let mut fixture = PluginFixture::new();
    let plugin = deploy_type_script(
        &mut fixture.context,
        "spawn-allow",
        Bytes::from_static(b"require_mint_none"),
    );
    let tx = fixture.transfer_with_plugin(ExtensionType::Spawn, &plugin);

    expect_tx_pass(&fixture.context, &tx);
}

fn check_supply_plugin_context(kind: ExtensionType, mint: bool) {
    let mut fixture = PluginFixture::new();
    let args = if mint {
        Bytes::from_static(b"require_mint_checked")
    } else {
        Bytes::from_static(b"require_mint_none")
    };
    let plugin = match kind {
        ExtensionType::DynamicLinking => {
            dynamic_library_script(&mut fixture.context, "dl-shared-allow", args)
        }
        ExtensionType::Spawn => deploy_type_script(&mut fixture.context, "spawn-allow", args),
        _ => unreachable!(),
    };
    let extensions = vec![extension_attr(kind, &plugin)];
    let supply = if mint { 0 } else { 100 };
    let meta_input = fixture.live_meta_input(CONFIG_SUPPLY_TRACKED, supply, extensions.clone());
    let tx = if mint {
        fixture.mint_tx(meta_input, extensions)
    } else {
        fixture.protocol_burn_tx(meta_input, extensions)
    };
    let tx = tx
        .as_advanced_builder()
        .cell_dep(cell_dep_for_script(&plugin))
        .build();
    expect_tx_pass(&fixture.context, &tx);
}

#[test]
fn xudt_mint_extension_receives_mint_authority_checked() {
    check_supply_plugin_context(ExtensionType::DynamicLinking, true);
}

#[test]
fn xudt_spawn_mint_extension_receives_mint_authority_checked() {
    check_supply_plugin_context(ExtensionType::Spawn, true);
}

#[test]
fn xudt_protocol_burn_extension_receives_mint_authority_none() {
    check_supply_plugin_context(ExtensionType::DynamicLinking, false);
}

#[test]
fn xudt_spawn_protocol_burn_extension_receives_mint_authority_none() {
    check_supply_plugin_context(ExtensionType::Spawn, false);
}
