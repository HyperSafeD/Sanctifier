#![no_std]
use soroban_sdk::{contract, contractimpl, Env};

#[contract]
pub struct ValidContract;

#[contractimpl]
impl ValidContract {
    pub fn ping(_env: Env) -> u32 {
        42
    }
}
