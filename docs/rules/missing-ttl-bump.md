# Missing TTL Bump (S025)

## Overview

The `missing_ttl_bump` rule detects writes to `persistent()` or `temporary()` Soroban storage tiers without a corresponding `extend_ttl` call in the same function. Entries in these tiers expire; without a TTL bump the data silently vanishes after the ledger TTL elapses.

## Severity

**Warning** — data loss will occur silently; fix before production deployment.

## Description

Soroban storage has three tiers with different lifetime semantics:

| Tier | Expires? | Needs extend_ttl? |
|------|----------|--------------------|
| `instance()` | Yes, but tied to contract instance | Managed separately |
| `persistent()` | Yes — after `max_ttl` ledgers | **Yes — bump each write** |
| `temporary()` | Yes — after a short TTL | **Yes — bump each write** |

When a function writes to `persistent()` or `temporary()` but never calls `extend_ttl`, the stored value may expire before it is ever read, causing silent data loss that is hard to debug.

## Detection Logic

The rule scans every method in each `impl` block (public and private):

1. **Writes**: a `set`, `update` or `remove` call whose receiver mentions `persistent` or `temporary`. `instance()` writes are never flagged.
2. **TTL bumps**: any call named `extend_ttl` or `bump`, on any storage tier and any key.
3. If the function contains **no** TTL bump at all, every write in it is reported as a separate finding at the line of the write. If the function contains **any** TTL bump, none of its writes are reported, even if the bump is on a different key or tier.

Calls inside `if`/`else`, `match` arms, blocks, assignments, function-call arguments and `let` initialisers are scanned. Loop and closure bodies are not.

### Message

```text
Function '<name>' writes to Persistent/Temporary storage but never calls extend_ttl — the entry may expire
```

Suggestion: *Call env.storage().persistent().extend_ttl(&key, low, high) (or temporary()) after each write to prevent the entry from expiring. Example: env.storage().instance().extend_ttl(1000, 5000);*

Note that the bump in the suggestion's example is on `instance()`: it silences the finding but does not extend the written `persistent()` entry. Bump the entry you wrote.

## Examples

### ❌ Vulnerable Code

```rust
pub fn store(env: Env, key: Symbol, val: i128) {
    // Write without TTL bump — entry expires silently
    env.storage().persistent().set(&key, &val);
}
```

### ❌ Also flagged: `remove` counts as a write

```rust
pub fn clear(env: Env, key: Symbol) {
    env.storage().temporary().remove(&key);
}
```

### ✅ Safe Code

```rust
pub fn store_safe(env: Env, key: Symbol, val: i128) {
    env.storage().persistent().set(&key, &val);
    // Bump TTL so the entry survives until the contract is next active
    env.storage().persistent().extend_ttl(&key, 1000, 5000);
}
```

## Mitigation

After every `persistent()` or `temporary()` write, call `extend_ttl` with appropriate `low` and `high` ledger thresholds.

```rust
env.storage().persistent().set(&key, &value);
env.storage().persistent().extend_ttl(&key, low_ttl, high_ttl);
```

Because any `extend_ttl` in the function silences the rule, a bump on the wrong key will hide a real problem. Review that the key you bump is the key you wrote.

For `instance()` storage, manage TTL at the contract-instance level via `env.storage().instance().extend_ttl(low, high)`.

## Related Rules

- **S004 `ledger_size`** — entry size approaching ledger limits
- **S021 `instance_storage_misuse`** — per-user data in Instance instead of Persistent

## References

- [Soroban Storage TTL](https://developers.stellar.org/docs/learn/fundamentals/contract-development/storage/state-archival)
- [extend_ttl API](https://docs.rs/soroban-sdk/latest/soroban_sdk/storage/struct.Storage.html)

## Testing

```bash
cargo test -p sanctifier-core missing_ttl_bump
cargo run -p sanctifier-cli -- analyze contracts/fixtures/finding-codes/s025_missing_ttl_bump.rs
```
