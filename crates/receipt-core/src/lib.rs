//! receipt/v1: the record of one agent action.
//!
//! The format is the asset and this crate is one implementation of it. Everything here
//! is derived from the specification in SPEC.md, not the other way round: where the two
//! disagree, the specification is right and this is a bug.
//!
//! Nothing in this crate opens a socket. Verification is offline by construction.

pub mod anchor;
pub mod digest;
pub mod jcs;
pub mod keys;
pub mod receipt;
pub mod verify;

pub use receipt::Receipt;
pub use verify::{verify as verify_receipt, Inputs, Report, State};
