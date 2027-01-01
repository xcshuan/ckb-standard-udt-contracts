use super::*;

#[test]
fn sudt_meta_update_metadata_change_with_dynamic_linking_authority_passes() {
    let (context, tx) =
        update_meta_tx_with_plugin_authority(AuthorityPlugin::DynamicLinking("authority-dl-allow"));

    expect_tx_pass(&context, &tx);
}

#[test]
fn sudt_meta_update_metadata_change_with_dynamic_linking_authority_denies() {
    let (context, tx) =
        update_meta_tx_with_plugin_authority(AuthorityPlugin::DynamicLinking("authority-dl-deny"));

    expect_tx_fail_with_code(&context, &tx, 51);
}

#[test]
fn sudt_meta_update_metadata_change_with_spawn_authority_passes() {
    let (context, tx) =
        update_meta_tx_with_plugin_authority(AuthorityPlugin::Spawn("authority-spawn-allow"));

    expect_tx_pass(&context, &tx);
}

#[test]
fn sudt_meta_update_metadata_change_with_spawn_authority_denies() {
    let (context, tx) =
        update_meta_tx_with_plugin_authority(AuthorityPlugin::Spawn("authority-spawn-deny"));

    expect_tx_fail_with_code(&context, &tx, 51);
}
