#![cfg_attr(not(feature = "library"), no_std)]
extern crate alloc;

#[cfg(feature = "library")]
mod entry;
#[cfg(feature = "library")]
mod error;
#[cfg(feature = "library")]
mod shards;

#[cfg(feature = "library")]
pub fn program_entry() -> i8 {
    match entry::main() {
        Ok(()) => 0,
        Err(error) => error.into(),
    }
}
