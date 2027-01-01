use super::*;

#[test]
fn xudt_meta_rejects_supply_increase_without_udt_delta() {
    let case = update_meta_tx_with_udt_delta(100, 101, None, None);

    expect_tx_fail_with_code(&case.context, &case.tx, 31);
}

#[test]
fn xudt_meta_rejects_supply_decrease_without_udt_delta() {
    let case = update_meta_tx_with_udt_delta(100, 99, None, None);

    expect_tx_fail_with_code(&case.context, &case.tx, 31);
}

#[test]
fn xudt_meta_accepts_supply_increase_matching_udt_delta() {
    let case = update_meta_tx_with_udt_delta(100, 125, None, Some(25));

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn xudt_meta_accepts_supply_decrease_matching_udt_delta() {
    let case = update_meta_tx_with_udt_delta(100, 75, Some(25), None);

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn xudt_meta_rejects_supply_delta_mismatch() {
    let case = update_meta_tx_with_udt_delta(100, 125, Some(24), Some(24));

    expect_tx_fail_with_code(&case.context, &case.tx, 31);
}

#[test]
fn xudt_meta_ignores_fake_data2_udt_outputs() {
    let case = update_meta_tx_with_fake_udt_output(100, 125, 25);

    expect_tx_fail_with_code(&case.context, &case.tx, 31);
}
