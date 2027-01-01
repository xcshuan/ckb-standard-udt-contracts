use alloc::vec::Vec;
use ckb_std::{
    ckb_constants::{CellField, Source},
    error::SysError,
    high_level::{load_cell_lock_hash, load_cell_type_hash, load_script},
    syscalls,
};
use standard_udt_types::metadata::AccessListRange;

use ckb_std::ckb_types::{
    bytes::Bytes,
    core::ScriptHashType,
    packed::{Byte32, Script},
    prelude::*,
};

const ALWAYS_SUCCESS_LOCK_CODE_HASH_WHITELIST: [[u8; 32]; 1] = [[
    0x3b, 0x52, 0x1c, 0xc4, 0xb5, 0x52, 0xf1, 0x09, 0xd0, 0x92, 0xd8, 0xcc, 0x46, 0x8a, 0x80, 0x48,
    0xac, 0xb5, 0x3c, 0x59, 0x52, 0xdb, 0xe7, 0x69, 0xd2, 0xb2, 0xf9, 0xcf, 0x6e, 0x47, 0xf7, 0xf1,
]];

#[cfg(debug_assertions)]
const TESTTOOL_ALWAYS_SUCCESS_LOCK_CODE_HASH: [u8; 32] = [
    0xe6, 0x83, 0xb0, 0x41, 0x39, 0x34, 0x47, 0x68, 0x34, 0x84, 0x99, 0xc2, 0x3e, 0xb1, 0x32, 0x6d,
    0x5a, 0x52, 0xd6, 0xdb, 0x00, 0x6c, 0x0d, 0x2f, 0xec, 0xe0, 0x0a, 0x83, 0x1f, 0x36, 0x60, 0xd7,
];

fn is_allowed_always_success_lock_code_hash(code_hash: &[u8; 32]) -> bool {
    if ALWAYS_SUCCESS_LOCK_CODE_HASH_WHITELIST.contains(code_hash) {
        return true;
    }

    #[cfg(debug_assertions)]
    {
        code_hash == &TESTTOOL_ALWAYS_SUCCESS_LOCK_CODE_HASH
    }

    #[cfg(not(debug_assertions))]
    {
        false
    }
}

/// CKB supplies a verified Script (16-byte table header, Byte32, hash_type, Bytes).
/// Args are unrestricted. Read only the fixed prefix, even for very long args.
pub fn is_allowed_state_lock(index: usize) -> Result<bool, SysError> {
    let mut prefix = [0u8; 49];
    match syscalls::load_cell_by_field(&mut prefix, 0, index, Source::GroupOutput, CellField::Lock)
    {
        Err(SysError::LengthNotEnough(len)) if len >= 53 => Ok(allowed_lock_prefix(&prefix)),
        Ok(_) | Err(SysError::LengthNotEnough(_)) => Ok(false),
        Err(error) => Err(error),
    }
}

fn allowed_lock_prefix(prefix: &[u8; 49]) -> bool {
    let mut code_hash = [0; 32];
    code_hash.copy_from_slice(&prefix[16..48]);
    prefix[48] == ScriptHashType::Data2 as u8
        && is_allowed_always_success_lock_code_hash(&code_hash)
}

/// Token and list args contain a Meta hash. Meta scripts use a Type ID of the same size.
pub fn load_hash_arg<E: From<SysError>>(invalid_args: E) -> Result<[u8; 32], E> {
    let args = load_script()?.args().raw_data();
    args.as_ref().try_into().map_err(|_| invalid_args)
}

