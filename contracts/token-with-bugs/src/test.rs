#![cfg(test)]
use super::*;
use soroban_sdk::{testutils::Address as _, Env};

#[test]
fn test_mint_admin() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, TokenWithBugs);
    let client = TokenWithBugsClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    client.initialize(
        &admin,
        &String::from_str(&env, "Token"),
        &String::from_str(&env, "TKN"),
    );

    let to = Address::generate(&env);
    client.mint(&admin, &to, &1000);
    assert_eq!(client.balance(&to), 1000);
}

#[test]
#[should_panic(expected = "not admin")]
fn test_mint_non_admin() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, TokenWithBugs);
    let client = TokenWithBugsClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    client.initialize(
        &admin,
        &String::from_str(&env, "Token"),
        &String::from_str(&env, "TKN"),
    );

    let to = Address::generate(&env);
    let not_admin = Address::generate(&env);
    client.mint(&not_admin, &to, &1000);
}

#[test]
fn test_burn_without_auth_fails() {
    let env = Env::default();
    let contract_id = env.register_contract(None, TokenWithBugs);
    let client = TokenWithBugsClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let user = Address::generate(&env);
    client.initialize(
        &admin,
        &String::from_str(&env, "Token"),
        &String::from_str(&env, "TKN"),
    );

    // Mint to user
    env.mock_all_auths();
    client.mint(&admin, &user, &1000);

    // Remove mock auth
    env.mock_auths(&[]);

    // Try to burn without auth
    let res = client.try_burn(&user, &500);
    assert!(res.is_err());
}

#[test]
fn test_mint_overflow_returns_error() {
    let env = Env::default();
    let contract_id = env.register_contract(None, TokenWithBugs);
    let client = TokenWithBugsClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let user = Address::generate(&env);
    client.initialize(
        &admin,
        &String::from_str(&env, "Token"),
        &String::from_str(&env, "TKN"),
    );

    // Mint max i128
    let max_val = i128::MAX;
    env.mock_all_auths();
    client.mint(&admin, &user, &max_val);

    // Try to mint 1 more, should fail with overflow
    let res = client.try_mint(&admin, &user, &1);
    assert_eq!(res, Err(Ok(TokenError::Overflow)));
}
