use alloc::vec::Vec;

use crate::molecule::prelude::{Builder, Entity, Reader};

use crate::{error::Error, generated};

use super::config::MAX_ACCESSLIST_ENTRIES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessListRange {
    pub start: [u8; 32],
    pub end: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessListShard {
    pub range: AccessListRange,
    pub entries: Vec<[u8; 32]>,
}

impl AccessListRange {
    pub const FULL: Self = Self {
        start: [0; 32],
        end: [0xff; 32],
    };

    /// Decode just the fixed header, range and vector count. Entries are
    /// checked separately by the lifecycle script or on proof consumption.
    pub fn from_shard_header(header: &[u8; 80], data_len: usize) -> Result<Self, Error> {
        let word = |i: usize| u32::from_le_bytes(header[i..i + 4].try_into().unwrap()) as usize;
        let count = word(76);
        if word(0) != data_len
            || word(4) != 12
            || word(8) != 76
            || count > MAX_ACCESSLIST_ENTRIES
            || data_len != 80 + count * 32
        {
            return Err(Error::Molecule);
        }
        let range = Self {
            start: header[12..44].try_into().unwrap(),
            end: header[44..76].try_into().unwrap(),
        };
        if range.start > range.end {
            return Err(Error::AccessListInvalidRange);
        }
        Ok(range)
    }

    /// A prefix splits at its next bit. For a union of prefixes, split at
    /// the first differing bit and clip both halves to the original bounds.
    pub fn split(self) -> Option<(Self, Self)> {
        if self.start >= self.end {
            return None;
        }
        let i = (0..32).find(|&i| self.start[i] != self.end[i])?;
        let mask = 0x80u8 >> (self.start[i] ^ self.end[i]).leading_zeros();
        let mut cut = self.end;
        cut[i] &= !(mask - 1);
        cut[i + 1..].fill(0);
        let mut left_end = cut;
        left_end[i] -= 1;
        left_end[i + 1..].fill(0xff);
        Some((
            Self {
                start: self.start,
                end: left_end,
            },
            Self {
                start: cut,
                end: self.end,
            },
        ))
    }

    /// Join adjacent closed ranges in transaction order, without wrapping ff..ff.
    pub fn join(self, next: Self) -> Option<Self> {
        if self.start > self.end || next.start > next.end {
            return None;
        }
        let mut successor = self.end;
        let i = successor.iter().rposition(|&b| b != 0xff)?;
        successor[i] += 1;
        successor[i + 1..].fill(0);
        (successor == next.start).then_some(Self {
            start: self.start,
            end: next.end,
        })
    }
}

impl AccessListShard {
    /// Validate a shard without retaining any entries during lifecycle scans.
    pub fn validated_range(data: &[u8]) -> Result<AccessListRange, Error> {
        parse_shard(data).map(|(range, _)| range)
    }

    /// Lossless default split for transaction builders. Authorized edits may
    /// independently change the entries in a replacement.
    pub fn split(mut self) -> Result<(Self, Self), Error> {
        validate_shard(self.range, &self.entries)?;
        let (left, right) = self.range.split().ok_or(Error::AccessListInvalidRange)?;
        let pivot = self.entries.partition_point(|key| *key < right.start);
        let entries = self.entries.split_off(pivot);
        self.range = left;
        Ok((
            self,
            Self {
                range: right,
                entries,
            },
        ))
    }

    pub fn merge(mut self, other: Self) -> Result<Self, Error> {
        validate_shard(self.range, &self.entries)?;
        validate_shard(other.range, &other.entries)?;
        self.range = self
            .range
            .join(other.range)
            .ok_or(Error::AccessListInvalidRange)?;
        if self.entries.len() + other.entries.len() > MAX_ACCESSLIST_ENTRIES {
            return Err(Error::AccessListTooLarge);
        }
        self.entries.extend(other.entries);
        Ok(self)
    }

    pub fn from_slice(data: &[u8]) -> Result<Self, Error> {
        Self::try_from(data)
    }

    pub fn to_molecule(&self) -> Result<generated::metadata::AccessListShard, Error> {
        validate_shard(self.range, &self.entries)?;

        let mut entries = generated::blockchain::Byte32Vec::new_builder();
        for entry in &self.entries {
            entries = entries.push(generated::blockchain::Byte32::from_slice(entry)?);
        }

        Ok(generated::metadata::AccessListShard::new_builder()
            .range(
                generated::metadata::AccessListRange::new_builder()
                    .start(generated::blockchain::Byte32::from_slice(
                        &self.range.start,
                    )?)
                    .end(generated::blockchain::Byte32::from_slice(&self.range.end)?)
                    .build(),
            )
            .entries(entries.build())
            .build())
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        Ok(self.to_molecule()?.as_slice().to_vec())
    }
}

impl TryFrom<&[u8]> for AccessListShard {
    type Error = Error;

    fn try_from(data: &[u8]) -> Result<Self, Self::Error> {
        let (range, entries) = parse_shard(data)?;
        Ok(Self {
            range,
            entries: entries.to_vec(),
        })
    }
}

/// Validated, immutable shard bytes retained for repeated membership queries.
pub struct AccessListProof {
    data: Vec<u8>,
    entries_start: usize,
}

impl AccessListProof {
    pub fn from_bytes(data: Vec<u8>) -> Result<Self, Error> {
        let (_, entries) = parse_shard(&data)?;
        let entries_start = data.len() - core::mem::size_of_val(entries);
        Ok(Self {
            data,
            entries_start,
        })
    }

    pub fn contains(&self, hash: &[u8; 32]) -> bool {
        let (entries, _) = self.data[self.entries_start..].as_chunks::<32>();
        entries.binary_search(hash).is_ok()
    }
}

fn parse_shard(data: &[u8]) -> Result<(AccessListRange, &[[u8; 32]]), Error> {
    let raw = generated::metadata::AccessListShardReader::from_slice(data)?;
    let range = AccessListRange {
        start: raw
            .range()
            .start()
            .as_slice()
            .try_into()
            .map_err(|_| Error::Molecule)?,
        end: raw
            .range()
            .end()
            .as_slice()
            .try_into()
            .map_err(|_| Error::Molecule)?,
    };
    // The verified fixed vector contains one Molecule count followed by Byte32 items.
    let payload = &raw.entries().as_slice()[crate::molecule::NUMBER_SIZE..];
    let (entries, _) = payload.as_chunks::<32>();
    validate_shard(range, entries)?;
    Ok((range, entries))
}

fn validate_shard(range: AccessListRange, entries: &[[u8; 32]]) -> Result<(), Error> {
    if entries.len() > MAX_ACCESSLIST_ENTRIES {
        return Err(Error::AccessListTooLarge);
    }
    if range.start > range.end {
        return Err(Error::AccessListInvalidRange);
    }
    let mut previous = None;
    for entry in entries {
        if entry < &range.start || entry > &range.end {
            return Err(Error::AccessListEntryOutOfRange);
        }
        if let Some(previous_entry) = previous {
            if entry == previous_entry {
                return Err(Error::AccessListEntriesDuplicated);
            }
            if entry < previous_entry {
                return Err(Error::AccessListEntriesNotSorted);
            }
        }
        previous = Some(entry);
    }

    Ok(())
}
