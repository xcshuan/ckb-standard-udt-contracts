use super::*;
use crate::molecule::prelude::{Builder, Entity};
use crate::{error::Error, generated};
use alloc::{vec, vec::Vec};

mod access_list;
mod scripts;

fn empty_sudt(config_flags: u8, current_supply: u128) -> SudtMeta {
    SudtMeta {
        config_flags,
        current_supply,
        max_supply: None,
        admin_authority: None,
        decimals: 8,
        name: Vec::new(),
        symbol: Vec::new(),
        uri: Vec::new(),
        extra_data: Vec::new(),
        mint_authority: None,
        metadata_authority: None,
    }
}

fn empty_xudt(config_flags: u8, current_supply: u128) -> XudtMeta {
    XudtMeta {
        config_flags,
        current_supply,
        max_supply: None,
        admin_authority: None,
        decimals: 8,
        name: Vec::new(),
        symbol: Vec::new(),
        uri: Vec::new(),
        extra_data: Vec::new(),
        mint_authority: None,
        metadata_authority: None,
        access_authority: None,
        extensions: Vec::new(),
    }
}

fn append_empty_table_field(raw: &[u8]) -> Vec<u8> {
    let old_total = u32::from_le_bytes(raw[0..4].try_into().expect("total size")) as usize;
    let field_count =
        (u32::from_le_bytes(raw[4..8].try_into().expect("first offset")) as usize / 4) - 1;
    let new_total = old_total + 4;

    let mut extended = Vec::with_capacity(new_total);
    extended.extend_from_slice(&(new_total as u32).to_le_bytes());
    for index in 0..field_count {
        let start = 4 + index * 4;
        let offset = u32::from_le_bytes(raw[start..start + 4].try_into().expect("offset"));
        extended.extend_from_slice(&(offset + 4).to_le_bytes());
    }
    extended.extend_from_slice(&(new_total as u32).to_le_bytes());
    extended.extend_from_slice(&raw[4 + field_count * 4..]);
    extended
}

#[test]
fn sudt_rejects_xudt_config_bits() {
    let meta = empty_sudt(CONFIG_ACCESS_ENABLED, 0);

    assert!(matches!(meta.to_bytes(), Err(Error::InvalidConfigFlags)));
    assert!(matches!(
        validate_sudt_config(CONFIG_ACCESS_ENABLED, 0),
        Err(Error::InvalidConfigFlags)
    ));
}

#[test]
fn sudt_rejects_paused_config_bit() {
    let meta = empty_sudt(CONFIG_PAUSED, 0);

    assert!(matches!(meta.to_bytes(), Err(Error::InvalidConfigFlags)));
    assert!(matches!(
        validate_sudt_config(CONFIG_PAUSED, 0),
        Err(Error::InvalidConfigFlags)
    ));
}

#[test]
fn untracked_requires_zero_supply() {
    let meta = empty_sudt(0, 1);

    assert!(!is_supply_tracked(meta.config_flags));
    assert!(matches!(meta.to_bytes(), Err(Error::InvalidSupply)));
}

#[test]
fn xudt_rejects_access_mode_when_access_disabled() {
    let meta = empty_xudt(CONFIG_ACCESS_WHITELIST, 0);

    assert!(matches!(meta.to_bytes(), Err(Error::InvalidConfigFlags)));
    assert!(matches!(
        validate_xudt_config(CONFIG_ACCESS_WHITELIST, 0),
        Err(Error::InvalidConfigFlags)
    ));
}

