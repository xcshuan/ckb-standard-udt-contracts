#![allow(deprecated)]

#[cfg(target_arch = "riscv64")]
use crate::plugin::{hex_arg, spawn_and_wait};
use alloc::vec::Vec;
#[cfg(target_arch = "riscv64")]
use standard_udt_types::metadata::executable_hash_type;

use crate::cells::{has_input_lock_hash, has_type_hash};
use ckb_std::ckb_constants::Source;
#[cfg(target_arch = "riscv64")]
use ckb_std::dynamic_loading_c_impl::{CKBDLContext, Symbol};
use standard_udt_types::metadata::{Authority, AuthorityType};

use crate::error::ScriptError;

#[cfg(target_arch = "riscv64")]
type AuthorityFn = unsafe extern "C" fn(*const u8, *const u8, usize) -> core::ffi::c_int;

/// A single proof needs no cache.
pub fn require_authority(authority: Option<&Authority>) -> Result<(), ScriptError> {
    let authority = authority.ok_or(ScriptError::AuthorityMissing)?;
    verify_proof(authority)
}

fn verify_proof(authority: &Authority) -> Result<(), ScriptError> {
    authority
        .validate()
        .map_err(|_| ScriptError::InvalidAuthority)?;
    let hash = &authority.script_hash;
    let authorized = match authority.authority_type {
        AuthorityType::InputLock => {
            has_input_lock_hash(hash).map_err(|_| ScriptError::SyscallUnknown)?
        }
        AuthorityType::InputType => {
            has_type_hash(hash, Source::Input).map_err(|_| ScriptError::SyscallUnknown)?
        }
        AuthorityType::OutputType => {
            has_type_hash(hash, Source::Output).map_err(|_| ScriptError::SyscallUnknown)?
        }
        AuthorityType::DynamicLinking => run_dynamic_linking_authority(authority)?,
        AuthorityType::Spawn => run_spawn_authority(authority)?,
    };
    if authorized {
        Ok(())
    } else {
        Err(ScriptError::AuthorityFailed)
    }
}

/// A Meta update can require the same input authority for several fields.
/// Only successful checks can be reused. Any error stops the update.
#[derive(Default)]
pub struct AuthorityVerifier {
    approved: Vec<Authority>,
}

impl AuthorityVerifier {
    pub fn require(&mut self, authority: Option<&Authority>) -> Result<(), ScriptError> {
        let authority = authority.ok_or(ScriptError::AuthorityMissing)?;
        if self.approved.contains(authority) {
            return Ok(());
        }
        verify_proof(authority)?;
        self.approved.push(authority.clone());
        Ok(())
    }
}

#[cfg(target_arch = "riscv64")]
fn run_dynamic_linking_authority(authority: &Authority) -> Result<bool, ScriptError> {
    let script = authority
        .script
        .as_ref()
        .ok_or(ScriptError::InvalidAuthority)?;
    let code_hash = script.code_hash().raw_data();
    let mut context = unsafe { CKBDLContext::<[u8; 128 * 1024]>::new() };
    let library = context
        .load_by(
            &code_hash,
            executable_hash_type(script).map_err(|_| ScriptError::InvalidAuthority)?,
        )
        .map_err(|_| ScriptError::AuthorityFailed)?;
    let args = script.args().raw_data();

    let result = unsafe {
        let authorize: Symbol<AuthorityFn> = library
            .get(b"udt_authorize")
            .ok_or(ScriptError::AuthorityFailed)?;
        authorize(authority.script_hash.as_ptr(), args.as_ptr(), args.len())
    };

    Ok(result == 0)
}

#[cfg(not(target_arch = "riscv64"))]
fn run_dynamic_linking_authority(_authority: &Authority) -> Result<bool, ScriptError> {
    Err(ScriptError::AuthorityFailed)
}

#[cfg(target_arch = "riscv64")]
fn run_spawn_authority(authority: &Authority) -> Result<bool, ScriptError> {
    let script = authority
        .script
        .as_ref()
        .ok_or(ScriptError::InvalidAuthority)?;
    let code_hash = script.code_hash().raw_data();
    let authority_hash =
        hex_arg(&authority.script_hash).map_err(|_| ScriptError::InvalidAuthority)?;
    let script_args =
        hex_arg(&script.args().raw_data()).map_err(|_| ScriptError::InvalidAuthority)?;
    let hash_type = executable_hash_type(script).map_err(|_| ScriptError::InvalidAuthority)?;
    let code = spawn_and_wait(&code_hash, hash_type, &[&authority_hash, &script_args])
        .map_err(|_| ScriptError::AuthorityFailed)?;
    Ok(code == 0)
}

