use alloc::{ffi::CString, vec::Vec};
use ckb_std::{
    ckb_types::core::ScriptHashType, error::SysError, high_level::spawn_cell, syscalls::wait,
};
use core::ffi::CStr;

pub fn hex_arg(data: &[u8]) -> Result<CString, alloc::ffi::NulError> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = Vec::with_capacity(data.len() * 2 + 1);
    for byte in data {
        out.push(HEX[(byte >> 4) as usize]);
        out.push(HEX[(byte & 0x0f) as usize]);
    }
    CString::new(out)
}

pub fn spawn_and_wait(
    code_hash: &[u8],
    hash_type: ScriptHashType,
    args: &[&CStr],
) -> Result<i8, SysError> {
    wait(spawn_cell(code_hash, hash_type, args, &[])?)
}
