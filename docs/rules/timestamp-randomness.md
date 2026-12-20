# Timestamp Randomness Rule (S029)

## Overview

The `timestamp_randomness` rule detects use of `env.ledger().timestamp()` as a source of randomness entropy. Block timestamps are **not** secret and can be nudged by validators within a small window, making any randomness derived solely from them manipulable.

## Severity

**Error** in analyzer output (the rule emits `Severity::Error`), listed as **High** in the S029 finding-code catalog. It is exploitable on-chain, because a validator or a well-timed transaction can influence the outcome.

## Detection Logic

The rule scans every method in each `impl` block (public and private) and fires when `<x>.ledger().timestamp()` appears in a randomness-related context. The keywords are `rand`, `seed`, `pick` and `winner`, matched case-insensitively as substrings (so `random`, `reseed` and `pick_winner` all match). The context is sensitive when **any** of these holds:

1. The enclosing **function name** contains a keyword. Then *every* timestamp read in that function is reported, including deadline checks.
2. The timestamp is in the initialiser of a `let` whose **bound name** contains a keyword (`let seed = ...`, `let (rand_a, b) = ...`, `let seed: u64 = ...`).
3. The timestamp is on the right-hand side of an **assignment** to a name containing a keyword (`seed = ...`).
4. The timestamp is an argument (or in the receiver chain) of a **method call** whose name contains a keyword (`prng.reseed(ts)`, `x.pick(ts)`), or an argument of a **function call** whose path ends in one (`derive_seed(ts)`).

Uses outside such contexts (deadline checks, expiry guards, audit logs in functions with neutral names) are **not** flagged. Free functions outside an `impl` block are not scanned.

### Message

```text
'<function>' uses `env.ledger().timestamp()` as randomness entropy. Block timestamps are manipulable by validators and must not be used as a sole source of randomness.
```

The location is reported as `<function>:line <n>`.

Suggestion: *Replace timestamp-based entropy with a VRF oracle or a combination of unpredictable sources (e.g. transaction hash + sequence number). See docs/rules/timestamp-randomness.md (S029) for guidance.*

## Examples

### ❌ Vulnerable — function named `pick_winner`

```rust
pub fn pick_winner(env: Env, participants: Vec<Address>) -> Address {
    // UNSAFE: timestamp is predictable entropy
    let idx = env.ledger().timestamp() % participants.len() as u64;
    participants.get(idx as u32).unwrap()
}
```

### ❌ Vulnerable — variable named `seed`

```rust
pub fn initialize_game(env: Env) {
    // UNSAFE: 'seed' bound to timestamp
    let seed = env.ledger().timestamp();
    env.storage().persistent().set(&symbol_short!("seed"), &seed);
}
```

### ❌ Vulnerable — variable named `rand`

```rust
pub fn roll_dice(env: Env) -> u64 {
    let rand = env.ledger().timestamp() % 6 + 1;
    rand
}
```

### ✅ Safe — timestamp used for expiry only

```rust
pub fn check_expiry(env: Env, deadline: u64) -> bool {
    // SAFE: not randomness — pure time comparison
    env.ledger().timestamp() > deadline
}
```

### ✅ Safe — timestamp for audit logging

```rust
pub fn record_action(env: Env) {
    let ts = env.ledger().timestamp();
    env.storage().persistent().set(&symbol_short!("LAST_TS"), &ts);
}
```

## Why Timestamps Are Dangerous as Randomness

Soroban ledger timestamps represent the UNIX timestamp of the ledger close. Validators have limited but real influence over this value:

- A validator can delay or advance a ledger close within protocol bounds.
- An attacker who can predict or influence the timestamp can reverse-engineer the outcome of any computation based solely on it.
- For lottery/NFT draw/reward distribution use cases this translates to direct financial manipulation.

## Mitigation

### 1. Use a VRF Oracle (Recommended for High-Stakes)

```rust
pub fn pick_winner(
    env: Env,
    participants: Vec<Address>,
    vrf_proof: BytesN<64>,
) -> Address {
    // Verify the VRF proof, then derive index from it
    let idx = derive_index_from_vrf(&vrf_proof, participants.len() as u64);
    participants.get(idx as u32).unwrap()
}
```

### 2. Use the Host PRNG Instead of the Timestamp

```rust
pub fn pick_winner(env: Env, participants: Vec<Address>) -> Address {
    // No timestamp read: the index comes from the host-provided PRNG
    let idx: u64 = env.prng().gen_range(0..participants.len() as u64);
    participants.get(idx as u32).unwrap()
}
```

Mixing the timestamp into other values does not help: the result is still predictable to whoever can predict the inputs, and the rule still fires because the function name contains `pick`/`winner`. The host PRNG is fine for low-stakes draws but is also visible to validators, so use a VRF or commit-reveal for anything with real value at stake (see S018 below).

### 3. Commit-Reveal Scheme

Have participants commit a secret hash off-chain; reveal it on-chain before the draw. The XOR of all revealed secrets becomes the seed. This eliminates any single party's ability to manipulate the outcome.

## Related Rules

- **S018 — Unsafe PRNG** (`unsafe_prng`): flags `env.prng()` used in state-critical code without reseeding. See [unsafe-prng.md](unsafe-prng.md).
- **S006 — Unsafe Pattern** (`UNSAFE_PATTERN`): generic unsafe runtime patterns.

## References

- [Soroban Ledger API](https://docs.rs/soroban-sdk/latest/soroban_sdk/ledger/struct.Ledger.html)
- [OWASP: Insufficient Randomness](https://owasp.org/www-community/vulnerabilities/Insecure_Randomness)
- [CWE-338: Use of Cryptographically Weak PRNG](https://cwe.mitre.org/data/definitions/338.html)
- [SWC-120: Weak Sources of Randomness](https://swcregistry.io/docs/SWC-120)

## Testing

```bash
# Run the rule unit tests
cargo test -p sanctifier-core timestamp_randomness

# Analyse the fixture contract
cargo run -p sanctifier-cli -- analyze contracts/fixtures/finding-codes/s029_timestamp_randomness.rs
```

## Configuration

The rule is enabled by default. Rule selection is configured in `.sanctify.toml` (see [Project Configuration](../getting-started.md#5-project-configuration-sanctifytoml)); there is no per-rule `[rules]` table.

A function named like `pick_deadline` that only compares timestamps will still be reported, because the function name alone makes every timestamp read sensitive. Rename the function, or move the time check into a helper with a neutral name.
