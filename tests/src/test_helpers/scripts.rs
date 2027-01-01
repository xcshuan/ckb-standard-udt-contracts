use ckb_testtool::{
    builtin::ALWAYS_SUCCESS,
    ckb_types::{
        bytes::Bytes,
        core::ScriptHashType,
        packed::{OutPoint, Script},
        prelude::*,
    },
    context::Context,
};
use std::{env, fs, path::PathBuf};

pub struct DeployedScript {
    pub out_point: OutPoint,
    pub script: Script,
    pub script_hash: [u8; 32],
}

pub fn script_hash(script: &Script) -> [u8; 32] {
    script.calc_script_hash().unpack()
}

pub fn load_binary(name: &str) -> Bytes {
    let mode = env::var("MODE")
        .unwrap_or_else(|_| "release".into())
        .to_ascii_lowercase();
    assert!(
        matches!(mode.as_str(), "debug" | "release"),
        "invalid MODE: {mode}"
    );
    let build = match env::var_os("TOP") {
        Some(root) => PathBuf::from(root).join("build"),
        None if PathBuf::from("build").exists() => PathBuf::from("build"),
        None => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../build"),
    };
    let path = build.join(mode).join(name);
    fs::read(&path)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()))
        .into()
}

pub fn deploy_type_hash_dynamic_library(
    context: &mut Context,
    lock: &Script,
    binary_name: &str,
    args: Bytes,
) -> DeployedScript {
    // The code cell needs an actual type script for the VM to resolve it by type hash.
    let out_point = super::create_typed_cell(
        context,
        lock,
        lock,
        100_000_000_000,
        load_binary(binary_name),
    );
    let script = context
        .build_script_with_hash_type(&out_point, ScriptHashType::Type, args)
        .expect("build Type dynamic library script");
    DeployedScript {
        out_point,
        script_hash: script_hash(&script),
        script,
    }
}

pub fn deploy_type_script(context: &mut Context, binary_name: &str, args: Bytes) -> DeployedScript {
    deploy_script(context, binary_name, ScriptHashType::Type, args)
}

pub fn deploy_data2_script(
    context: &mut Context,
    binary_name: &str,
    args: Bytes,
) -> DeployedScript {
    deploy_script(context, binary_name, ScriptHashType::Data2, args)
}

pub fn deploy_data_script(context: &mut Context, binary_name: &str, args: Bytes) -> DeployedScript {
    deploy_script(context, binary_name, ScriptHashType::Data, args)
}

pub fn deploy_script(
    context: &mut Context,
    binary_name: &str,
    hash_type: ScriptHashType,
    args: Bytes,
) -> DeployedScript {
    let out_point = context.deploy_cell(load_binary(binary_name));
    let script = context
        .build_script_with_hash_type(&out_point, hash_type, args)
        .expect("build deployed script");
    let script_hash = script_hash(&script);
    DeployedScript {
        out_point,
        script,
        script_hash,
    }
}

pub fn always_success_lock(context: &mut Context, args: Bytes) -> DeployedScript {
    always_success_lock_with_hash_type(context, ScriptHashType::Data2, args)
}

pub fn always_success_lock_with_hash_type(
    context: &mut Context,
    hash_type: ScriptHashType,
    args: Bytes,
) -> DeployedScript {
    let out_point = context.deploy_cell(ALWAYS_SUCCESS.clone());
    let script = context
        .build_script_with_hash_type(&out_point, hash_type, args)
        .expect("build always-success lock");
    let script_hash = script_hash(&script);
    DeployedScript {
        out_point,
        script,
        script_hash,
    }
}

pub fn always_success_lock_empty(context: &mut Context) -> DeployedScript {
    always_success_lock(context, Bytes::new())
}

pub fn non_whitelisted_lock(context: &mut Context) -> DeployedScript {
    let out_point = context.deploy_cell(Bytes::from(vec![1u8]));
    let script = context
        .build_script_with_hash_type(&out_point, ScriptHashType::Data2, Bytes::new())
        .expect("build non-whitelisted lock");
    let script_hash = script_hash(&script);
    DeployedScript {
        out_point,
        script,
        script_hash,
    }
}

pub fn fake_data2_script(context: &mut Context, args_hash: [u8; 32]) -> DeployedScript {
    always_success_lock(context, Bytes::from(args_hash.to_vec()))
}

pub fn sudt_meta_script(context: &mut Context, args: Bytes) -> DeployedScript {
    deploy_data2_script(context, "sudt-meta", args)
}

pub fn xudt_meta_script(context: &mut Context) -> DeployedScript {
    deploy_data2_script(context, "xudt-meta", Bytes::from(vec![2u8; 32]))
}

pub fn sudt_script(context: &mut Context, meta_type_hash: [u8; 32]) -> DeployedScript {
    deploy_data2_script(context, "sudt", Bytes::from(meta_type_hash.to_vec()))
}

pub fn xudt_script(context: &mut Context, meta_type_hash: [u8; 32]) -> DeployedScript {
    deploy_data2_script(context, "xudt", Bytes::from(meta_type_hash.to_vec()))
}

pub fn access_list_script(context: &mut Context, meta_type_hash: [u8; 32]) -> DeployedScript {
    deploy_data2_script(context, "access-list", Bytes::from(meta_type_hash.to_vec()))
}
