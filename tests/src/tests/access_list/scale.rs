use super::*;
use standard_udt_types::metadata::{AccessListRange, CONFIG_SUPPLY_TRACKED};

const BLACK: u8 = CONFIG_SUPPLY_TRACKED | CONFIG_ACCESS_ENABLED;
const WHITE: u8 = BLACK | CONFIG_ACCESS_WHITELIST;

// One hot path down the tree with progressively shallower siblings.
fn partition(count: usize) -> Vec<Bytes> {
    let mut range = AccessListRange::FULL;
    let mut shards = Vec::new();
    for _ in 1..count {
        let (left, right) = range.split().unwrap();
        shards.push(custom_shard(right.start, right.end, vec![right.start]));
        range = left;
    }
    shards.push(custom_shard(range.start, range.end, vec![range.start]));
    shards.reverse();
    shards
}

// Use real metadata and AccessList scripts with one dep per code, including
// for large replacements. None means consuming the metadata itself.
fn global(from: u8, to: Option<u8>, inputs: &[Bytes], outputs: &[Bytes]) -> AccessListCase {
    let mut context = Context::default();
    let lock = always_success_lock(&mut context, Bytes::new());
    let meta = meta_script(&mut context);
    let access = access_list_script(&mut context, meta.script_hash);
    let data = |flags| {
        crate::test_helpers::with_xudt_admin(
            build_xudt_meta_data(
                flags,
                0,
                None,
                None,
                Some(input_lock_authority(if to.is_some() {
                    lock.script_hash
                } else {
                    [43; 32]
                })),
                vec![],
            ),
            Some(input_lock_authority(if to.is_none() {
                lock.script_hash
            } else {
                [43; 32]
            })),
        )
    };
    let capacity = 100_000_000_000;
    let input = create_typed_cell(
        &mut context,
        &lock.script,
        &meta.script,
        capacity,
        data(from),
    );
    let mut builder = TransactionBuilder::default()
        .input(CellInput::new(input, 0))
        .cell_dep(cell_dep_for_script(&lock))
        .cell_dep(cell_dep_for_script(&meta))
        .cell_dep(cell_dep_for_script(&access));
    if let Some(flags) = to {
        builder = builder
            .output(typed_output(&lock.script, &meta.script, capacity))
            .output_data(data(flags).pack());
    }
    for bytes in inputs {
        let out = create_typed_cell(
            &mut context,
            &lock.script,
            &access.script,
            capacity,
            bytes.clone(),
        );
        builder = builder.input(CellInput::new(out, 0));
    }
    for bytes in outputs {
        builder = builder
            .output(typed_output(&lock.script, &access.script, capacity))
            .output_data(bytes.pack());
    }
    let tx = context.complete_tx(builder.build());
    AccessListCase { context, tx }
}

#[test]
fn mixed_depth_global_operations_require_the_full_partition() {
    let shards = partition(33);
    let partial = &shards[1..];
    for case in [
        global(CONFIG_SUPPLY_TRACKED, Some(BLACK), &[], partial),
        global(BLACK, Some(WHITE), partial, &shards),
        global(WHITE, Some(BLACK), &shards, partial),
        global(BLACK, Some(CONFIG_SUPPLY_TRACKED), partial, &[]),
        global(WHITE, None, partial, &[]),
    ] {
        crate::fixtures::expect_tx_fail_with_any_code(
            &case.context,
            &case.tx,
            &["error code 60", "error code 61"],
        );
    }
}

fn measure(label: &str, count: usize, case: AccessListCase) {
    let size = case.tx.data().as_slice().len();
    let cycles = case.context.verify_tx(&case.tx, 2_000_000_000).unwrap();
    println!("scale: {label} {count} shards, {size} bytes, {cycles} cycles");
}

#[test]
fn measure_mixed_depth_global_operations() {
    for n in [17, 64, 257] {
        let shards = partition(n);
        measure(
            "enable",
            n,
            global(CONFIG_SUPPLY_TRACKED, Some(BLACK), &[], &shards),
        );
        measure("switch", n, global(BLACK, Some(WHITE), &shards, &shards));
        measure(
            "disable",
            n,
            global(WHITE, Some(CONFIG_SUPPLY_TRACKED), &shards, &[]),
        );
        measure("destroy", n, global(BLACK, None, &shards, &[]));
    }
}

// Input payloads exceed the script heap in aggregate. Only their headers are needed.
#[test]
fn measure_dense_removal() {
    let shards: Vec<_> = (0..16u8)
        .map(|i| {
            let start = prefix_start(i << 4);
            let entries = (0..2560u16)
                .map(|j| {
                    let mut key = start;
                    key[30..].copy_from_slice(&j.to_be_bytes());
                    key
                })
                .collect();
            custom_shard(start, prefix_end((i << 4) | 15), entries)
        })
        .collect();
    measure(
        "dense-disable",
        shards.len(),
        global(BLACK, Some(CONFIG_SUPPLY_TRACKED), &shards, &[]),
    );
}