#[test]
fn metadata_round_trips_and_uses_strict_decoding() {
    let mut sudt = empty_sudt(CONFIG_SUPPLY_TRACKED, 42);
    sudt.name = b"Example".to_vec();
    sudt.symbol = b"EX".to_vec();

    let encoded = sudt.to_bytes().expect("encode sudt");
    assert_eq!(SudtMeta::from_slice(&encoded).expect("decode sudt"), sudt);
    assert!(matches!(
        SudtMeta::from_slice(&append_empty_table_field(&encoded)),
        Err(Error::Molecule)
    ));

    let xudt = empty_xudt(CONFIG_ACCESS_ENABLED, 0);
    let encoded = xudt.to_bytes().expect("encode xudt");
    assert_eq!(XudtMeta::from_slice(&encoded).expect("decode xudt"), xudt);
    assert!(matches!(
        XudtMeta::from_slice(&append_empty_table_field(&encoded)),
        Err(Error::Molecule)
    ));

    let shard = AccessListShard {
        range: AccessListRange {
            start: [0u8; 32],
            end: [0xffu8; 32],
        },
        entries: vec![[1u8; 32]],
    };
    let encoded = shard.to_bytes().expect("encode shard");
    assert_eq!(
        AccessListShard::from_slice(&encoded).expect("decode shard"),
        shard
    );
    assert!(matches!(
        AccessListShard::from_slice(&append_empty_table_field(&encoded)),
        Err(Error::Molecule)
    ));
}

#[test]
fn metadata_rejects_byte_fields_over_limit() {
    let mut sudt = empty_sudt(0, 0);
    sudt.name = vec![0; MAX_METADATA_NAME_BYTES + 1];

    assert!(matches!(sudt.to_bytes(), Err(Error::MetadataTooLarge)));

    let raw = generated::metadata::SudtMeta::new_builder()
        .name(sudt.name.iter().copied().collect())
        .build();

    assert!(matches!(
        SudtMeta::from_slice(raw.as_slice()),
        Err(Error::MetadataTooLarge)
    ));
}