#[cfg(not(target_arch = "riscv64"))]
fn run_spawn_authority(_authority: &Authority) -> Result<bool, ScriptError> {
    Err(ScriptError::AuthorityFailed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ckb_std::ckb_types::{
        bytes::Bytes,
        core::ScriptHashType,
        packed::{Byte32, Script},
        prelude::*,
    };
    use standard_udt_types::metadata::AuthorityType;

    fn dummy_script() -> Script {
        Script::new_builder()
            .code_hash(Byte32::from_slice(&[9u8; 32]).expect("byte32"))
            .hash_type(ScriptHashType::Data)
            .args(Bytes::from(&b"args"[..]).pack())
            .build()
    }

    fn attr(authority_type: AuthorityType) -> Authority {
        Authority {
            authority_type,
            script_hash: [7u8; 32],
            script: None,
        }
    }

    fn valid_input_lock_authority(script_hash: [u8; 32]) -> Authority {
        Authority {
            authority_type: AuthorityType::InputLock,
            script_hash,
            script: None,
        }
    }

    #[test]
    fn executable_authorities_require_a_script() {
        assert_eq!(
            verify_proof(&attr(AuthorityType::DynamicLinking)),
            Err(ScriptError::InvalidAuthority)
        );
        assert_eq!(
            verify_proof(&attr(AuthorityType::Spawn)),
            Err(ScriptError::InvalidAuthority)
        );
    }

    #[test]
    fn authority_shape_rejects_scripts_for_hash_scan_modes() {
        let script = dummy_script();
        let authority = Authority {
            authority_type: AuthorityType::InputLock,
            script_hash: [0u8; 32],
            script: Some(script),
        };

        assert_eq!(verify_proof(&authority), Err(ScriptError::InvalidAuthority));
    }

    #[test]
    fn authority_shape_requires_script_for_executable_modes() {
        let authority = Authority {
            authority_type: AuthorityType::DynamicLinking,
            script_hash: [0u8; 32],
            script: None,
        };

        assert_eq!(verify_proof(&authority), Err(ScriptError::InvalidAuthority));
    }

    #[test]
    fn authority_shape_rejects_mismatched_script_hash() {
        let script = dummy_script();
        let authority = Authority {
            authority_type: AuthorityType::Spawn,
            script_hash: [0u8; 32],
            script: Some(script),
        };

        assert_eq!(verify_proof(&authority), Err(ScriptError::InvalidAuthority));
    }

    #[test]
    fn authority_shape_accepts_matching_executable_script() {
        let script = dummy_script();
        let script_hash: [u8; 32] = script.calc_script_hash().unpack();
        let authority = Authority {
            authority_type: AuthorityType::DynamicLinking,
            script_hash,
            script: Some(script),
        };

        assert_eq!(authority.validate(), Ok(()));
    }

    #[test]
    fn single_and_cached_checks_reject_missing_authority() {
        let mut verifier = AuthorityVerifier::default();
        assert_eq!(require_authority(None), Err(ScriptError::AuthorityMissing));
        assert_eq!(verifier.require(None), Err(ScriptError::AuthorityMissing));
    }

    #[test]
    fn verifier_does_not_cache_errors() {
        let invalid = attr(AuthorityType::Spawn);
        let mut verifier = AuthorityVerifier::default();
        for _ in 0..2 {
            assert_eq!(
                verifier.require(Some(&invalid)),
                Err(ScriptError::InvalidAuthority)
            );
        }
        assert!(verifier.approved.is_empty());
    }

    #[test]
    fn verifier_reuses_only_the_exact_approved_descriptor() {
        // The host cannot run a lock syscall. Seed the cache with its result.
        let role = valid_input_lock_authority([3; 32]);
        let mut verifier = AuthorityVerifier {
            approved: alloc::vec![role.clone()],
        };
        assert_eq!(verifier.require(Some(&role)), Ok(()));
        let mut different = role;
        different.authority_type = AuthorityType::Spawn;
        assert_eq!(
            verifier.require(Some(&different)),
            Err(ScriptError::InvalidAuthority)
        );
        assert_eq!(verifier.approved.len(), 1);
    }
}
