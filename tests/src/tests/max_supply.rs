use crate::{fixtures::*, metadata_builders::*, test_helpers::*};
use ckb_testtool::{
    ckb_types::{bytes::Bytes, core::TransactionBuilder, packed::CellInput, prelude::*},
    context::Context,
};
use standard_udt_types::{
    generated::metadata as raw,
    metadata::CONFIG_SUPPLY_TRACKED,
    molecule::prelude::{Builder as _, Entity as _},
};

#[derive(Clone, Copy)]
struct Supply(u128, Option<u128>);

const CAP: Option<u128> = Some(100);
const FULL: Supply = Supply(100, CAP);

// Use generated builders so even intentionally invalid cap configurations reach the VM.
fn data(token: &str, state: Supply, flags: u8, authority: [u8; 32]) -> Bytes {
    let mint = Some(input_lock_authority(authority));
    let limit = raw::Uint128Opt::new_builder()
        .set(state.1.map(|n| n.to_le_bytes().into()))
        .build();
    if token == "sudt" {
        let base = build_sudt_meta_bytes(flags, state.0, mint, None);
        raw::SudtMeta::from_slice(&base)
            .unwrap()
            .as_builder()
            .max_supply(limit)
            .build()
            .as_slice()
            .to_vec()
            .into()
    } else {
        let base = build_xudt_meta_bytes(flags, state.0, mint, None, None, vec![]);
        raw::XudtMeta::from_slice(&base)
            .unwrap()
            .as_builder()
            .max_supply(limit)
            .build()
            .as_slice()
            .to_vec()
            .into()
    }
}

fn verify(
    before: Option<Supply>,
    after: Supply,
    amounts: (u128, u128),
    flags: u8,
    authorized: bool,
    error: Option<&str>,
) {
    for name in ["sudt", "xudt"] {
        let mut ctx = Context::default();
        let lock = always_success_lock_empty(&mut ctx);
        let issuer = if authorized {
            lock.script_hash
        } else {
            [42; 32]
        };
        let funding = create_funding_input(&mut ctx, &lock.script, 1_000_000_000_000);
        let meta = deploy_data2_script(
            &mut ctx,
            &format!("{name}-meta"),
            calculate_type_id(&funding, 0).to_vec().into(),
        );
        let token = deploy_data2_script(&mut ctx, name, meta.script_hash.to_vec().into());
        let mut tx = TransactionBuilder::default()
            .input(funding)
            .output(typed_output(&lock.script, &meta.script, 100_000_000_000))
            .output_data(data(name, after, flags, issuer).pack());
        if let Some(state) = before {
            let out = create_typed_cell(
                &mut ctx,
                &lock.script,
                &meta.script,
                100_000_000_000,
                data(name, state, flags, issuer),
            );
            tx = tx.input(CellInput::new_builder().previous_output(out).build());
        }
        if amounts.0 > 0 {
            let out = create_typed_cell(
                &mut ctx,
                &lock.script,
                &token.script,
                100_000_000_000,
                udt_amount_bytes(amounts.0),
            );
            tx = tx.input(CellInput::new_builder().previous_output(out).build());
        }
        if amounts.1 > 0 {
            tx = tx
                .output(typed_output(&lock.script, &token.script, 100_000_000_000))
                .output_data(udt_amount_bytes(amounts.1).pack());
        }
        let tx = ctx.complete_tx(tx.build());
        match error {
            Some(code) => expect_tx_fail_with_code(&ctx, &tx, code),
            None => expect_tx_pass(&ctx, &tx),
        }
    }
}

