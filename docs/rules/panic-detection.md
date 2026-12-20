# Panic Detection (S002)

## Overview

The `panic_detection` rule flags `panic!`, `.unwrap()` and `.expect(...)` in contract code. Each of these aborts the whole invocation when it fires. In a Soroban contract that means the transaction fails with an opaque host error instead of a typed contract error the caller can handle, and fees are still charged.

Finding code **S002** (`PANIC_USAGE`, category `panic_handling`).

## Severity

| Construct | Severity |
|-----------|----------|
| `panic!(...)` | **Error** |
| `.unwrap()` | **Warning** |
| `.expect(...)` | **Warning** |

## Detection Logic

The rule scans:

- every method in every `impl` block, and
- every free function inside an inline `mod { ... }`.

It skips:

- `impl` blocks and modules annotated with `#[cfg(test)]` (any `cfg` attribute mentioning `test`),
- functions annotated with `#[test]`.

Inside a function it walks `let` initialisers, expression statements, method-call receivers and arguments, function-call arguments, blocks, `if`/`else` and `match` arms. Every `panic!` (as a statement or an expression) and every method call named `unwrap` or `expect` is one finding, located at the enclosing function's name.

### Message

```text
Use of '<panic!|unwrap|expect>' can cause contract failure
```

Suggestion: *Use Result types and proper error handling instead*

### Not detected

- `unreachable!`, `todo!`, `unimplemented!`, `assert!`, arithmetic overflow and slice or array indexing. These can also abort, so review them by hand.
- Code in loop bodies and closures.
- Free functions at the top level of the file (outside an `impl` or inline module).

## Examples

### ❌ Flagged

```rust
#[contractimpl]
impl Vault {
    pub fn withdraw(env: Env, user: Address, amount: i128) {
        user.require_auth();
        // Warning: unwrap aborts with a host error if the balance is missing
        let bal: i128 = env.storage().persistent().get(&user).unwrap();
        if bal < amount {
            // Error: panic! gives the caller no typed error to handle
            panic!("insufficient balance");
        }
        env.storage().persistent().set(&user, &(bal - amount));
    }
}
```

### ✅ Not flagged

```rust
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum VaultError {
    NoBalance = 1,
    InsufficientBalance = 2,
}

#[contractimpl]
impl Vault {
    pub fn withdraw(env: Env, user: Address, amount: i128) -> Result<(), VaultError> {
        user.require_auth();
        let bal: i128 = env
            .storage()
            .persistent()
            .get(&user)
            .ok_or(VaultError::NoBalance)?;
        if bal < amount {
            return Err(VaultError::InsufficientBalance);
        }
        env.storage().persistent().set(&user, &(bal - amount));
        Ok(())
    }
}
```

## Mitigation

- Return `Result<T, E>` from entry points with a `#[contracterror]` enum, and use `?`, `ok_or`, `unwrap_or` or `unwrap_or_default` in place of `unwrap`/`expect`.
- Use `panic_with_error!(&env, MyError::X)` when you must abort but want the caller to see a typed error code.
- `unwrap`/`expect` in `#[cfg(test)]` code is fine and is not reported.

## Related Rules

- **S022 `raw_invoke_contract`**: `invoke_contract` panics when the callee fails. See [raw-invoke-contract.md](raw-invoke-contract.md).
- **S019 `unchecked_external_call`**: results of cross-contract calls that are ignored. See [unchecked-external-call.md](unchecked-external-call.md).

## Testing

```bash
cargo test -p sanctifier-core panic_detection
cargo run -p sanctifier-cli -- analyze contracts/fixtures/finding-codes/s002_panic_handling.rs
```
