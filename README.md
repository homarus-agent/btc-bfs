# btc-bfs

Bitcoin brute force search. Educational Bitcoin experiments.

The demo will not meaningfully increase your odds of finding a match. The
private key space is 2^256; even at billions of guesses per second, the
expected time to find one specific key exceeds the age of the universe by many
orders of magnitude. It is for learning, not for wallet recovery.

### Brute Force Search

Educational and proof-of-concept (PoC) code

`btc-bfs` randomly generates secp256k1 private keys, derives their
P2PKH addresses, and checks them against a CSV of target addresses. It reports
throughput and an ETA that shows how impractical the search is.

```bash
cargo build --release -p btc-bfs
```

Run it:

```bash
./target/release/btc-bfs --targets early_unspent_50btc.csv
./target/release/btc-bfs --targets early_unspent_50btc.csv --seconds 30
./target/release/btc-bfs --targets early_unspent_50btc.csv --workers 8
./target/release/btc-bfs --targets early_unspent_50btc.csv --both-formats

./target/release/btc-bfs --targets ./targets.csv --workers 8 --both-formats
```



## Data

`early_unspent_50btc.csv` is a sample of unspent early 50 BTC coinbase rewards.
It has an `address` column, so it can be passed directly to
`btc-bfs --targets`.

## Target CSV format

Only one column matters: the one whose **header is literally `address`**. The
column is found by name, not by position, so it can be the 1st, 3rd, or last
column and everything else is ignored during the search.

Example (`./targets.csv`):

```csv
block_height,date_utc,address,coinbase_txid,value_btc,script_type
100,2009-01-11,<address>,<coinbase_txid>,50,p2pk
```

Here only `address` is loaded; `block_height`, `date_utc`, `coinbase_txid`,
`value_btc` and `script_type` never affect the search. Blank cells and the
literal string `UNKNOWN` are skipped. A missing `address` header is an error:

```text
CSV must have an 'address' column. Found: [block_height, date_utc, ...]
```

The CSV can live anywhere; the path is resolved relative to the current
directory, e.g. from this crate's root:

```bash
./target/release/btc-bfs --targets ./targets.csv --workers 8
```

### P2PK vs P2PKH

Early coinbase outputs are usually `p2pk` (uncompressed pubkeys). The address
explorers list for a P2PK output is still the hash160 of the pubkey in the
usual base58 form, so the default uncompressed P2PKH derivation matches it.
Only add `--both-formats` if the CSV contains compressed-pubkey addresses; it
roughly halves throughput.

## Donations

If you find this project useful, you can support its development with Bitcoin.

```
bc1q6jskxdgjevhs407gw0th2k3tkzg092hsymu72d
```

Scan or tap:

![Bitcoin donation QR code](bc1q6jskxdgjevhs407gw0th2k3tkzg092hsymu72d.png)

## Disclaimer

Educational software, provided as-is with no warranties. Use at your own risk.