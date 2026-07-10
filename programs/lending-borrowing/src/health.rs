use anchor_lang::prelude::*;
use pyth_solana_receiver_sdk::price_update::PriceUpdateV2;

use crate::{
    find_bank_price_update_pair, mul_div_ceil, mul_div_floor, Bank, BankError, Position,
    UserAccount, BPS_SCALE, MAX_CONF_BPS, MAX_PRICE_AGE, PRICE_DECIMALS,
};

pub fn get_price(
    price_update: &Account<PriceUpdateV2>,
    clock: &Clock,
    feed_id: &[u8; 32],
) -> Result<(u128, i32)> {
    let price = price_update.get_price_no_older_than(clock, MAX_PRICE_AGE, feed_id)?;
    require!(price.price > 0, BankError::InvalidPrice);
    require!(
        (price.conf as u128) * (BPS_SCALE as u128)
            <= (price.price as u128) * (MAX_CONF_BPS as u128),
        BankError::UnreliablePrice
    );
    Ok((price.price as u128, price.exponent))
}

pub fn token_value(amount: u64, mint_decimals: u8, price: u128, expo: i32) -> Result<u128> {
    let market_price = (amount as u128)
        .checked_mul(price)
        .ok_or(BankError::Overflow)?;
    let del_expo = expo - (mint_decimals as i32) + (PRICE_DECIMALS as i32);
    if del_expo >= 0 {
        market_price
            .checked_mul(10u128.pow(del_expo as u32))
            .ok_or(BankError::Overflow.into())
    } else {
        Ok(market_price / 10u128.pow((-del_expo) as u32))
    }
}

pub fn value_to_token(value: u128, mint_decimals: u8, price: u128, expo: i32) -> Result<u64> {
    require!(price > 0, BankError::InvalidPrice);
    let del_expo = expo - (mint_decimals as i32) + (PRICE_DECIMALS as i32);
    let scaled = if del_expo <= 0 {
        value
            .checked_mul(10u128.pow((-del_expo) as u32))
            .ok_or(BankError::Overflow)?
    } else {
        value / 10u128.pow(del_expo as u32)
    };
    u64::try_from(scaled / price).map_err(|_| BankError::Overflow.into())
}

#[derive(Default)]
pub struct HealthResult {
    pub ltv_collateral: u128,
    pub liq_collateral: u128,
    pub debt: u128,
}
impl HealthResult {
    fn add_position(
        &mut self,
        position: &Position,
        bank: &Bank,
        price_update: &Account<PriceUpdateV2>,
        clock: &Clock,
    ) -> Result<()> {
        let (price, expo) = get_price(price_update, clock, &bank.feed_id)?;
        if position.deposit_shares > 0 {
            let amount = mul_div_floor(
                position.deposit_shares,
                bank.total_deposited,
                bank.total_deposit_shares,
            )?;
            let deposit_value = token_value(amount, bank.mint_decimals, price, expo)?;
            self.ltv_collateral = self
                .ltv_collateral
                .checked_add(
                    deposit_value
                        .checked_mul(bank.ltv_bps as u128)
                        .ok_or(BankError::Overflow)?
                        / (BPS_SCALE as u128),
                )
                .ok_or(BankError::Overflow)?;
            self.liq_collateral = self
                .liq_collateral
                .checked_add(
                    deposit_value
                        .checked_mul(bank.liquidation_threshold_bps as u128)
                        .ok_or(BankError::Overflow)?
                        / (BPS_SCALE as u128),
                )
                .ok_or(BankError::Overflow)?;
        }
        if position.borrow_shares > 0 {
            let amount = mul_div_ceil(
                position.borrow_shares,
                bank.total_borrowed,
                bank.total_borrow_shares,
            )?;
            self.debt = self
                .debt
                .checked_add(token_value(amount, bank.mint_decimals, price, expo)?)
                .ok_or(BankError::Overflow)?;
        }
        Ok(())
    }

    pub fn get_portfolio_health<'info>(
        user: &UserAccount,
        active_banks: &[(Pubkey, &Bank, &Account<'info, PriceUpdateV2>)],
        remaining: &'info [AccountInfo<'info>],
        clock: &Clock,
    ) -> Result<HealthResult> {
        let mut health_result = HealthResult::default();
        for position in user.position.iter() {
            if position.deposit_shares == 0 && position.borrow_shares == 0 {
                continue;
            }
            if let Some(entry) = active_banks.iter().find(|entry| entry.0 == position.bank) {
                health_result.add_position(position, entry.1, entry.2, clock)?;
            } else {
                let (mut bank, price_update) =
                    find_bank_price_update_pair(remaining, position.bank)?;
                bank.accrue_interest(clock.unix_timestamp)?;
                health_result.add_position(position, &bank, &price_update, clock)?;
            }
        }
        Ok(health_result)
    }
}
