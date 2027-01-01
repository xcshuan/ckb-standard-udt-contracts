use ckb_std::error::SysError;
use standard_udt_script_utils::{error::ScriptError, meta::MetaError};
use standard_udt_types::error::Error as TypesError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i8)]
pub enum Error {
    SysIndexOutOfBound = 1,
    SysItemMissing = 2,
    SysLengthNotEnough = 3,
    SysEncoding = 4,
    SysWaitFailure = 5,
    SysInvalidFd = 6,
    SysOtherEndClosed = 7,
    SysMaxVmsSpawned = 8,
    SysMaxFdsCreated = 9,
    SysTypeIdError = 10,
    SyscallUnknown = 11,
    InvalidArgs = 20,
    DuplicateMetaCell = 21,
    InvalidMetaData = 30,
    InvalidSupply = 31,
    ImmutableSupplyMode = 32,
    MaxSupplyRequiresTracking = 34,
    MaxSupplyExceeded = 35,
    ImmutableMaxSupply = 36,
    ImmutableDecimals = 37,
    AuthorityMissing = 50,
    AuthorityFailed = 51,
    AccessListRequired = 60,
    AccessModeTokenCells = 61,
}

impl From<Error> for i8 {
    fn from(error: Error) -> Self {
        error as i8
    }
}

impl From<SysError> for Error {
    fn from(error: SysError) -> Self {
        match error {
            SysError::IndexOutOfBound => Self::SysIndexOutOfBound,
            SysError::ItemMissing => Self::SysItemMissing,
            SysError::LengthNotEnough(_) => Self::SysLengthNotEnough,
            SysError::Encoding => Self::SysEncoding,
            SysError::WaitFailure => Self::SysWaitFailure,
            SysError::InvalidFd => Self::SysInvalidFd,
            SysError::OtherEndClosed => Self::SysOtherEndClosed,
            SysError::MaxVmsSpawned => Self::SysMaxVmsSpawned,
            SysError::MaxFdsCreated => Self::SysMaxFdsCreated,
            SysError::TypeIDError => Self::SysTypeIdError,
            SysError::Unknown(_) => Self::SyscallUnknown,
        }
    }
}

impl From<MetaError> for Error {
    fn from(error: MetaError) -> Self {
        match error {
            MetaError::Syscall(error) => error.into(),
            MetaError::Decode(error) => error.into(),
            MetaError::InvalidArgs => Self::InvalidArgs,
            MetaError::Duplicate => Self::DuplicateMetaCell,
        }
    }
}

impl From<TypesError> for Error {
    fn from(error: TypesError) -> Self {
        match error {
            TypesError::MaxSupplyRequiresTracking => Self::MaxSupplyRequiresTracking,
            TypesError::MaxSupplyExceeded => Self::MaxSupplyExceeded,
            TypesError::InvalidSupply => Self::InvalidSupply,
            _ => Self::InvalidMetaData,
        }
    }
}

impl From<ScriptError> for Error {
    fn from(error: ScriptError) -> Self {
        match error {
            ScriptError::AuthorityMissing => Self::AuthorityMissing,
            ScriptError::AuthorityFailed => Self::AuthorityFailed,
            ScriptError::InvalidAuthority => Self::InvalidMetaData,
            ScriptError::AmountEncoding
            | ScriptError::AmountOverflow
            | ScriptError::SupplyOverflow
            | ScriptError::SupplyUnderflow => Self::InvalidSupply,
            ScriptError::SyscallUnknown => Self::SyscallUnknown,
        }
    }
}

#[test]
fn syscall_exit_codes_match_the_contract_abi() {
    for (error, code) in [
        (SysError::IndexOutOfBound, 1),
        (SysError::ItemMissing, 2),
        (SysError::LengthNotEnough(32), 3),
        (SysError::Encoding, 4),
        (SysError::WaitFailure, 5),
        (SysError::InvalidFd, 6),
        (SysError::OtherEndClosed, 7),
        (SysError::MaxVmsSpawned, 8),
        (SysError::MaxFdsCreated, 9),
        (SysError::TypeIDError, 10),
        (SysError::Unknown(0), 11),
    ] {
        assert_eq!(i8::from(Error::from(error)), code);
    }
}
