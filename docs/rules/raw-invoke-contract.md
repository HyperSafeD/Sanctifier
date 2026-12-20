# Raw `invoke_contract` (S022)

## Overview

The `raw_invoke_contract` rule flags cross-contract calls made with `env.invoke_contract(...)`. When the callee returns an error or traps, `invoke_contract` panics in the caller, so the caller cannot recover, retry, or return its own typed error. `env.try_invoke_contract(...)` returns the outcome as a `Result` instead.

Finding code **S022** (`RAW_INVOKE_CONTRACT`).

## Severity

**Warning**

## Detection Logic

The rule scans every method in each `impl` block (public and private) and reports **every** method call named `invoke_contract`, at the line of the call. It looks inside `let` initialisers, method receivers and arguments, function-call arguments, blocks, `if`/`else`, `match` arms, `loop`/`for`/`while` bodies, closures, parentheses, `?` and `.await`.

`try_invoke_contract` and `invoke_contract_check` are not flagged. The rule does not yet offer an automatic fix.

### Message

```text
Cross-contract call via `invoke_contract` at line <n> panics on callee failure; use `try_invoke_contract` with explicit Result handling
```

Suggestion: *Replace `env.invoke_contract::<T>(…)` with `env.try_invoke_contract::<T, E>(…)?` or match on the returned Result to handle callee errors without panicking.*

## Examples

### ❌ Flagged

```rust
#[contractimpl]
impl Router {
    pub fn forward(env: Env, target: Address, amount: i128) -> i128 {
        // Panics in this contract if `target` fails
        env.invoke_contract::<i128>(
            &target,
            &symbol_short!("deposit"),
            vec![&env, amount.into_val(&env)],
        )
    }
}
```

### ✅ Not flagged

```rust
#[contractimpl]
impl Router {
    pub fn forward(env: Env, target: Address, amount: i128) -> Result<i128, RouterError> {
        match env.try_invoke_contract::<i128, soroban_sdk::Error>(
            &target,
            &symbol_short!("deposit"),
            vec![&env, amount.into_val(&env)],
        ) {
            Ok(Ok(value)) => Ok(value),
            // Callee returned an error, or the value did not convert to i128
            Ok(Err(_)) | Err(_) => Err(RouterError::DownstreamFailed),
        }
    }
}
```

## Mitigation

- Use `try_invoke_contract::<T, E>` and handle both layers of the result: the outer `Result` is the call outcome, the inner one is the conversion of the returned value.
- If aborting on callee failure really is intended (for example in an all-or-nothing batch), keep `invoke_contract` and record that decision where the call is made so reviewers can see it.

## Related Rules

- **S027 `static_reentrancy`**: external calls made before storage writes. See [static-reentrancy.md](static-reentrancy.md).
- **S019 `unchecked_external_call`**: the result of a `try_invoke_contract` that is never inspected. See [unchecked-external-call.md](unchecked-external-call.md).
- **S002 `panic_detection`**: other panicking constructs. See [panic-detection.md](panic-detection.md).

## Testing

```bash
cargo test -p sanctifier-core raw_invoke_contract
cargo run -p sanctifier-cli -- analyze contracts/fixtures/finding-codes/s022_raw_invoke_contract.rs
```
