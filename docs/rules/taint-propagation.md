# Taint Propagation (S026)

## Overview

The `taint_propagation` rule tracks values that come straight from a caller (the parameters of a public contract function) and flags them when they reach a privileged operation before any `require_auth` call. A caller who controls a storage key, a stored value or the arguments of a cross-contract call without proving who they are can overwrite other users' state or drive calls on the contract's behalf.

Finding code **S026** (`TAINT_PROPAGATION`).

## Severity

**Warning**

## Detection Logic

**Sources.** Every parameter of a `pub fn` inside an `impl` block is tainted, except parameters whose type mentions `Env`. Destructured parameters (tuple and struct patterns) taint every name they bind. Functions with no remaining parameters, and non-public functions, are skipped.

**Propagation.** The analysis runs over the function's control-flow graph until it reaches a fixed point:

- `let y = x;` and other bindings from an expression that uses a tainted name taint the new name, including `let (a, b) = ...` and `let Foo { x, y } = ...`.
- Reassigning a variable to a clean value removes its taint.
- Taint set inside a loop body reaches the next iteration, and taint set in one branch of an `if`/`match` is still present after the branches join.

**Sinks.**

- Storage writes: `set`, `update` or `remove` on a receiver that mentions `storage`, `persistent`, `temporary` or `instance`.
- External calls: `invoke_contract`, `try_invoke_contract` and `invoke_contract_check`.

**Auth.** After a call to `require_auth()` or `require_auth_for_args(...)` on *any* value, later sinks on that path are not flagged. Auth seen in one branch counts for the merged path after the branches join.

A sink is reported once for each argument that contains a tainted name, at the line of the sink call.

### Message

```text
Function '<name>': tainted variable '<var>' reaches '<sink>' sink without prior require_auth
```

Suggestion: *Call require_auth() on any address parameter before using user-controlled data in storage or external calls.*

## Examples

### ❌ Flagged: through a destructure

```rust
#[contractimpl]
impl Registry {
    pub fn register(env: Env, entry: (Address, Symbol)) {
        let (owner, name) = entry;
        // 'name' and 'owner' come from the caller and nobody authenticated
        env.storage().persistent().set(&name, &owner);
    }
}
```

### ❌ Flagged: taint set inside a loop

```rust
#[contractimpl]
impl Registry {
    pub fn store_all(env: Env, keys: Vec<Symbol>) {
        let mut last = symbol_short!("none");
        for k in keys.iter() {
            env.storage().persistent().set(&last, &1u32);
            last = k;
        }
    }
}
```

### ✅ Not flagged

```rust
#[contractimpl]
impl Registry {
    pub fn register(env: Env, entry: (Address, Symbol)) {
        let (owner, name) = entry;
        owner.require_auth();
        env.storage().persistent().set(&name, &owner);
    }
}
```

## Mitigation

- Call `require_auth()` on the address that owns the data before the first storage write or external call that uses caller input.
- Where the data is not tied to an address, validate it explicitly and keep the auth check on the admin or owner who is allowed to make the change.

## Limitations

This is a best-effort intra-procedural analysis:

- Any `require_auth` silences the rule, even on an address unrelated to the data being written.
- Validation such as bounds checks is not recognised, so a validated but unauthenticated value is still reported.
- Taint does not follow values through calls into other functions.

## Related Rules

- **S001 `auth_gap`**: state-changing functions with no auth at all. See [s001-auth-gap.md](s001-auth-gap.md).
- **`require_auth_for_args`**: see [require-auth-for-args.md](require-auth-for-args.md).

## Testing

```bash
cargo test -p sanctifier-core taint
cargo run -p sanctifier-cli -- analyze contracts/fixtures/finding-codes/s026_taint_propagation.rs
```
