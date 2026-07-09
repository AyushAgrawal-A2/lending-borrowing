use anchor_lang::prelude::*;

use crate::BankError;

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
