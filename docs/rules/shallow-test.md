# Shallow Test (S023)

## Overview

The `shallow_test` rule flags `#[test]` functions in a contract crate that never go through a generated contract client. Tests that call internal helpers or the contract struct directly skip the host-function boundary, so they never exercise argument serialization, `require_auth` checks or the rest of the Soroban execution stack. They can pass while the deployed contract fails.

## Severity

**Info**: a test-quality hint, not a vulnerability in the contract itself.

## Detection Logic

1. The file must contain at least one `#[contractimpl]` block (at the top level or inside an inline `mod`). Files without one are skipped entirely.
2. Every `#[test]` function is checked: top-level functions, functions inside inline modules (with or without `#[cfg(test)]`, nested modules included), and `#[test]` methods inside a `#[cfg(test)] impl` block. Tests in separate files (`mod test;`) are only checked when that file is analysed on its own and it contains a `#[contractimpl]`.
3. A test is a finding when its body contains neither the text `Client` (for example `MyContractClient`, `TokenClient`) nor `register_contract`.

One finding is reported per shallow test, located at the test function's name.

### Message

```text
Test `<name>` never references a ContractClient — it may bypass serialization and auth paths exercised by the host-function boundary
```

Suggestion: *Use `Env::register_contract` to deploy the contract under test and call it through the generated `<ContractName>Client` to exercise the full Soroban execution stack.*

## Examples

### ❌ Flagged

```rust
#[contractimpl]
impl Counter {
    pub fn increment(env: Env) -> u32 { /* ... */ }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_increment() {
        let env = Env::default();
        // Calls the impl directly: no serialization, no auth, no host boundary
        assert_eq!(Counter::increment(env), 1);
    }
}
```

### ✅ Not flagged

```rust
#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_increment() {
        let env = Env::default();
        let id = env.register_contract(None, Counter);
        let client = CounterClient::new(&env, &id);
        assert_eq!(client.increment(), 1);
    }
}
```

## Mitigation

Deploy the contract under test with `env.register_contract` (or `env.register`) and call it through the generated `<ContractName>Client`. Keep direct calls to private helpers for pure unit tests of logic that never crosses the contract boundary; those are expected to show up as Info findings and can be ignored.

## Limitations

The check is a plain text match on the test body:

- Any identifier containing `Client` satisfies it, so a test that mentions an unrelated type such as `HttpClient` is not flagged even if it never deploys the contract.
- A test that builds the client inside a helper (`let client = setup(&env);`) and never names a `...Client` type in its own body is flagged. Naming the type (`let client: CounterClient = setup(&env);`) clears it.

## Testing

```bash
cargo test -p sanctifier-core shallow_test
```