#[test]
fn old_deployment_tables_are_not_uncapped_new_metadata() {
    // Fixed default tables from d6e6da01, before Uint128Opt existed.
    let sudt = [
        74, 0, 0, 0, 40, 0, 0, 0, 41, 0, 0, 0, 57, 0, 0, 0, 58, 0, 0, 0, 62, 0, 0, 0, 66, 0, 0, 0,
        70, 0, 0, 0, 74, 0, 0, 0, 74, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    let xudt = [
        86, 0, 0, 0, 48, 0, 0, 0, 49, 0, 0, 0, 65, 0, 0, 0, 66, 0, 0, 0, 70, 0, 0, 0, 74, 0, 0, 0,
        78, 0, 0, 0, 82, 0, 0, 0, 82, 0, 0, 0, 82, 0, 0, 0, 82, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0,
    ];
    assert_eq!(SudtMeta::from_slice(&sudt), Err(Error::Molecule));
    assert_eq!(XudtMeta::from_slice(&xudt), Err(Error::Molecule));
}

#[test]
fn max_supply_roundtrips_and_validates_both_tables() {
    for limit in [None, Some(0), Some(100), Some(u128::MAX)] {
        let mut s = empty_sudt(CONFIG_SUPPLY_TRACKED, limit.unwrap_or_default());
        let mut x = empty_xudt(CONFIG_SUPPLY_TRACKED, limit.unwrap_or_default());
        s.max_supply = limit;
        x.max_supply = limit;
        let sb = s.to_bytes().unwrap();
        let xb = x.to_bytes().unwrap();
        assert_eq!(SudtMeta::from_slice(&sb).unwrap(), s);
        assert_eq!(XudtMeta::from_slice(&xb).unwrap(), x);
        assert_eq!(sb.len(), if limit.is_some() { 98 } else { 82 });
        assert_eq!(xb.len(), if limit.is_some() { 110 } else { 94 });
    }
    let mut s = empty_sudt(0, 0);
    let mut x = empty_xudt(0, 0);
    s.max_supply = Some(0);
    x.max_supply = Some(0);
    assert_eq!(s.to_bytes(), Err(Error::MaxSupplyRequiresTracking));
    assert_eq!(x.to_bytes(), Err(Error::MaxSupplyRequiresTracking));
    s.config_flags = CONFIG_SUPPLY_TRACKED;
    x.config_flags = CONFIG_SUPPLY_TRACKED;
    s.current_supply = 1;
    x.current_supply = 1;
    assert_eq!(s.to_bytes(), Err(Error::MaxSupplyExceeded));
    assert_eq!(x.to_bytes(), Err(Error::MaxSupplyExceeded));
}

#[test]
fn reject_pre_admin_layouts() {
    // Default encodings from the cap-only schema (600ab5c).
    assert!(SudtMeta::from_slice(&[
        78, 0, 0, 0, 44, 0, 0, 0, 45, 0, 0, 0, 61, 0, 0, 0, 62, 0, 0, 0, 66, 0, 0, 0, 70, 0, 0, 0,
        74, 0, 0, 0, 78, 0, 0, 0, 78, 0, 0, 0, 78, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ])
    .is_err());
    assert!(XudtMeta::from_slice(&[
        90, 0, 0, 0, 52, 0, 0, 0, 53, 0, 0, 0, 69, 0, 0, 0, 70, 0, 0, 0, 74, 0, 0, 0, 78, 0, 0, 0,
        82, 0, 0, 0, 86, 0, 0, 0, 86, 0, 0, 0, 86, 0, 0, 0, 86, 0, 0, 0, 90, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        4, 0, 0, 0,
    ])
    .is_err());
}

#[test]
fn metadata_wire_order_groups_supply_roles_and_display_fields() {
    fn field(data: &[u8], index: usize) -> &[u8] {
        let offset =
            |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
        let end = if (index + 2) * 4 == offset(1) {
            data.len()
        } else {
            offset(index + 2)
        };
        &data[offset(index + 1)..end]
    }
    let role = |tag| {
        Some(Authority {
            authority_type: AuthorityType::InputLock,
            script_hash: [tag; 32],
            script: None,
        })
    };
    let mut s = empty_sudt(CONFIG_SUPPLY_TRACKED, 77);
    let mut x = empty_xudt(CONFIG_SUPPLY_TRACKED, 77);
    s.max_supply = Some(100);
    s.admin_authority = role(1);
    s.mint_authority = role(2);
    s.metadata_authority = role(3);
    s.name = vec![5];
    s.symbol = vec![6];
    s.uri = vec![7];
    s.extra_data = vec![8];
    x.max_supply = s.max_supply;
    x.admin_authority = s.admin_authority.clone();
    x.mint_authority = s.mint_authority.clone();
    x.metadata_authority = s.metadata_authority.clone();
    x.access_authority = role(4);
    x.name = s.name.clone();
    x.symbol = s.symbol.clone();
    x.uri = s.uri.clone();
    x.extra_data = s.extra_data.clone();
    let sb = s.to_bytes().unwrap();
    let xb = x.to_bytes().unwrap();
    assert_eq!(SudtMeta::from_slice(&sb).unwrap(), s);
    assert_eq!(XudtMeta::from_slice(&xb).unwrap(), x);
    for (bytes, display) in [(&sb, 7), (&xb, 9)] {
        assert_eq!(field(bytes, 0), &[CONFIG_SUPPLY_TRACKED]);
        assert_eq!(field(bytes, 1), &[8]);
        assert_eq!(field(bytes, 2), &77u128.to_le_bytes());
        assert_eq!(field(bytes, 3), &100u128.to_le_bytes());
        for i in 0..3 {
            assert_eq!(field(field(bytes, 4 + i), 1), &[1 + i as u8; 32]);
        }
        for i in 0..4 {
            assert_eq!(field(bytes, display + i), &[1, 0, 0, 0, 5 + i as u8]);
        }
    }
    assert_eq!(field(field(&xb, 7), 1), &[4; 32]);
    assert_eq!(field(&xb, 8), &4u32.to_le_bytes());
}

#[test]
fn access_modes_ignore_pause_and_tracking_and_reject_whitelist_alone() {
    use AccessMode::*;
    for flags in 0..=XUDT_ALLOWED_CONFIG_MASK {
        let expected = match flags & (CONFIG_ACCESS_ENABLED | CONFIG_ACCESS_WHITELIST) {
            0 => Ok(Disabled),
            CONFIG_ACCESS_ENABLED => Ok(Blacklist),
            CONFIG_ACCESS_WHITELIST => Err(Error::InvalidConfigFlags),
            _ => Ok(Whitelist),
        };
        let meta = empty_xudt(flags, 0);
        assert_eq!(meta.access_mode(), expected);
        assert_eq!(meta.to_bytes().is_ok(), expected.is_ok());
        assert_eq!(meta.is_paused(), flags & CONFIG_PAUSED != 0);
        assert_eq!(meta.is_supply_tracked(), flags & CONFIG_SUPPLY_TRACKED != 0);
    }
}
