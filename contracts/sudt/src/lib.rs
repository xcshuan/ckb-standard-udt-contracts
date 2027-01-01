#![cfg_attr(not(feature = "library"), no_std)]

#[cfg(feature = "library")]
pub mod entry;
#[cfg(feature = "library")]
pub mod error;

#[cfg(feature = "library")]
pub fn program_entry() -> i8 {
    match entry::main() {
        Ok(()) => 0,
        Err(error) => error.into(),
    }
}
