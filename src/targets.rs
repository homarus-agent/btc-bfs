//! Loading target addresses from a CSV file.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::error::{Result, SearchError};

/// Loads the `address` column of a CSV into a set, skipping blanks and
/// `"UNKNOWN"` entries.
///
/// # Errors
/// Returns [`SearchError::Usage`] when the header has no `address` column and
/// propagates CSV or I/O errors.
pub fn load_targets<R: Read>(reader: R) -> Result<HashSet<String>> {
    let mut reader = csv::Reader::from_reader(reader);
    let headers = reader.headers()?.clone();

    let address_index = headers.iter().position(|header| header == "address");
    let Some(address_index) = address_index else {
        let found = headers.iter().collect::<Vec<_>>().join(", ");
        return Err(SearchError::Usage(format!(
            "CSV must have an 'address' column. Found: [{found}]"
        )));
    };

    let mut targets = HashSet::new();

    for record in reader.records() {
        let record = record?;
        if let Some(address) = record.get(address_index) {
            let address = address.trim();
            if !address.is_empty() && address != "UNKNOWN" {
                targets.insert(address.to_string());
            }
        }
    }

    Ok(targets)
}

/// Opens `path` and loads its target addresses.
///
/// # Errors
/// Propagates any failure from [`load_targets`] or opening the file.
pub fn load_targets_from_path(path: &Path) -> Result<HashSet<String>> {
    load_targets(File::open(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_and_filters_addresses() {
        let csv = "block_height,address\n\
                   1,placeholder_address_one\n\
                   2,UNKNOWN\n\
                   3,\n\
                   4,placeholder_address_two\n";

        let targets = load_targets(csv.as_bytes()).expect("loads");

        assert_eq!(targets.len(), 2);
        assert!(targets.contains("placeholder_address_one"));
        assert!(targets.contains("placeholder_address_two"));
        assert!(!targets.contains("UNKNOWN"));
    }

    #[test]
    fn handles_quoted_addresses() {
        let csv = "address,note\n\"placeholder_address_one\",\"first, block\"\n";

        let targets = load_targets(csv.as_bytes()).expect("loads");

        assert!(targets.contains("placeholder_address_one"));
    }

    #[test]
    fn rejects_a_missing_address_column() {
        let csv = "block_height,txid\n1,deadbeef\n";

        let error = load_targets(csv.as_bytes()).expect_err("rejects");

        assert!(error.to_string().contains("address"));
    }
}
