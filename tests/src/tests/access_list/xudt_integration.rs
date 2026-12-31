use super::*;

#[test]
fn access_list_local_edit_cannot_remove_the_last_output() {
    let case = access_list_update_tx(
        CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST,
        true,
        vec![shard(0x00, 0x0f, Vec::new())],
        Vec::new(),
    );

    expect_tx_fail_with_code(&case.context, &case.tx, "error code 61");
}
