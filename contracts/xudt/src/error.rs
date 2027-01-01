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
    SyscallUnknown = 10,
    InvalidArgs = 20,
    AmountEncoding = 30,
    AmountOverflow = 31,
    MaxSupplyRequiresTracking = 34,
    MaxSupplyExceeded = 35,
    InvalidMetaData = 40,
    MetaMissing = 41,
    MetaNotUnique = 42,
    MetaInputMissing = 43,
    MetaStateMismatch = 45,
    AuthorityMissing = 50,
    AuthorityFailed = 51,
    InvalidShardData = 60,
    AccessDenied = 61,
    ExtensionFailed = 70,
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
            _ => Self::SyscallUnknown,
        }
    }
}

impl From<MetaError> for Error {
    fn from(error: MetaError) -> Self {
        match error {
            MetaError::Syscall(error) => error.into(),
            MetaError::Decode(error) => error.into(),
            MetaError::InvalidArgs => Self::InvalidArgs,
            MetaError::Duplicate => Self::MetaNotUnique,
        }
    }
}

impl From<TypesError> for Error {
    fn from(error: TypesError) -> Self {
        match error {
            TypesError::MaxSupplyRequiresTracking => Self::MaxSupplyRequiresTracking,
            TypesError::MaxSupplyExceeded => Self::MaxSupplyExceeded,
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
            ScriptError::AmountEncoding => Self::AmountEncoding,
            ScriptError::AmountOverflow => Self::AmountOverflow,
            _ => Self::SyscallUnknown,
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
        (SysError::Unknown(0), 10),
    ] {
        assert_eq!(i8::from(Error::from(error)), code);
    }
}
