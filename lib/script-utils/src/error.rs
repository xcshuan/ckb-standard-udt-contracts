#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptError {
    SyscallUnknown,
    AmountEncoding,
    AmountOverflow,
    SupplyOverflow,
    SupplyUnderflow,
    AuthorityMissing,
    AuthorityFailed,
    InvalidAuthority,
}
