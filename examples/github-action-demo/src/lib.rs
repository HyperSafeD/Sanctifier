#![no_std]
use soroban_sdk::{contract, contractimpl, symbol_short, Address, Env};

/// A deliberately vulnerable contract used to demonstrate the Sanctifier
/// GitHub Action and SARIF upload.
#[contract]
pub struct DemoVault;

#[contractimpl]
impl DemoVault {
    /// Missing `require_auth`: any caller can overwrite the stored admin.
    pub fn set_admin(env: Env, admin: Address) {
        env.storage().instance().set(&symbol_short!("admin"), &admin);
    }

    /// Unchecked arithmetic: `balance + amount` can overflow.
    pub fn deposit(env: Env, amount: u64) -> u64 {
        let balance: u64 = env
            .storage()
            .instance()
            .get(&symbol_short!("bal"))
            .unwrap_or(0);
        let new_balance = balance + amount;
        env.storage()
            .instance()
            .set(&symbol_short!("bal"), &new_balance);
        new_balance
    }
}
