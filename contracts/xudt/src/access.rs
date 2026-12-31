use alloc::vec::Vec;

use ckb_std::{
    ckb_constants::Source,
    error::SysError,
    high_level::{load_cell_data, load_cell_lock_hash, load_cell_type_hash},
};

use crate::{config::ACCESS_LIST_CODE_HASH, error::Error, meta};
use standard_udt_script_utils::cells::{bound_type_hash, load_access_list_range};
use standard_udt_types::metadata::{AccessListProof, XudtMeta};

const LOCK_BATCH_SIZE: usize = 64;

#[derive(Clone, Copy)]
struct ShardIndex {
    start: [u8; 32],
    end: [u8; 32],
    dep_index: usize,
}

pub fn validate_if_enabled(meta_type_hash: &[u8; 32], meta_data: &XudtMeta) -> Result<(), Error> {
    if !meta::is_access_enabled(meta_data) {
        return Ok(());
    }

    AccessVerifier::new(meta_type_hash, meta::is_whitelist(meta_data))?.validate()
}

struct AccessVerifier {
    whitelist: bool,
    shard_index: Vec<ShardIndex>,
    locks: Vec<[u8; 32]>,
    cached_shards: [Option<CachedShard>; 2],
}

struct CachedShard {
    dep_index: usize,
    shard: AccessListProof,
}

impl AccessVerifier {
    fn new(meta_type_hash: &[u8; 32], whitelist: bool) -> Result<Self, Error> {
        Ok(Self {
            whitelist,
            shard_index: build_shard_index(meta_type_hash)?,
            locks: Vec::new(),
            cached_shards: [None, None],
        })
    }

    fn validate(&mut self) -> Result<(), Error> {
        for source in [Source::GroupInput, Source::GroupOutput] {
            self.collect_batched_from_source(source)?;
        }

        self.flush_batch()
    }

    fn collect_batched_from_source(&mut self, source: Source) -> Result<(), Error> {
        let mut index = 0;
        loop {
            match load_cell_lock_hash(index, source) {
                Ok(lock_hash) => {
                    self.locks.push(lock_hash);
                    if self.locks.len() == LOCK_BATCH_SIZE {
                        self.flush_batch()?;
                    }
                    index += 1;
                }
                Err(SysError::IndexOutOfBound) => return Ok(()),
                Err(error) => return Err(error.into()),
            }
        }
    }

    fn flush_batch(&mut self) -> Result<(), Error> {
        self.validate_lock_batch()?;
        self.locks.clear();
        Ok(())
    }

    fn validate_lock_batch(&mut self) -> Result<(), Error> {
        if self.locks.is_empty() {
            return Ok(());
        }

        self.locks.sort();
        self.locks.dedup();

        let mut lock_index = 0;
        let mut shard_cursor = 0;

        while lock_index < self.locks.len() {
            let lock_hash = self.locks[lock_index];
            while shard_cursor < self.shard_index.len()
                && self.shard_index[shard_cursor].end < lock_hash
            {
                shard_cursor += 1;
            }

            if shard_cursor >= self.shard_index.len()
                || lock_hash < self.shard_index[shard_cursor].start
            {
                return if self.whitelist {
                    Err(Error::AccessDenied)
                } else {
                    Err(Error::InvalidShardData)
                };
            }

            let current = self.shard_index[shard_cursor];
            while lock_index < self.locks.len()
                && shard_covers_index(&current, &self.locks[lock_index])
            {
                let lock_hash = self.locks[lock_index];
                let member = self.shard_contains(current.dep_index, &lock_hash)?;
                if self.whitelist != member {
                    return Err(Error::AccessDenied);
                }
                lock_index += 1;
            }
        }

        Ok(())
    }

    fn shard_contains(&mut self, dep_index: usize, lock_hash: &[u8; 32]) -> Result<bool, Error> {
        if let Some(hit) = self.cached_shards.iter().position(|slot| {
            slot.as_ref()
                .is_some_and(|cached| cached.dep_index == dep_index)
        }) {
            self.cached_shards.swap(0, hit);
        } else {
            let data = load_cell_data(dep_index, Source::CellDep)?;
            let shard = AccessListProof::from_bytes(data).map_err(|_| Error::InvalidShardData)?;
            self.cached_shards[1] = self.cached_shards[0].take();
            self.cached_shards[0] = Some(CachedShard { dep_index, shard });
        }
        let cached = self.cached_shards[0]
            .as_ref()
            .ok_or(Error::InvalidShardData)?;
        Ok(cached.shard.contains(lock_hash))
    }
}

fn shard_covers_index(shard: &ShardIndex, lock_hash: &[u8; 32]) -> bool {
    shard.start <= *lock_hash && *lock_hash <= shard.end
}

fn build_shard_index(meta_type_hash: &[u8; 32]) -> Result<Vec<ShardIndex>, Error> {
    let mut indexes = Vec::new();
    let mut previous_end = None;
    let expected_type_hash = bound_type_hash(meta_type_hash, &ACCESS_LIST_CODE_HASH);
    let mut index = 0;

    loop {
        match load_cell_type_hash(index, Source::CellDep) {
            Ok(Some(type_hash)) if type_hash == expected_type_hash => {
                let range = load_access_list_range(index, Source::CellDep)?
                    .ok_or(Error::InvalidShardData)?;
                let (start, end) = (range.start, range.end);
                if let Some(previous) = previous_end
                    && start <= previous
                {
                    return Err(Error::InvalidShardData);
                }
                previous_end = Some(end);
                indexes.push(ShardIndex {
                    start,
                    end,
                    dep_index: index,
                });
                index += 1;
            }
            Ok(_) => index += 1,
            Err(SysError::IndexOutOfBound) => return Ok(indexes),
            Err(error) => return Err(error.into()),
        }
    }
}
