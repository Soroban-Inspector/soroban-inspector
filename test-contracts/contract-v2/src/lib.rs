//! v2 of the test contract — intentionally introduces breaking changes
//! so the soroban-inspector diff output can be demonstrated.
//!
//! Changes from v1:
//!   - `increment`: removed `user: Address` param (BREAKING)
//!   - `reset`: removed entirely (BREAKING)
//!   - `transfer`: new function (safe addition)
//!   - `UserProfile`: added `name` field (REVIEW — stored type changed)

#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, String};

#[contracttype]
pub struct UserProfile {
    pub owner: Address,
    pub score: u32,
    pub name: String, // new field — breaking for existing stored data
}

#[contract]
pub struct CounterContract;

#[contractimpl]
impl CounterContract {
    /// BREAKING: `user: Address` param removed compared to v1.
    pub fn increment(env: Env) -> u32 {
        let key = String::from_str(&env, "count");
        let count: u32 = env.storage().persistent().get(&key).unwrap_or(0);
        let new_count = count + 1;
        env.storage().persistent().set(&key, &new_count);
        new_count
    }

    pub fn get(env: Env) -> u32 {
        let key = String::from_str(&env, "count");
        env.storage().persistent().get(&key).unwrap_or(0)
    }

    // `reset` removed — callers will fail at runtime

    /// New in v2.
    pub fn transfer(env: Env, to: Address, amount: u32) {
        let key = String::from_str(&env, "balance");
        let balance: u32 = env.storage().persistent().get(&key).unwrap_or(0);
        env.storage()
            .persistent()
            .set(&key, &balance.saturating_sub(amount));
        let _ = to;
    }
}
