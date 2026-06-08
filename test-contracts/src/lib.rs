#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, String};

#[contracttype]
pub struct UserProfile {
    pub owner: Address,
    pub score: u32,
}

#[contract]
pub struct CounterContract;

#[contractimpl]
impl CounterContract {
    pub fn increment(env: Env, user: Address) -> u32 {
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

    pub fn reset(env: Env, admin: Address) {
        admin.require_auth();
        let key = String::from_str(&env, "count");
        env.storage().persistent().set(&key, &0u32);
    }
}
