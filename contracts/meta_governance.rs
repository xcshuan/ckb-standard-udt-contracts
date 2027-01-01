use standard_udt_script_utils::{authority::AuthorityVerifier, error::ScriptError};
use standard_udt_types::metadata::Authority;

/// Admin controls every reassignment while present. Without Admin, only the
/// previous holder can transfer or clear its role. An empty role stays empty.
pub fn require_role_changes(
    verifier: &mut AuthorityVerifier,
    input_admin: Option<&Authority>,
    roles: &[(&Option<Authority>, &Option<Authority>)],
) -> Result<(), ScriptError> {
    for (before, after) in roles {
        if before != after {
            verifier.require(input_admin.or(before.as_ref()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use standard_udt_types::metadata::AuthorityType;

    // A missing executable makes the selected proof fail before any VM syscall.
    fn invalid_proof() -> Authority {
        Authority {
            authority_type: AuthorityType::Spawn,
            script_hash: [1; 32],
            script: None,
        }
    }

    #[test]
    fn without_admin_only_changed_roles_require_their_previous_holder() {
        let role = Some(invalid_proof());
        let mut verifier = AuthorityVerifier::default();
        assert_eq!(
            require_role_changes(&mut verifier, None, &[(&role, &role)]),
            Ok(())
        );
        assert_eq!(
            require_role_changes(&mut verifier, None, &[(&None, &role)]),
            Err(ScriptError::AuthorityMissing)
        );
        assert_eq!(
            require_role_changes(&mut verifier, None, &[(&role, &None)]),
            Err(ScriptError::InvalidAuthority)
        );
    }

    #[test]
    fn failed_admin_proof_does_not_fall_back_to_the_empty_role() {
        let admin = invalid_proof();
        let new_role = Some(invalid_proof());
        let mut verifier = AuthorityVerifier::default();
        assert_eq!(
            require_role_changes(&mut verifier, Some(&admin), &[(&None, &new_role)]),
            Err(ScriptError::InvalidAuthority)
        );
    }
}
