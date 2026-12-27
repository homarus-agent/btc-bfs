//! The parallel brute-force search loop.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use bitcoin::secp256k1::{Secp256k1, SecretKey};
use bitcoin::{Address, Network, PrivateKey, PublicKey};
use rand::rngs::OsRng;
use serde::Serialize;

use crate::error::Result;
use crate::format::{format_duration, format_thousands, format_thousands_f64};

/// Size of the secp256k1 private key space, as an `f64` for the ETA estimate.
pub const SECP256K1_ORDER: f64 = 1.157_920_892_373_162e77;

/// How often a worker flushes its local count into the shared counter.
const REPORT_EVERY: u64 = 2_000;

/// Human readable description attached to every found-key report.
pub const ADDRESS_TYPE: &str = "Legacy P2PKH";

/// A key whose address matched the target set.
#[derive(Debug, Clone, Serialize)]
pub struct FoundKey {
    /// Human readable description of the matched address type.
    pub address_type: &'static str,
    /// Zero based worker id that found the match.
    pub worker: usize,
    /// The raw 32-byte private key, hex encoded.
    pub private_key_hex: String,
    /// The private key in Wallet Import Format.
    pub wif: String,
    /// The target address that matched.
    pub address: String,
}

/// Parameters controlling a search.
#[derive(Debug, Clone)]
pub struct SearchConfig {
    /// Stop after this many seconds; `0` or `None` means no limit.
    pub seconds: Option<f64>,
    /// Number of worker threads.
    pub workers: usize,
    /// Also check the compressed-pubkey address for each key.
    pub both_formats: bool,
}

/// Why a search finished.
#[derive(Debug, Clone)]
pub struct SearchOutcome {
    /// The matching key, if one was found.
    pub found: Option<FoundKey>,
    /// Whether the user interrupted the search with Ctrl+C.
    pub stopped_by_user: bool,
    /// Whether the time limit stopped the search.
    pub time_limit_reached: bool,
}

/// Starts `config.workers` threads and monitors their progress.
///
/// `interrupted` is polled once per second; set it from a signal handler to
/// stop the search cleanly.
pub fn run(
    targets: &HashSet<String>,
    config: &SearchConfig,
    interrupted: &AtomicBool,
) -> Result<SearchOutcome> {
    let workers = config.workers.max(1);
    let stop = AtomicBool::new(false);
    let counter = AtomicU64::new(0);
    let found = Mutex::new(None);
    let mut outcome = SearchOutcome {
        found: None,
        stopped_by_user: false,
        time_limit_reached: false,
    };

    println!("Running with {workers} worker thread(s). Press Ctrl+C to stop.\n");

    let start = Instant::now();
    let mut last_report = start;
    let mut last_count = 0u64;

    thread::scope(|scope| {
        let stop_ref = &stop;
        let counter_ref = &counter;
        let found_ref = &found;

        for worker_id in 0..workers {
            scope.spawn(move || {
                worker(
                    worker_id,
                    targets,
                    config.both_formats,
                    stop_ref,
                    counter_ref,
                    found_ref,
                );
            });
        }

        loop {
            thread::sleep(Duration::from_secs(1));
            let elapsed = start.elapsed().as_secs_f64();

            if let Ok(slot) = found.lock() {
                if let Some(hit) = slot.clone() {
                    outcome.found = Some(hit);
                    break;
                }
            }

            if interrupted.load(Ordering::SeqCst) {
                outcome.stopped_by_user = true;
                println!("\nStopped by user.");
                break;
            }

            if last_report.elapsed() >= Duration::from_secs(5) {
                let current = counter.load(Ordering::Relaxed);
                let report_seconds = last_report.elapsed().as_secs_f64();
                let rate = if report_seconds > 0.0 {
                    (current - last_count) as f64 / report_seconds
                } else {
                    0.0
                };
                last_count = current;
                last_report = Instant::now();

                let eta = if rate > 0.0 {
                    let expected_keys = SECP256K1_ORDER / targets.len().max(1) as f64;
                    format_duration(expected_keys / rate)
                } else {
                    "n/a".to_string()
                };

                println!(
                    "[{elapsed:.0}s] checked ~{} keys | {} keys/sec | expected time to a match: {eta}",
                    format_thousands(current),
                    format_thousands_f64(rate)
                );
            }

            if let Some(limit) = config.seconds {
                if limit != 0.0 && elapsed >= limit {
                    outcome.time_limit_reached = true;
                    println!("\nTime limit reached, stopping.");
                    break;
                }
            }
        }

        stop.store(true, Ordering::SeqCst);
    });

    Ok(outcome)
}

