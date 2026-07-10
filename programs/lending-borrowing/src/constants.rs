use anchor_lang::{prelude::*, solana_program::clock::SECONDS_PER_DAY};

#[constant]
pub const BANK_SEED: &[u8] = b"bank";

#[constant]
pub const USER_SEED: &[u8] = b"user";

#[constant]
pub const BPS_SCALE: u64 = 10_000;

#[constant]
pub const SECONDS_PER_YEAR: u64 = 365 * SECONDS_PER_DAY;

#[constant]
pub const MAX_PRICE_AGE: u64 = 60;

#[constant]
pub const MAX_CONF_BPS: u64 = 200;

#[constant]
pub const PRICE_DECIMALS: u8 = 6;

#[constant]
pub const CLOSE_FACTOR_BPS: u64 = 5_000;