pub fn has_bound_cells(
    meta_type_hash: &[u8; 32],
    code_hash: &[u8; 32],
    sources: &[Source],
) -> Result<bool, SysError> {
    let expected = bound_type_hash(meta_type_hash, code_hash);
    for &source in sources {
        if has_type_hash(&expected, source)? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn has_input_lock_hash(hash: &[u8; 32]) -> Result<bool, SysError> {
    let locks = (0..).map(|index| load_cell_lock_hash(index, Source::Input));
    contains_hash(locks, *hash)
}

pub fn has_type_hash(hash: &[u8; 32], source: Source) -> Result<bool, SysError> {
    let types = (0..).map(|index| load_cell_type_hash(index, source));
    contains_hash(types, Some(*hash))
}

/// A missing type is a normal cell. Only IndexOutOfBound ends the scan.
fn contains_hash<T: PartialEq>(
    hashes: impl IntoIterator<Item = Result<T, SysError>>,
    target: T,
) -> Result<bool, SysError> {
    for result in hashes {
        match result {
            Ok(hash) if hash == target => return Ok(true),
            Ok(_) => continue,
            Err(SysError::IndexOutOfBound) => break,
            Err(error) => return Err(error),
        }
    }
    Ok(false)
}

pub fn bound_type_hash(meta_type_hash: &[u8; 32], code_hash: &[u8; 32]) -> [u8; 32] {
    let script = Script::new_builder()
        .code_hash(Byte32::from_slice(code_hash).expect("code hash is byte32"))
        .hash_type(ScriptHashType::Data2)
        .args(Bytes::from(Vec::from(meta_type_hash.as_slice())).pack())
        .build();
    script.calc_script_hash().unpack()
}

/// Read a bound AccessList cell without allocating its entry vector.
pub fn load_access_list_range(
    index: usize,
    source: Source,
) -> Result<Option<AccessListRange>, SysError> {
    let mut header = [0; 80];
    let size = match syscalls::load_cell_data(&mut header, 0, index, source) {
        Ok(n) if n == header.len() => n,
        Ok(_) => return Ok(None),
        Err(SysError::LengthNotEnough(n)) => n,
        Err(error) => return Err(error),
    };
    Ok(AccessListRange::from_shard_header(&header, size).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token_script(hash_type: ScriptHashType, code_hash: [u8; 32], args: [u8; 32]) -> Script {
        Script::new_builder()
            .code_hash(Byte32::from_slice(&code_hash).expect("byte32"))
            .hash_type(hash_type)
            .args(Bytes::from(args.to_vec()).pack())
            .build()
    }

    #[test]
    fn state_lock_prefix_matches_packed_script_and_ignores_args() {
        for len in [0, 1, 32, 4096] {
            for (kind, hash, allowed) in [
                (
                    ScriptHashType::Data2,
                    ALWAYS_SUCCESS_LOCK_CODE_HASH_WHITELIST[0],
                    true,
                ),
                (
                    ScriptHashType::Data1,
                    ALWAYS_SUCCESS_LOCK_CODE_HASH_WHITELIST[0],
                    false,
                ),
                (
                    ScriptHashType::Type,
                    ALWAYS_SUCCESS_LOCK_CODE_HASH_WHITELIST[0],
                    false,
                ),
                (ScriptHashType::Data2, [0u8; 32], false),
            ] {
                let lock = Script::new_builder()
                    .code_hash(Byte32::from_slice(&hash).unwrap())
                    .hash_type(kind)
                    .args(Bytes::from(alloc::vec![7u8; len]).pack())
                    .build();
                assert_eq!(lock.as_slice().len(), 53 + len);
                assert_eq!(
                    allowed_lock_prefix(lock.as_slice()[..49].try_into().unwrap()),
                    allowed
                );
            }
        }
    }

    #[test]
    fn bound_type_hash_matches_equivalent_data2_script() {
        let meta_type_hash = [1u8; 32];
        let code_hash = [2u8; 32];
        let matching = token_script(ScriptHashType::Data2, code_hash, meta_type_hash);
        let expected: [u8; 32] = matching.calc_script_hash().unpack();

        let bound = bound_type_hash(&meta_type_hash, &code_hash);
        assert_eq!(bound, expected);
        for different in [
            token_script(ScriptHashType::Data, code_hash, meta_type_hash),
            token_script(ScriptHashType::Data2, [3; 32], meta_type_hash),
            token_script(ScriptHashType::Data2, code_hash, [4; 32]),
        ] {
            let hash: [u8; 32] = different.calc_script_hash().unpack();
            assert_ne!(bound, hash);
        }
    }

    #[test]
    fn lock_hash_scanner_stops_at_match_or_end_of_input() {
        let locks = [
            Ok([1; 32]),
            Ok([2; 32]),
            Err(SysError::IndexOutOfBound),
            Err(SysError::Encoding),
        ];
        assert_eq!(contains_hash(locks, [2; 32]), Ok(true));
        assert_eq!(contains_hash(locks, [3; 32]), Ok(false));
    }

    #[test]
    fn lock_hash_scanner_preserves_unexpected_syscall_error() {
        let error = SysError::LengthNotEnough(32);
        assert_eq!(
            contains_hash([Err(error), Ok([2; 32])], [2; 32]),
            Err(error)
        );
        assert_eq!(contains_hash([Ok([2; 32]), Err(error)], [2; 32]), Ok(true));
    }

    #[test]
    fn type_hash_scanner_skips_untyped_cells() {
        let types = [Ok(None), Ok(Some([2; 32])), Err(SysError::IndexOutOfBound)];
        assert_eq!(contains_hash(types, Some([2; 32])), Ok(true));
        assert_eq!(contains_hash(types, Some([3; 32])), Ok(false));
    }

    #[test]
    fn type_hash_scanner_preserves_unexpected_syscall_error() {
        let error = SysError::LengthNotEnough(32);
        assert_eq!(
            contains_hash([Ok(None), Err(error)], Some([2; 32])),
            Err(error)
        );
    }
}