fn worker(
    worker_id: usize,
    targets: &HashSet<String>,
    both_formats: bool,
    stop: &AtomicBool,
    counter: &AtomicU64,
    found: &Mutex<Option<FoundKey>>,
) {
    let secp = Secp256k1::new();
    let mut local_count = 0u64;

    while !stop.load(Ordering::SeqCst) {
        let secret = SecretKey::new(&mut OsRng);

        let uncompressed_address = address_for(&secret, &secp, false);
        let mut hit = targets
            .contains(&uncompressed_address)
            .then_some(uncompressed_address);

        if hit.is_none() && both_formats {
            let compressed_address = address_for(&secret, &secp, true);
            if targets.contains(&compressed_address) {
                hit = Some(compressed_address);
            }
        }

        if let Some(address) = hit {
            let found_key = FoundKey {
                address_type: ADDRESS_TYPE,
                worker: worker_id,
                private_key_hex: hex::encode(secret.secret_bytes()),
                // Always emit the compressed WIF, even when the match came
                // from an uncompressed address.
                wif: compressed_wif(&secret),
                address,
            };

            if let Ok(mut slot) = found.lock() {
                if slot.is_none() {
                    *slot = Some(found_key);
                }
            }
            stop.store(true, Ordering::SeqCst);
            break;
        }

        local_count += 1;
        if local_count.is_multiple_of(REPORT_EVERY) {
            counter.fetch_add(REPORT_EVERY, Ordering::Relaxed);
            local_count = 0;
        }
    }

    if local_count > 0 {
        counter.fetch_add(local_count, Ordering::Relaxed);
    }
}

/// Derives the P2PKH address for `secret`, compressed or uncompressed.
fn address_for(
    secret: &SecretKey,
    secp: &Secp256k1<bitcoin::secp256k1::All>,
    compressed: bool,
) -> String {
    let public_key = if compressed {
        PublicKey::new(secret.public_key(secp))
    } else {
        PublicKey::new_uncompressed(secret.public_key(secp))
    };

    Address::p2pkh(public_key, Network::Bitcoin).to_string()
}

/// Encodes `secret` as a compressed WIF string.
fn compressed_wif(secret: &SecretKey) -> String {
    PrivateKey {
        compressed: true,
        network: Network::Bitcoin.into(),
        inner: *secret,
    }
    .to_wif()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_secret() -> SecretKey {
        SecretKey::new(&mut OsRng)
    }

    #[test]
    fn derives_well_formed_uncompressed_and_compressed_addresses() {
        let secret = test_secret();
        let secp = Secp256k1::new();

        let uncompressed = address_for(&secret, &secp, false);
        let compressed = address_for(&secret, &secp, true);

        for address in [&uncompressed, &compressed] {
            assert!(address.starts_with('1'));
            assert!((26..=35).contains(&address.len()));
            assert!(address
                .chars()
                .all(|character| character.is_ascii_alphanumeric()));
        }
        assert_ne!(uncompressed, compressed);
    }

    #[test]
    fn encodes_a_compressed_wif_that_round_trips() {
        let secret = test_secret();
        let wif = compressed_wif(&secret);

        let decoded = PrivateKey::from_wif(&wif).expect("valid WIF");
        assert!(decoded.compressed);
        assert_eq!(decoded.network, Network::Bitcoin.into());
        assert_eq!(decoded.inner.secret_bytes(), secret.secret_bytes());
    }
}
