use crate::{
    error::Error,
    metadata::{AccessListProof, AccessListRange, AccessListShard, MAX_ACCESSLIST_ENTRIES},
};
use alloc::{vec, vec::Vec};

#[test]
fn cached_proof_validates_before_searching_the_original_buffer() {
    let entries = (0..MAX_ACCESSLIST_ENTRIES)
        .map(|n| {
            let mut hash = [0; 32];
            hash[..4].copy_from_slice(&(n as u32).to_be_bytes());
            hash
        })
        .collect();
    let shard = AccessListShard {
        range: AccessListRange::FULL,
        entries,
    };
    let bytes = shard.to_bytes().unwrap();
    let mut bad = bytes.clone();
    let end = bad.len();
    bad.copy_within(end - 64..end - 32, end - 32);
    assert!(matches!(
        AccessListProof::from_bytes(bad),
        Err(Error::AccessListEntriesDuplicated)
    ));
    assert!(AccessListProof::from_bytes(bytes[1..].to_vec()).is_err());
    let proof = AccessListProof::from_bytes(bytes).unwrap();
    for i in [0, MAX_ACCESSLIST_ENTRIES / 2, MAX_ACCESSLIST_ENTRIES - 1] {
        assert!(proof.contains(&shard.entries[i]));
    }
    assert!(!proof.contains(&[255; 32]));
    let empty = AccessListShard {
        range: AccessListRange::FULL,
        entries: vec![],
    };
    assert!(!AccessListProof::from_bytes(empty.to_bytes().unwrap())
        .unwrap()
        .contains(&[0; 32]));
}

#[test]
fn access_list_rejects_too_many_entries() {
    let shard = AccessListShard {
        range: AccessListRange::FULL,
        entries: vec![[0u8; 32]; MAX_ACCESSLIST_ENTRIES + 1],
    };

    assert!(matches!(shard.to_bytes(), Err(Error::AccessListTooLarge)));
}

#[test]
fn access_list_rejects_invalid_ranges_and_entries() {
    let invalid_range = AccessListShard {
        range: AccessListRange {
            start: [0x20; 32],
            end: [0x10; 32],
        },
        entries: Vec::new(),
    };
    assert!(matches!(
        invalid_range.to_bytes(),
        Err(Error::AccessListInvalidRange)
    ));

    let out_of_range = AccessListShard {
        range: AccessListRange {
            start: [0u8; 32],
            end: {
                let mut end = [0xffu8; 32];
                end[0] = 0x0f;
                end
            },
        },
        entries: vec![{
            let mut entry = [0u8; 32];
            entry[0] = 0x10;
            entry
        }],
    };
    assert!(matches!(
        out_of_range.to_bytes(),
        Err(Error::AccessListEntryOutOfRange)
    ));

    let unsorted = AccessListShard {
        range: AccessListRange::FULL,
        entries: vec![[2u8; 32], [1u8; 32]],
    };
    assert!(matches!(
        unsorted.to_bytes(),
        Err(Error::AccessListEntriesNotSorted)
    ));

    let duplicated = AccessListShard {
        range: AccessListRange::FULL,
        entries: vec![[1u8; 32], [1u8; 32]],
    };
    assert!(matches!(
        duplicated.to_bytes(),
        Err(Error::AccessListEntriesDuplicated)
    ));
}

#[test]
fn prefix_split_all_depths_carry_and_singletons() {
    let mut low = AccessListRange::FULL;
    let mut high = low;
    for depth in 1..=256 {
        let (l, r) = low.split().unwrap();
        assert_eq!(l.join(r), Some(low));
        assert_eq!(r.join(l), None);
        let mut bit = [0; 32];
        bit[(depth - 1) / 8] = 0x80 >> ((depth - 1) % 8);
        assert_eq!(r.start, bit);
        low = l;
        high = high.split().unwrap().1;
    }
    for range in [low, high] {
        assert_eq!(range.start, range.end);
        assert_eq!(range.split(), None);
        let shard = AccessListShard {
            range,
            entries: vec![range.start],
        };
        assert_eq!(
            AccessListShard::from_slice(&shard.to_bytes().unwrap()).unwrap(),
            shard
        );
    }
    assert_eq!(high.join(low), None);
    assert_eq!(
        AccessListRange {
            start: high.start,
            end: low.end
        }
        .split(),
        None
    );
}

#[test]
fn lossless_cross_byte_split_and_legacy_union() {
    let mut end = [255; 32];
    end[0] = 0x2f;
    let legacy = AccessListRange {
        start: [0; 32],
        end,
    };
    let (a, b) = legacy.split().unwrap();
    assert_eq!(b.start[0], 0x20);
    assert_eq!(a.join(b), Some(legacy));
    let mut range = AccessListRange::FULL;
    for _ in 0..8 {
        range = range.split().unwrap().0;
    }
    let (left, right) = range.split().unwrap();
    assert_eq!(left.end[..2], [0, 0x7f]);
    assert_eq!(right.start[..2], [0, 0x80]);
    let shard = AccessListShard {
        range,
        entries: vec![range.start, left.end, right.start, range.end],
    };
    let (l, r) = shard.clone().split().unwrap();
    assert_eq!(l.entries, shard.entries[..2]);
    assert_eq!(r.entries, shard.entries[2..]);
    assert_eq!(
        r.clone().merge(l.clone()),
        Err(Error::AccessListInvalidRange)
    );
    assert_eq!(l.merge(r).unwrap(), shard);
}

#[test]
fn merge_cannot_exceed_entry_budget() {
    let (left, right) = AccessListRange::FULL.split().unwrap();
    let entries = (0..4096u16)
        .map(|i| {
            let mut key = [0; 32];
            key[30..].copy_from_slice(&i.to_be_bytes());
            key
        })
        .collect();
    let l = AccessListShard {
        range: left,
        entries,
    };
    let r = AccessListShard {
        range: right,
        entries: vec![right.start],
    };
    assert_eq!(l.merge(r), Err(Error::AccessListTooLarge));
}

#[test]
fn proof_header_requires_exact_offsets_count_length_and_order() {
    let bytes = AccessListShard {
        range: AccessListRange::FULL,
        entries: vec![[1; 32]],
    }
    .to_bytes()
    .unwrap();
    let header: [u8; 80] = bytes[..80].try_into().unwrap();
    assert_eq!(
        AccessListRange::from_shard_header(&header, bytes.len()),
        Ok(AccessListRange::FULL)
    );
    for i in [0, 4, 8, 76] {
        let mut bad = header;
        bad[i] += 1;
        assert!(AccessListRange::from_shard_header(&bad, bytes.len()).is_err());
    }
    let mut bad = header;
    bad[12] = 1;
    bad[44] = 0;
    assert_eq!(
        AccessListRange::from_shard_header(&bad, bytes.len()),
        Err(Error::AccessListInvalidRange)
    );
}
