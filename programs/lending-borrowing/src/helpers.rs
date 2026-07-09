use anchor_lang::prelude::*;
use pyth_solana_receiver_sdk::price_update::PriceUpdateV2;

use crate::{Bank, BankError};

pub fn mul_div_floor(mul1: u64, mul2: u64, div: u64) -> Result<u64> {
    require!(div > 0, BankError::DivideByZero);
    u64::try_from(
        (mul1 as u128)
            .checked_mul(mul2 as u128)
            .ok_or(BankError::Overflow)?
            / (div as u128),
    )
    .map_err(|_| BankError::Overflow.into())
}

pub fn mul_div_ceil(mul1: u64, mul2: u64, div: u64) -> Result<u64> {
    require!(div > 0, BankError::DivideByZero);
    u64::try_from(
        (mul1 as u128)
            .checked_mul(mul2 as u128)
            .ok_or(BankError::Overflow)?
            .checked_add(div as u128 - 1)
            .ok_or(BankError::Overflow)?
            / (div as u128),
    )
    .map_err(|_| BankError::Overflow.into())
}

pub fn find_bank_price_update_pair<'info>(
    remaining: &'info [AccountInfo<'info>],
    bank_address: Pubkey,
) -> Result<(Bank, Account<'info, PriceUpdateV2>)> {
    let mut i = 0;
    while i + 1 < remaining.len() {
        if remaining[i].key() == bank_address {
            let bank = Account::<Bank>::try_from(&remaining[i])?.into_inner();
            let price_update = Account::<PriceUpdateV2>::try_from(&remaining[i + 1])?;
            return Ok((bank, price_update));
        }
        i += 2;
    }
    Err(BankError::MissingAccount.into())
}