#[test]
fn create_and_initial_issue() {
    for (amount, limit) in [
        (0, CAP),
        (0, Some(0)),
        (100, CAP),
        (101, None),
        (u128::MAX, Some(u128::MAX)),
    ] {
        verify(
            None,
            Supply(amount, limit),
            (0, amount),
            CONFIG_SUPPLY_TRACKED,
            true,
            None,
        );
    }
    for (amount, limit) in [(1, Some(0)), (101, CAP), (u128::MAX, Some(u128::MAX - 1))] {
        verify(
            None,
            Supply(amount, limit),
            (0, amount),
            CONFIG_SUPPLY_TRACKED,
            true,
            Some("error code 35"),
        );
    }
    verify(
        None,
        Supply(0, Some(0)),
        (0, 0),
        0,
        true,
        Some("error code 34"),
    );
    verify(
        None,
        FULL,
        (0, 99),
        CONFIG_SUPPLY_TRACKED,
        true,
        Some("error code 31"),
    );
}

#[test]
fn immutable_even_for_issuer() {
    for (a, b) in [
        (CAP, None),
        (None, CAP),
        (CAP, Some(101)),
        (Some(0), None),
        (CAP, Some(0)),
    ] {
        verify(
            Some(Supply(0, a)),
            Supply(0, b),
            (0, 0),
            CONFIG_SUPPLY_TRACKED,
            true,
            Some("error code 36"),
        );
    }
}

#[test]
fn burn_releases_headroom_and_remint_still_needs_authorization() {
    let reduced = Supply(90, CAP);
    verify(
        Some(FULL),
        reduced,
        (100, 90),
        CONFIG_SUPPLY_TRACKED,
        true,
        None,
    );
    verify(
        Some(reduced),
        FULL,
        (0, 10),
        CONFIG_SUPPLY_TRACKED,
        true,
        None,
    );
    verify(
        Some(reduced),
        FULL,
        (0, 10),
        CONFIG_SUPPLY_TRACKED,
        false,
        Some("error code 51"),
    );
    verify(
        Some(reduced),
        FULL,
        (0, 9),
        CONFIG_SUPPLY_TRACKED,
        true,
        Some("error code 31"),
    );
    verify(
        Some(FULL),
        Supply(101, CAP),
        (0, 1),
        CONFIG_SUPPLY_TRACKED,
        true,
        Some("error code 35"),
    );
    let max = Supply(u128::MAX, Some(u128::MAX));
    verify(
        Some(max),
        max,
        (0, 1),
        CONFIG_SUPPLY_TRACKED,
        true,
        Some("error code 31"),
    );
}

#[test]
fn holder_destruction_does_not_release_headroom() {
    for name in ["sudt", "xudt"] {
        let mut ctx = Context::default();
        let lock = always_success_lock_empty(&mut ctx);
        let meta = deploy_data2_script(&mut ctx, &format!("{name}-meta"), vec![2; 32].into());
        let token = deploy_data2_script(&mut ctx, name, meta.script_hash.to_vec().into());
        let state = create_typed_cell(
            &mut ctx,
            &lock.script,
            &meta.script,
            100_000_000_000,
            data(name, FULL, CONFIG_SUPPLY_TRACKED, lock.script_hash),
        );
        let holder = always_success_lock(&mut ctx, vec![1].into());
        let input = create_typed_cell(
            &mut ctx,
            &holder.script,
            &token.script,
            100_000_000_000,
            udt_amount_bytes(10),
        );
        let burn = ctx.complete_tx(
            TransactionBuilder::default()
                .input(CellInput::new_builder().previous_output(input).build())
                .output(normal_output(&holder.script, 90_000_000_000))
                .output_data(Bytes::new().pack())
                .build(),
        );
        expect_tx_pass(&ctx, &burn);
        let mint = ctx.complete_tx(
            TransactionBuilder::default()
                .input(CellInput::new_builder().previous_output(state).build())
                .output(typed_output(&lock.script, &meta.script, 100_000_000_000))
                .output_data(
                    data(
                        name,
                        Supply(101, CAP),
                        CONFIG_SUPPLY_TRACKED,
                        lock.script_hash,
                    )
                    .pack(),
                )
                .output(typed_output(&holder.script, &token.script, 100_000_000_000))
                .output_data(udt_amount_bytes(1).pack())
                .build(),
        );
        expect_tx_fail_with_code(&ctx, &mint, "error code 35");
    }
}
