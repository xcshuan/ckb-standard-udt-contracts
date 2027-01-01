use super::*;

const CAPACITY: u64 = 100_000_000_000;

fn access_meta(flags: u8, authority: &DeployedScript) -> Bytes {
    build_xudt_meta_data(
        flags,
        0,
        None,
        None,
        Some(input_lock_authority(authority.script_hash)),
        vec![],
    )
}

pub(super) struct AccessListCase {
    pub(super) context: Context,
    pub(super) tx: TransactionView,
}

pub(super) fn expect_tx_pass_with_cycles(context: &Context, tx: &TransactionView, max_cycles: u64) {
    verify_and_dump_failed_tx(context, tx, max_cycles).expect("tx should pass");
}

// Local edits read Meta from CellDep. Tests can vary the roles and locks independently.
pub(super) struct LocalEdit {
    pub context: Context,
    pub authority: DeployedScript,
    pub meta_data: Bytes,
    pub meta_lock: Option<DeployedScript>,
    pub output_lock: Option<DeployedScript>,
}

impl LocalEdit {
    pub fn new(flags: u8) -> Self {
        let mut context = Context::default();
        let authority = always_success_lock(&mut context, Bytes::from(vec![1]));
        let meta_data = access_meta(flags, &authority);
        Self {
            context,
            authority,
            meta_data,
            meta_lock: None,
            output_lock: None,
        }
    }

    pub fn build(
        mut self,
        include_authority_input: bool,
        inputs: Vec<Bytes>,
        outputs: Vec<Bytes>,
    ) -> AccessListCase {
        let cell_lock = always_success_lock(&mut self.context, Bytes::from(vec![2]));
        let meta = meta_script(&mut self.context);
        let access_list = access_list_script(&mut self.context, meta.script_hash);
        let meta_lock = self.meta_lock.as_ref().unwrap_or(&cell_lock);
        let output_lock = self.output_lock.as_ref().unwrap_or(&cell_lock);
        let meta_dep = create_typed_cell(
            &mut self.context,
            &meta_lock.script,
            &meta.script,
            CAPACITY,
            self.meta_data,
        );
        let mut builder = TransactionBuilder::default()
            .cell_dep(cell_dep(meta_dep))
            .cell_dep(cell_dep_for_script(&cell_lock))
            .cell_dep(cell_dep_for_script(&self.authority));
        if self.meta_lock.is_some() {
            builder = builder.cell_dep(cell_dep_for_script(meta_lock));
        }
        if self.output_lock.is_some() {
            builder = builder.cell_dep(cell_dep_for_script(output_lock));
        }
        builder = builder
            .cell_dep(cell_dep_for_script(&meta))
            .cell_dep(cell_dep_for_script(&access_list));
        if include_authority_input {
            builder = builder.input(create_funding_input(
                &mut self.context,
                &self.authority.script,
                CAPACITY,
            ));
        }
        finish_shards(
            self.context,
            builder,
            &access_list,
            &cell_lock,
            output_lock,
            inputs,
            outputs,
        )
    }
}

pub(super) fn access_list_update_tx(
    flags: u8,
    include_authority_input: bool,
    inputs: Vec<Bytes>,
    outputs: Vec<Bytes>,
) -> AccessListCase {
    LocalEdit::new(flags).build(include_authority_input, inputs, outputs)
}

pub(super) fn access_list_update_tx_with_plugin_authority(
    kind: AuthorityPlugin,
    outputs: Vec<Bytes>,
) -> AccessListCase {
    let mut context = Context::default();
    let (plugin, access) = kind.deploy(&mut context, Bytes::from_static(b"allow"));
    let meta_data =
        build_xudt_meta_data(CONFIG_ACCESS_ENABLED, 0, None, None, Some(access), vec![]);
    let edit = LocalEdit {
        context,
        authority: plugin,
        meta_data,
        meta_lock: None,
        output_lock: None,
    };
    edit.build(false, vec![full_domain_shard(vec![])], outputs)
}

pub(super) fn access_list_transition_tx(
    input_config_flags: u8,
    output_config_flags: u8,
    include_authority_input: bool,
    input_shards: Vec<Bytes>,
    output_shards: Vec<Bytes>,
) -> AccessListCase {
    let mut context = Context::default();
    let authority = always_success_lock(&mut context, Bytes::from(vec![1u8]));
    let cell_lock = always_success_lock(&mut context, Bytes::from(vec![2u8]));
    // Isolate the list rules from the real Meta script during mode changes.
    let meta = always_success_lock(&mut context, Bytes::from(vec![3u8; 32]));
    let access_list = access_list_script(&mut context, meta.script_hash);

    let meta_out_point = create_typed_cell(
        &mut context,
        &cell_lock.script,
        &meta.script,
        CAPACITY,
        crate::test_helpers::with_xudt_admin(
            access_meta(input_config_flags, &authority),
            Some(input_lock_authority(cell_lock.script_hash)),
        ),
    );
    let mut builder = TransactionBuilder::default()
        .input(
            CellInput::new_builder()
                .previous_output(meta_out_point)
                .build(),
        )
        .output(typed_output(&cell_lock.script, &meta.script, CAPACITY))
        .output_data(
            crate::test_helpers::with_xudt_admin(
                access_meta(output_config_flags, &authority),
                Some(input_lock_authority(cell_lock.script_hash)),
            )
            .pack(),
        )
        .cell_dep(cell_dep_for_script(&cell_lock))
        .cell_dep(cell_dep_for_script(&authority))
        .cell_dep(cell_dep_for_script(&meta))
        .cell_dep(cell_dep_for_script(&access_list));

    if include_authority_input {
        builder = builder.input(create_funding_input(
            &mut context,
            &authority.script,
            CAPACITY,
        ));
    }
    finish_shards(
        context,
        builder,
        &access_list,
        &cell_lock,
        &cell_lock,
        input_shards,
        output_shards,
    )
}

fn finish_shards(
    mut context: Context,
    mut builder: TransactionBuilder,
    access_list: &DeployedScript,
    input_lock: &DeployedScript,
    output_lock: &DeployedScript,
    inputs: Vec<Bytes>,
    outputs: Vec<Bytes>,
) -> AccessListCase {
    for data in inputs {
        let point = create_typed_cell(
            &mut context,
            &input_lock.script,
            &access_list.script,
            CAPACITY,
            data,
        );
        builder = builder.input(CellInput::new_builder().previous_output(point).build());
    }
    for data in outputs {
        builder = builder
            .output(typed_output(
                &output_lock.script,
                &access_list.script,
                CAPACITY,
            ))
            .output_data(data.pack());
    }
    let tx = context.complete_tx(builder.build());
    AccessListCase { context, tx }
}
