use super::*;
use standard_udt_types::metadata::XudtMeta;

struct Destroy {
    context: Context,
    lock: DeployedScript,
    meta: DeployedScript,
    data: XudtMeta,
    list_input: bool,
    output: Option<(DeployedScript, Bytes)>,
}

impl Destroy {
    fn new(flags: u8) -> Self {
        let mut context = Context::default();
        let lock = always_success_lock(&mut context);
        let meta = meta_script(&mut context);
        let mut data = crate::test_helpers::empty_xudt_meta(flags, 0);
        data.admin_authority = Some(input_lock_authority(lock.script_hash));
        Self {
            context,
            lock,
            meta,
            data,
            list_input: false,
            output: None,
        }
    }

    fn with_list_input(mut self) -> Self {
        self.list_input = true;
        self
    }

    fn build(mut self) -> UpdateCase {
        let lock = &self.lock.script;
        let point = create_typed_cell(
            &mut self.context,
            lock,
            &self.meta.script,
            100_000_000_000,
            self.data.to_bytes().unwrap().into(),
        );
        let mut tx = TransactionBuilder::default()
            .input(CellInput::new_builder().previous_output(point).build())
            .cell_dep(cell_dep_for_script(&self.lock))
            .cell_dep(cell_dep_for_script(&self.meta));
        if self.list_input {
            let list = access_list_script(&mut self.context, self.meta.script_hash);
            let point = create_typed_cell(
                &mut self.context,
                lock,
                &list.script,
                100_000_000_000,
                full_domain_shard(),
            );
            tx = tx
                .input(CellInput::new_builder().previous_output(point).build())
                .cell_dep(cell_dep_for_script(&list));
        }
        if let Some((script, data)) = self.output {
            tx = tx
                .output(typed_output(lock, &script.script, 100_000_000_000))
                .output_data(data.pack())
                .cell_dep(cell_dep_for_script(&script));
        }
        let tx = self.context.complete_tx(tx.build());
        UpdateCase {
            context: self.context,
            tx,
        }
    }
}

#[test]
fn xudt_meta_destroy_accepts_tracked_zero_supply_when_access_disabled() {
    let case = Destroy::new(CONFIG_SUPPLY_TRACKED).build();

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn xudt_meta_reclamation_ignores_redundant_meta_dep() {
    let case = Destroy::new(CONFIG_SUPPLY_TRACKED | CONFIG_ACCESS_ENABLED)
        .with_list_input()
        .build();
    expect_tx_pass(&case.context, &case.tx);
    let input = case.tx.inputs().get(0).unwrap().previous_output();
    let tx = case
        .tx
        .as_advanced_builder()
        .cell_dep(crate::test_helpers::cell_dep(input))
        .build();
    expect_tx_pass(&case.context, &tx);
}

#[test]
fn xudt_meta_destroy_rejects_same_token_xudt_outputs() {
    let mut destroy = Destroy::new(CONFIG_SUPPLY_TRACKED);
    let token = xudt_script(&mut destroy.context, destroy.meta.script_hash);
    destroy.output = Some((token, udt_amount_bytes(1)));
    let case = destroy.build();

    expect_tx_fail_with_code(&case.context, &case.tx, 31);
}

#[test]
fn xudt_meta_destroy_rejects_metadata_authority_without_admin_authority() {
    let mut destroy = Destroy::new(CONFIG_SUPPLY_TRACKED);
    destroy.data.metadata_authority = destroy.data.admin_authority.take();
    let case = destroy.build();

    expect_tx_fail_with_code(&case.context, &case.tx, 50);
}

#[test]
fn xudt_meta_destroy_rejects_access_authority_without_admin_authority() {
    let mut destroy = Destroy::new(CONFIG_SUPPLY_TRACKED);
    destroy.data.access_authority = destroy.data.admin_authority.take();
    let case = destroy.build();

    expect_tx_fail_with_code(&case.context, &case.tx, 50);
}

#[test]
fn xudt_meta_destroy_rejects_tracked_nonzero_supply() {
    let mut destroy = Destroy::new(CONFIG_SUPPLY_TRACKED);
    destroy.data.current_supply = 1;
    let case = destroy.build();

    expect_tx_fail_with_code(&case.context, &case.tx, 31);
}

#[test]
fn xudt_meta_destroy_rejects_active_access_without_full_domain_inputs() {
    let case = Destroy::new(CONFIG_SUPPLY_TRACKED | CONFIG_ACCESS_ENABLED).build();

    expect_tx_fail_with_code(&case.context, &case.tx, 60);
}

#[test]
fn xudt_meta_destroy_accepts_active_access_with_full_domain_inputs() {
    let case = Destroy::new(CONFIG_SUPPLY_TRACKED | CONFIG_ACCESS_ENABLED)
        .with_list_input()
        .build();

    expect_tx_pass(&case.context, &case.tx);
}

#[test]
fn xudt_meta_destroy_rejects_access_list_outputs() {
    let mut destroy = Destroy::new(CONFIG_SUPPLY_TRACKED | CONFIG_ACCESS_ENABLED).with_list_input();
    let list = access_list_script(&mut destroy.context, destroy.meta.script_hash);
    destroy.output = Some((list, full_domain_shard()));
    let case = destroy.build();

    // The input schedules access-list, which rejects the leftover output.
    expect_tx_fail_with_code(&case.context, &case.tx, 61);
}
