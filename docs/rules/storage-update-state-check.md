# Storage Update Without State Check (`storage_update_state_check`)

## Overview

The `storage_update_state_check` rule flags public contract functions that call `env.storage().instance().update(...)` without first checking that the entry exists with `env.storage().instance().has(...)`. An unguarded `update()` can silently create or overwrite an entry the function expected to already be there, wiping state that other code depends on.

This rule has no `Sxxx` finding code. Findings are reported under the rule name `storage_update_state_check`.

## Severity

**Warning**

## Detection Logic

The rule parses the file and looks at every **public** (`pub fn`) method inside an `impl` block. For each one it walks the top-level statements in order:

1. A statement that is, or binds the result of, a call containing `storage().instance().has` counts as a **state check**. Every later statement in the function is treated as checked.
2. A statement that calls `storage().instance().update` **before** any state check is a finding.
3. An `if` whose condition contains `storage().instance().has(...)` guards everything inside it, so an `update()` in either branch is not flagged.
4. Other `if` statements are entered: an unchecked `update()` inside their `then` or `else` block is a finding.

Matching is textual on the token stream with spaces removed, so `env.storage().instance().has(&k)` and `e.storage().instance().has(&k)` both count. One finding is reported per function, at most.

### What is not checked

- Only `instance()` storage is considered. `persistent()` and `temporary()` updates are not flagged.
- Private functions and free functions outside an `impl` block are skipped.
- `get()` / `Option` checks do not count as a state check. Only `has()` does.
- `update()` calls nested inside loops, closures or `match` arms are not inspected.

### Message

```text
Function '<name>' calls update() without an explicit state check.
```

Suggestion: *Ensure there is a state check (e.g., env.storage().instance().has()) before calling update() to prevent accidental overwrites.*

## Examples

### ❌ Flagged

```rust
#[contractimpl]
impl Registry {
    pub fn bump_counter(env: Env, key: Symbol) {
        // No has() check: creates or overwrites the entry unconditionally
        env.storage().instance().update(&key, |v: Option<u32>| v.unwrap_or(0) + 1);
    }
}
```

### ✅ Not flagged: guarded by an `if has()`

```rust
#[contractimpl]
impl Registry {
    pub fn bump_counter(env: Env, key: Symbol) {
        if env.storage().instance().has(&key) {
            env.storage().instance().update(&key, |v: Option<u32>| v.unwrap_or(0) + 1);
        }
    }
}
```

### ✅ Not flagged: explicit check earlier in the function

```rust
#[contractimpl]
impl Registry {
    pub fn bump_counter(env: Env, key: Symbol) {
        let exists = env.storage().instance().has(&key);
        if !exists {
            panic!("counter not initialised");
        }
        env.storage().instance().update(&key, |v: Option<u32>| v.unwrap_or(0) + 1);
    }
}
```

## Mitigation

- Check `has()` before `update()` and decide explicitly what should happen when the entry is missing (return an error, initialise it, or panic).
- If creating the entry is intended, prefer an explicit `set()` in the "missing" branch so the intent is visible to reviewers.

## Related Rules

- **S025 `missing_ttl_bump`**: storage writes without `extend_ttl`. See [missing-ttl-bump.md](missing-ttl-bump.md).
- **S021 `instance_storage_misuse`**: per-user data kept in Instance storage.

## Testing

```bash
cargo test -p sanctifier-core storage_update_state_check
```
