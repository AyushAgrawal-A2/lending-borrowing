use anchor_lang::{prelude::*, solana_program::clock::SECONDS_PER_DAY};

#[constant]
pub const BANK_SEED: &[u8] = b"bank";

#[constant]
pub const DEPOSIT_SEED: &[u8] = b"deposit";

#[constant]
pub const BORROW_SEED: &[u8] = b"borrow";

#[constant]
pub const BPS_SCALE: u64 = 10_000;

#[constant]
pub const SECONDS_PER_YEAR: u64 = 365 * SECONDS_PER_DAY;
