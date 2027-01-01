#![allow(deprecated)]

#[cfg(target_arch = "riscv64")]
use alloc::{ffi::CString, string::ToString};
#[cfg(target_arch = "riscv64")]
use standard_udt_script_utils::{
    cells::{has_input_lock_hash, has_type_hash},
    plugin::{hex_arg, spawn_and_wait},
};

#[cfg(target_arch = "riscv64")]
use ckb_std::{
    ckb_constants::Source,
    ckb_types::prelude::*,
    dynamic_loading_c_impl::{CKBDLContext, Symbol},
};

use crate::error::Error;
use standard_udt_types::metadata::Extension;
#[cfg(target_arch = "riscv64")]
use standard_udt_types::metadata::{ExtensionType, executable_hash_type};

/// Values are part of the extension ABI.
#[derive(Clone, Copy)]
#[repr(u8)]
pub enum Operation {
    Transfer = 0,
    Mint = 1,
    ProtocolBurn = 2,
}

#[cfg(target_arch = "riscv64")]
impl Operation {
    // The plugin ABI reserves 0. Every subsequent mint requires authorization.
    pub const fn mint_authority_context(self) -> u8 {
        match self {
            Self::Mint => 1,
            Self::Transfer | Self::ProtocolBurn => 2,
        }
    }
}

#[cfg(target_arch = "riscv64")]
type ExtensionFn =
    unsafe extern "C" fn(*const u8, u8, u8, *const u8, usize, u8) -> core::ffi::c_int;

#[cfg(target_arch = "riscv64")]
pub fn run_extensions(operation: Operation, extensions: &[Extension]) -> Result<(), Error> {
    for (index, extension) in extensions.iter().enumerate() {
        match extension.extension_type {
            ExtensionType::InputLock => {
                let hash = extension.script.calc_script_hash().unpack();
                if has_input_lock_hash(&hash) != Ok(true) {
                    return Err(Error::ExtensionFailed);
                }
            }
            ExtensionType::InputType => require_type_extension(extension, Source::Input)?,
            ExtensionType::OutputType => require_type_extension(extension, Source::Output)?,
            ExtensionType::DynamicLinking => {
                run_dynamic_linking_extension(operation, index, extension)?
            }
            ExtensionType::Spawn => run_spawn_extension(operation, index, extension)?,
        }
    }
    Ok(())
}

#[cfg(not(target_arch = "riscv64"))]
pub fn run_extensions(_operation: Operation, extensions: &[Extension]) -> Result<(), Error> {
    if extensions.is_empty() {
        Ok(())
    } else {
        Err(Error::ExtensionFailed)
    }
}

#[cfg(target_arch = "riscv64")]
fn require_type_extension(extension: &Extension, source: Source) -> Result<(), Error> {
    let hash = extension.script.calc_script_hash().unpack();
    if has_type_hash(&hash, source) != Ok(true) {
        return Err(Error::ExtensionFailed);
    }
    Ok(())
}

#[cfg(target_arch = "riscv64")]
fn run_dynamic_linking_extension(
    operation: Operation,
    index: usize,
    extension: &Extension,
) -> Result<(), Error> {
    let script = &extension.script;
    let code_hash = script.code_hash().raw_data();
    let mut context = unsafe { CKBDLContext::<[u8; 128 * 1024]>::new() };
    let library = context
        .load_by(
            &code_hash,
            executable_hash_type(script).map_err(|_| Error::InvalidMetaData)?,
        )
        .map_err(|_| Error::ExtensionFailed)?;
    let ext_data = script.args().raw_data();

    let script_hash: [u8; 32] = script.calc_script_hash().unpack();
    let result = unsafe {
        let validate: Symbol<ExtensionFn> =
            library.get(b"udt_validate").ok_or(Error::ExtensionFailed)?;
        validate(
            script_hash.as_ptr(),
            operation as u8,
            index as u8,
            ext_data.as_ptr(),
            ext_data.len(),
            operation.mint_authority_context(),
        )
    };

    if result == 0 {
        Ok(())
    } else {
        Err(Error::ExtensionFailed)
    }
}

#[cfg(target_arch = "riscv64")]
fn decimal_arg(value: u8) -> Result<CString, Error> {
    CString::new(value.to_string()).map_err(|_| Error::InvalidMetaData)
}

#[cfg(target_arch = "riscv64")]
fn run_spawn_extension(
    operation: Operation,
    index: usize,
    extension: &Extension,
) -> Result<(), Error> {
    let script = &extension.script;
    let code_hash = script.code_hash().raw_data();
    let op = decimal_arg(operation as u8)?;
    let ext_index = decimal_arg(index as u8)?;
    let ext_data = hex_arg(&script.args().raw_data()).map_err(|_| Error::InvalidMetaData)?;
    let checked = decimal_arg(operation.mint_authority_context())?;
    let args = [
        op.as_c_str(),
        ext_index.as_c_str(),
        ext_data.as_c_str(),
        checked.as_c_str(),
    ];
    let exit_code = spawn_and_wait(
        &code_hash,
        executable_hash_type(script).map_err(|_| Error::InvalidMetaData)?,
        &args,
    )
    .map_err(|_| Error::ExtensionFailed)?;
    if exit_code == 0 {
        Ok(())
    } else {
        Err(Error::ExtensionFailed)
    }
}
