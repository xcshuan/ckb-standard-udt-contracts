use super::DeployedScript;
use ckb_testtool::{
    ckb_types::{bytes::Bytes, core::DepType, packed::*, prelude::*},
    context::Context,
};

pub fn cell_dep_for_script(deployed: &DeployedScript) -> CellDep {
    cell_dep(deployed.out_point.clone())
}

pub fn typed_output(lock: &Script, type_script: &Script, capacity: u64) -> CellOutput {
    CellOutput::new_builder()
        .capacity(capacity.pack())
        .lock(lock.clone())
        .type_(Some(type_script.clone()).pack())
        .build()
}

pub fn normal_output(lock: &Script, capacity: u64) -> CellOutput {
    CellOutput::new_builder()
        .capacity(capacity.pack())
        .lock(lock.clone())
        .build()
}

pub fn create_typed_cell(
    context: &mut Context,
    lock: &Script,
    type_script: &Script,
    capacity: u64,
    data: Bytes,
) -> OutPoint {
    context.create_cell(typed_output(lock, type_script, capacity), data)
}

pub fn create_funding_input(context: &mut Context, lock: &Script, capacity: u64) -> CellInput {
    let out_point = context.create_cell(normal_output(lock, capacity), Bytes::new());
    CellInput::new_builder().previous_output(out_point).build()
}

pub fn cell_dep(out_point: OutPoint) -> CellDep {
    CellDep::new_builder()
        .out_point(out_point)
        .dep_type(DepType::Code.into())
        .build()
}
