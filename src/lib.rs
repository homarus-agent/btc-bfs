//! Educational brute-force Bitcoin private key search.
//!
//! Randomly generates Bitcoin private keys, derives their legacy (P2PKH)
//! addresses, and checks them against a target list. It reports throughput and
//! a realistic estimate of time-to-exhaustion, so you can see how astronomically
//! large the keyspace is.
//!
//! This will not meaningfully increase your odds of finding a match. The
//! private key space is 2^256; even at billions of guesses per second, the
//! expected time to find one specific key exceeds the age of the universe by
//! many, many orders of magnitude. This is for learning, not for wallet
//! recovery.

pub mod error;
pub mod format;
pub mod search;
pub mod targets;

pub use error::{Result, SearchError};
pub use search::{run, FoundKey, SearchConfig, SearchOutcome, SECP256K1_ORDER};
pub use targets::{load_targets, load_targets_from_path};
