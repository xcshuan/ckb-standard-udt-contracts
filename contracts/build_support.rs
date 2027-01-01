use std::{env, fs, path::PathBuf};

/// Bind dependent scripts by Data2 hash. Host checks do not load on-chain code.
pub fn generate_hashes(names: &[&str]) {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../build_support.rs");
    let contract = env::var("TARGET").as_deref() == Ok("riscv64imac-unknown-none-elf");
    let mut constants = String::new();
    for name in names {
        println!("cargo:rerun-if-env-changed={name}");
        let hash = match env::var(name) {
            Ok(raw) => parse_hash(name, &raw),
            Err(_) if contract => panic!("{name} must be set to a 64-character Data2 code hash"),
            Err(_) => {
                println!("cargo:warning={name} not set; using zero code hash for host build");
                [0; 32]
            }
        };
        constants.push_str(&format!("pub const {name}: [u8; 32] = {hash:?};\n"));
    }
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by Cargo"));
    fs::write(out_dir.join("generated_constants.rs"), constants).expect("write code hashes");
}

fn parse_hash(name: &str, raw: &str) -> [u8; 32] {
    let mut hash = [0; 32];
    assert!(
        raw.len() == 64 && raw.as_bytes().iter().all(u8::is_ascii_hexdigit),
        "{name} must be exactly 64 hex characters"
    );
    for (index, byte) in hash.iter_mut().enumerate() {
        let start = index * 2;
        *byte = u8::from_str_radix(&raw[start..start + 2], 16).expect("validated hex pair");
    }
    hash
}
