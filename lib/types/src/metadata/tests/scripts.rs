use super::empty_xudt;
use crate::{
    error::Error,
    metadata::{
        ckb::{
            bytes::Bytes,
            core::ScriptHashType,
            packed::{Byte32, Script},
            prelude::*,
        },
        executable_hash_type,
        extension::validate_extensions,
        Authority, AuthorityType, Extension, ExtensionType,
    },
};
use alloc::vec;

fn build_script(tag: u8) -> Script {
    Script::new_builder()
        .code_hash(Byte32::from_slice(&[tag; 32]).expect("byte32"))
        .hash_type(ScriptHashType::Data)
        .args(Bytes::from(vec![tag; 4]).pack())
        .build()
}

fn extension(extension_type: ExtensionType, tag: u8) -> Extension {
    Extension {
        extension_type,
        script: build_script(tag),
    }
}

#[test]
fn authority_enforces_type_shape_and_hash() {
    let script = build_script(0x22);
    let script_hash: [u8; 32] = script.calc_script_hash().unpack();

    let forbidden_script = Authority {
        authority_type: AuthorityType::InputLock,
        script_hash,
        script: Some(script.clone()),
    };
    assert!(matches!(
        forbidden_script.validate(),
        Err(Error::InvalidScriptShape)
    ));

    let missing_script = Authority {
        authority_type: AuthorityType::Spawn,
        script_hash,
        script: None,
    };
    assert!(matches!(
        missing_script.validate(),
        Err(Error::InvalidScriptShape)
    ));

    let wrong_hash = Authority {
        authority_type: AuthorityType::DynamicLinking,
        script_hash: [0u8; 32],
        script: Some(script),
    };
    assert!(matches!(
        wrong_hash.validate(),
        Err(Error::InvalidScriptHash)
    ));
}

#[test]
fn executable_descriptors_use_the_runtime_hash_type_set() {
    for value in 0..=u8::MAX {
        let script = build_script(1).as_builder().hash_type(value).build();
        let expected = match value {
            0 => Ok(ScriptHashType::Data),
            1 => Ok(ScriptHashType::Type),
            2 => Ok(ScriptHashType::Data1),
            4 => Ok(ScriptHashType::Data2),
            _ => Err(Error::InvalidScriptHashType),
        };
        assert_eq!(executable_hash_type(&script), expected);
        for authority_type in [AuthorityType::DynamicLinking, AuthorityType::Spawn] {
            let role = Authority {
                authority_type,
                script_hash: script.calc_script_hash().unpack(),
                script: Some(script.clone()),
            };
            assert_eq!(role.validate(), expected.map(|_| ()));
        }
        for extension_type in [ExtensionType::DynamicLinking, ExtensionType::Spawn] {
            let ext = Extension {
                extension_type,
                script: script.clone(),
            };
            assert_eq!(validate_extensions(&[ext]), expected.map(|_| ()));
        }
    }
}

#[test]
fn authority_and_extension_tags_match_the_wire_format() {
    for (tag, authority, extension) in [
        (0, AuthorityType::InputLock, ExtensionType::InputLock),
        (1, AuthorityType::InputType, ExtensionType::InputType),
        (2, AuthorityType::OutputType, ExtensionType::OutputType),
        (
            3,
            AuthorityType::DynamicLinking,
            ExtensionType::DynamicLinking,
        ),
        (4, AuthorityType::Spawn, ExtensionType::Spawn),
    ] {
        assert_eq!(AuthorityType::try_from(tag), Ok(authority));
        assert_eq!(ExtensionType::try_from(tag), Ok(extension));
        assert_eq!(u8::from(authority), tag);
        assert_eq!(u8::from(extension), tag);
    }
    for tag in 5..=u8::MAX {
        assert_eq!(
            AuthorityType::try_from(tag),
            Err(Error::InvalidScriptLocation)
        );
        assert_eq!(
            ExtensionType::try_from(tag),
            Err(Error::InvalidScriptLocation)
        );
    }
}

#[test]
fn xudt_rejects_unsorted_and_duplicate_extensions() {
    let mut unsorted = empty_xudt(0, 0);
    unsorted.extensions = vec![
        extension(ExtensionType::Spawn, 1),
        extension(ExtensionType::DynamicLinking, 2),
    ];
    assert!(matches!(
        unsorted.to_bytes(),
        Err(Error::ExtensionsNotSorted)
    ));

    let mut duplicated = empty_xudt(0, 0);
    duplicated.extensions = vec![
        extension(ExtensionType::DynamicLinking, 1),
        extension(ExtensionType::DynamicLinking, 1),
    ];
    assert!(matches!(
        duplicated.to_bytes(),
        Err(Error::ExtensionsDuplicated)
    ));
}
