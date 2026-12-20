# Static Reentrancy — External Call Before State Write (S027)

## Overview

The `static_reentrancy` rule detects the checks-effects-interactions (CEI) anti-pattern at the AST level: an external contract call (`invoke_contract` / `try_invoke_contract` / `invoke_contract_check`) that is followed by a storage mutation in the same function, without a reentrancy guard.

This rule is the **static complement** to the runtime reentrancy guard. It catches the pattern *before* deployment by inspecting the source AST.

## Severity

**Warning** — with a per-finding **confidence score** (high / medium / low).

## Description

The safe order for contract operations is:

1. **Checks** — validate inputs, read state
2. **Effects** — update storage state
3. **Interactions** — call external contracts

When interactions happen before effects, a malicious callee can re-enter the function and observe stale state, typically enabling double-spend or state corruption.

### Confidence Scoring

| Call type | Confidence | Reasoning |
|-----------|-----------|-----------|
| `invoke_contract` | **high** | Panics on failure; state write unreachable on error, so re-entrancy window is open on success |
| `try_invoke_contract` | **medium** | Recoverable, but state write still follows the call |
| `invoke_contract_check` | **medium** | Auth-checked call; re-entrancy still possible |
| Call first seen in an `if` branch, write in its `else` branch | **low** | The call and the write are on different paths |

Writes that come *after* an `if` containing the call keep the confidence of the call kind (high or medium). Only writes in the `else` branch of the `if` whose `then` branch made the first external call are downgraded to low.

## Detection Logic

The rule scans every method in each `impl` block (public and private) in source order:

1. **External calls**: a method or function call named `invoke_contract`, `try_invoke_contract` or `invoke_contract_check`. The *first* call seen sets the confidence for the rest of the function.
2. **Storage mutations**: a `set`, `update`, `remove` or `extend_ttl` call whose receiver mentions `storage`, `persistent`, `temporary` or `instance`. Every such call after the first external call is a separate finding.
3. **Guards**: once a guard is seen, later mutations are not flagged. A guard is either
   - a `.set(...)` call whose tokens contain `REENTRANCY_LOCK`, `reentrancy_lock` or `RE_GRD`, or
   - a `panic!` statement whose message contains `reentrant` or `reentrancy`.

Statements inside `if`/`else`, `match` arms, blocks, assignments and `let` initialisers are scanned. Loop and closure bodies are not.

### Message

```text
Function '<name>': external call precedes storage mutation at line <n> without a reentrancy guard [confidence: high|medium|low]
```

Suggestion: *Follow the checks-effects-interactions pattern: update all storage state BEFORE making external calls. Or use a boolean instance-storage reentrancy lock: set REENTRANCY_LOCK=true before the call, false after, panicking if already locked.*

## Examples

### ❌ Vulnerable Code (high confidence)

```rust
pub fn unsafe_withdraw(env: Env, other: Address, amount: i128) {
    // Interaction first — callee can re-enter and see old balance
    let _ = env.invoke_contract::<()>(&other, &symbol_short!("recv"), vec![&env]);
    // Effect too late
    env.storage().persistent().set(&symbol_short!("BAL"), &amount);
}
```

### ✅ Safe Code — CEI order

```rust
pub fn safe_withdraw(env: Env, other: Address, amount: i128) {
    // Effects first
    env.storage().persistent().set(&symbol_short!("BAL"), &amount);
    // Interaction last
    let _ = env.invoke_contract::<()>(&other, &symbol_short!("recv"), vec![&env]);
}
```

### ✅ Safe Code — reentrancy guard

```rust
pub fn guarded_call(env: Env, other: Address) {
    const REENTRANCY_LOCK: Symbol = symbol_short!("RE_LOCK");
    let locked: bool = env.storage().instance().get(&REENTRANCY_LOCK).unwrap_or(false);
    if locked { panic!("reentrant call"); }
    // Recognised as a guard: the set() call mentions REENTRANCY_LOCK
    env.storage().instance().set(&REENTRANCY_LOCK, &true);
    let _ = env.invoke_contract::<()>(&other, &symbol_short!("cb"), vec![&env]);
    env.storage().persistent().set(&symbol_short!("STATE"), &1u32);
    env.storage().instance().set(&REENTRANCY_LOCK, &false);
}
```

The rule only recognises a lock whose key expression contains `REENTRANCY_LOCK`, `reentrancy_lock` or `RE_GRD`, or a `panic!` mentioning "reentrant"/"reentrancy". A lock under any other name is still flagged.

### ❌ Also flagged: `extend_ttl` after a call

```rust
pub fn refresh(env: Env, other: Address, key: Symbol) {
    let _ = env.try_invoke_contract::<(), Error>(&other, &symbol_short!("ping"), vec![&env]);
    // Counts as a storage mutation (medium confidence: the call was try_invoke_contract)
    env.storage().persistent().extend_ttl(&key, 1000, 5000);
}
```

## Relationship to S013 (reentrancy)

| Rule | Pattern detected |
|------|-----------------|
| S013 `reentrancy` | State write **before** external call (mutation precedes call) |
| S027 `static_reentrancy` | External call **before** state write (call precedes mutation) |

Both patterns are dangerous; S027 catches the classic re-entrancy vector (stale-state exploitation on re-entry).

## False-Positive Corpus

See `benchmarks/static_reentrancy_fp_corpus.md` for a documented set of known safe patterns and their reasoning.

## Related Rules

- **S013 `reentrancy`** — state mutation before external call
- **S019 `unchecked_external_call`** — unhandled Result from cross-contract call
- **S022 `raw_invoke_contract`** — panicking invoke_contract usage

## Testing

```bash
cargo test -p sanctifier-core static_reentrancy
cargo run -p sanctifier-cli -- analyze contracts/fixtures/finding-codes/s027_static_reentrancy.rs
```
