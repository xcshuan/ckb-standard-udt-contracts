use alloc::vec::Vec;

use ckb_std::{
    ckb_constants::Source,
    error::SysError,
    high_level::{load_cell_data, load_cell_type_hash},
};

/// Locate one Meta in a single source without changing the caller's error codes.
pub fn load_unique_meta<E>(
    meta_type_hash: &[u8; 32],
    source: Source,
    duplicate: E,
    syscall: fn(SysError) -> E,
) -> Result<Option<Vec<u8>>, E> {
    let mut found = None;
    for index in 0.. {
        match load_cell_type_hash(index, source) {
            Ok(Some(hash)) if &hash == meta_type_hash => {
                if found.is_some() {
                    return Err(duplicate);
                }
                found = Some(load_cell_data(index, source).map_err(syscall)?);
            }
            Ok(_) => {}
            Err(SysError::IndexOutOfBound) => break,
            Err(error) => return Err(syscall(error)),
        }
    }
    Ok(found)
}

pub struct CurrentMeta<T> {
    pub meta: T,
    pub source: Source,
}

/// Token operations use the consumed state, or a read-only dependency when
/// there is no matching input. Never fall back after a malformed input.
pub fn find_current_meta<T, E>(
    mut find: impl FnMut(Source) -> Result<Option<T>, E>,
) -> Result<Option<CurrentMeta<T>>, E> {
    for source in [Source::Input, Source::CellDep] {
        if let Some(meta) = find(source)? {
            return Ok(Some(CurrentMeta { meta, source }));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_meta_never_falls_back_on_input_errors() {
        for result in [
            Ok(Some(1)),
            Err(SysError::Encoding),
            Err(SysError::ItemMissing),
        ] {
            let current = find_current_meta(|source| {
                assert!(source == Source::Input);
                result
            });
            assert_eq!(current.map(|found| found.map(|cell| cell.meta)), result);
        }
        let dep =
            find_current_meta(|source| Ok::<_, SysError>((source == Source::CellDep).then_some(2)))
                .unwrap()
                .unwrap();
        assert!(dep.source == Source::CellDep);
        assert_eq!(dep.meta, 2);
    }
}
