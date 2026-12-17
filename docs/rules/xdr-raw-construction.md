# XDR Raw Construction Rule (xdr_raw_construction)

## Overview

The `xdr_raw_construction` rule detects direct use of `xdr::ScVal` raw construction in Soroban contracts and encourages the use of typed ScVal helpers instead. Raw XDR construction is error-prone, harder to audit, and bypasses the safety guarantees provided by the Soroban SDK's higher-level abstractions.

## Severity

**Info** - This is a code quality and maintainability concern.

## Description

Soroban's XDR layer provides low-level types like `xdr::ScVal` for representing on-chain values. While valid to use directly, raw construction introduces several risks:

1. **Type mismatches** — constructing `ScVal` variants by hand can silently produce the wrong discriminant.
2. **Maintenance burden** — raw XDR code is harder to read, review, and update when the SDK evolves.
3. **Missed validation** — typed helpers perform input checks that raw constructors skip.
4. **Auditability** — reviewers must trace every field to confirm correctness; typed helpers are self-documenting.

## Detection Logic

The rule flags any call that directly constructs an `xdr::ScVal` variant, such as:

- `xdr::ScVal::ScvU64(...)`
- `xdr::ScVal::ScvI128(...)`
- `xdr::ScVal::ScvBytes(...)`
- Any other `xdr::ScVal::Scv*` direct enum construction

## Examples

### ❌ Flagged Code

```rust
use soroban_sdk::xdr;

pub fn store_value(env: Env, amount: u64) {
    // BAD: raw XDR construction — fragile and hard to audit
    let val = xdr::ScVal::ScvU64(amount);
    env.storage().persistent().set(&symbol_short!("amt"), &val);
}
```

```rust
pub fn pack_bytes(env: Env, data: Vec<u8>) -> xdr::ScVal {
    // BAD: raw bytes construction bypasses SDK helpers
    xdr::ScVal::ScvBytes(xdr::ScBytes(data.try_into().unwrap()))
}
```

### ✅ Safe Code

```rust
use soroban_sdk::Val;

pub fn store_value(env: Env, amount: u64) {
    // GOOD: use the SDK's typed interface
    env.storage().persistent().set(&symbol_short!("amt"), &amount);
}
```

```rust
use soroban_sdk::Bytes;

pub fn pack_bytes(env: Env, data: Bytes) -> Bytes {
    // GOOD: Soroban Bytes handles encoding internally
    data
}
```

```rust
// GOOD: when a ScVal is genuinely needed, use the typed constructor
let val = ScVal::from_u64(amount);
```

## Remediation

Replace raw `xdr::ScVal::Scv*` constructions with the equivalent Soroban SDK type or helper:

| Raw construction | Preferred alternative |
|---|---|
| `xdr::ScVal::ScvU64(n)` | store `u64` directly / `ScVal::from_u64(n)` |
| `xdr::ScVal::ScvI128(parts)` | store `i128` directly |
| `xdr::ScVal::ScvBytes(b)` | use `soroban_sdk::Bytes` |
| `xdr::ScVal::ScvString(s)` | use `soroban_sdk::String` |
| `xdr::ScVal::ScvAddress(a)` | use `soroban_sdk::Address` |

## Limitations

The rule may produce false positives for:

- Low-level testing utilities that intentionally exercise the XDR layer.
- SDK-internal code or wrappers that must operate at the XDR level.

In these cases document the reason for the raw construction with a comment.

## Related Rules

- `unsafe_prng` — another rule concerned with safe use of Soroban primitives.

## References

- [Soroban SDK ScVal helpers](https://docs.rs/soroban-sdk/latest/soroban_sdk/)
- [Stellar XDR specification](https://github.com/stellar/stellar-xdr)
- [CWE-704: Incorrect Type Conversion or Cast](https://cwe.mitre.org/data/definitions/704.html)
