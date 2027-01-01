use crate::{config::ACCESS_LIST_CODE_HASH, error::Error};
use alloc::vec::Vec;
use ckb_std::{
    ckb_constants::Source,
    error::SysError,
    high_level::{load_cell_data, load_cell_lock_hash, load_cell_type_hash},
};
use standard_udt_script_utils::cells::{bound_type_hash, load_access_list_range};
use standard_udt_types::metadata::{AccessListProof, AccessListRange, AccessMode, XudtMeta};

const LOCK_BATCH_SIZE: usize = 64;

pub fn validate_if_enabled(meta_type_hash: &[u8; 32], meta: &XudtMeta) -> Result<(), Error> {
    let mode = meta.access_mode()?;
    if mode == AccessMode::Disabled {
        return Ok(());
    }

    let mut verifier = AccessVerifier {
        whitelist: mode == AccessMode::Whitelist,
        shards: build_shard_index(meta_type_hash)?,
        cached_shards: [None, None],
    };
    let mut locks = Vec::new();
    for source in [Source::GroupInput, Source::GroupOutput] {
        for index in 0.. {
            let lock = match load_cell_lock_hash(index, source) {
                Ok(hash) => hash,
                Err(SysError::IndexOutOfBound) => break,
                Err(error) => return Err(error.into()),
            };
            locks.push(lock);
            if locks.len() == LOCK_BATCH_SIZE {
                verifier.validate_batch(&mut locks)?;
                locks.clear();
            }
        }
    }
    verifier.validate_batch(&mut locks)
}

struct ShardIndex {
    range: AccessListRange,
    dep_index: usize,
}

fn build_shard_index(meta_type_hash: &[u8; 32]) -> Result<Vec<ShardIndex>, Error> {
    let expected_type_hash = bound_type_hash(meta_type_hash, &ACCESS_LIST_CODE_HASH);
    let mut shards: Vec<ShardIndex> = Vec::new();
    for dep_index in 0.. {
        match load_cell_type_hash(dep_index, Source::CellDep) {
            Ok(Some(hash)) if hash == expected_type_hash => {}
            Ok(_) => continue,
            Err(SysError::IndexOutOfBound) => break,
            Err(error) => return Err(error.into()),
        }
        let range =
            load_access_list_range(dep_index, Source::CellDep)?.ok_or(Error::InvalidShardData)?;
        // Proofs may skip unused ranges, but must be ordered and disjoint.
        if let Some(previous) = shards.last()
            && range.start <= previous.range.end
        {
            return Err(Error::InvalidShardData);
        }
        shards.push(ShardIndex { range, dep_index });
    }
    Ok(shards)
}

struct AccessVerifier {
    whitelist: bool,
    shards: Vec<ShardIndex>,
    cached_shards: [Option<CachedShard>; 2],
}

struct CachedShard {
    dep_index: usize,
    proof: AccessListProof,
}

impl AccessVerifier {
    fn validate_batch(&mut self, locks: &mut Vec<[u8; 32]>) -> Result<(), Error> {
        locks.sort();
        locks.dedup();

        // Both sequences are ordered. Restart the shard scan for each new batch.
        let mut cursor = 0;
        for lock in locks.iter() {
            while cursor < self.shards.len() && self.shards[cursor].range.end < *lock {
                cursor += 1;
            }
            if cursor == self.shards.len() || *lock < self.shards[cursor].range.start {
                // A blacklist needs a covering proof even for a non-member.
                return if self.whitelist {
                    Err(Error::AccessDenied)
                } else {
                    Err(Error::InvalidShardData)
                };
            }

            let member = self.shard_contains(self.shards[cursor].dep_index, lock)?;
            if self.whitelist != member {
                return Err(Error::AccessDenied);
            }
        }
        Ok(())
    }

    fn shard_contains(&mut self, dep_index: usize, lock: &[u8; 32]) -> Result<bool, Error> {
        // Keep the most recently used proof in slot zero across batch boundaries.
        for slot in 0..self.cached_shards.len() {
            if let Some(cached) = &self.cached_shards[slot]
                && cached.dep_index == dep_index
            {
                let member = cached.proof.contains(lock);
                self.cached_shards.swap(0, slot);
                return Ok(member);
            }
        }

        let data = load_cell_data(dep_index, Source::CellDep)?;
        let proof = AccessListProof::from_bytes(data).map_err(|_| Error::InvalidShardData)?;
        let member = proof.contains(lock);
        self.cached_shards[1] = self.cached_shards[0].take();
        self.cached_shards[0] = Some(CachedShard { dep_index, proof });
        Ok(member)
    }
}
