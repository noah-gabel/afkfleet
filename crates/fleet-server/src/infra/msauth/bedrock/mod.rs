//! A Bedrock account's sign-in (Plan.md P18.54; ADR-0067): the adapter of
//! [`bedrock_auth`](crate::ports::bedrock_auth).
//!
//! Its private modules:
//! - `keys`: the device's and a connection's key pairs.

mod keys;

pub use self::keys::BedrockKeySource;
