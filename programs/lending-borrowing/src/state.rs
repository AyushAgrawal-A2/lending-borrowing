use anchor_lang::prelude::*;

use crate::{mul_div_ceil, mul_div_floor, BankError, BPS_SCALE, SECONDS_PER_YEAR};

#[account]
#[derive(InitSpace)]
pub struct Bank {
    pub authority: Pubkey,

    pub mint_decimals: u8,

    pub total_deposited: u64,
    pub total_deposit_shares: u64,

    pub total_borrowed: u64,
    pub total_borrow_shares: u64,
    pub lending_rate_bps: u64,
    pub total_bank_cut: u64,
    pub bank_interest_cut_bps: u64,
    pub last_update: i64,

    pub feed_id: [u8; 32],
    pub ltv_bps: u64,
    pub liquidation_threshold_bps: u64,
    pub liquidation_bonus_bps: u64,

    pub bump: u8,
}
impl Bank {
    pub fn accrue_interest(&mut self, now: i64) -> Result<()> {
        if self.total_borrowed == 0 {
            self.last_update = now;
            return Ok(());
        }

        if now <= self.last_update {
            return Ok(());
        }
        let dt = u64::try_from(now - self.last_update).map_err(|_| BankError::Overflow)?;

        let interest = mul_div_floor(
            self.total_borrowed,
            self.lending_rate_bps
                .checked_mul(dt)
                .ok_or(BankError::Overflow)?,
            BPS_SCALE
                .checked_mul(SECONDS_PER_YEAR)
                .ok_or(BankError::Overflow)?,
        )?;
        if interest == 0 {
            return Ok(());
        }
        let bank_cut = mul_div_floor(interest, self.bank_interest_cut_bps, BPS_SCALE)?;
        let depositor_cut = interest.checked_sub(bank_cut).ok_or(BankError::Underflow)?;

        self.last_update = now;
        self.total_borrowed = self
            .total_borrowed
            .checked_add(interest)
            .ok_or(BankError::Overflow)?;
        self.total_bank_cut = self
            .total_bank_cut
            .checked_add(bank_cut)
            .ok_or(BankError::Overflow)?;
        self.total_deposited = self
            .total_deposited
            .checked_add(depositor_cut)
            .ok_or(BankError::Overflow)?;

        Ok(())
    }

    pub fn deposit(&mut self, now: i64, amount: u64, position: &mut Position) -> Result<()> {
        require!(amount > 0, BankError::InvalidArguments);

        self.accrue_interest(now)?;

        let shares = if self.total_deposit_shares == 0 {
            amount
        } else {
            mul_div_floor(amount, self.total_deposit_shares, self.total_deposited)?
        };
        require!(shares > 0, BankError::DepositTooSmall);

        self.total_deposited = self
            .total_deposited
            .checked_add(amount)
            .ok_or(BankError::Overflow)?;
        self.total_deposit_shares = self
            .total_deposit_shares
            .checked_add(shares)
            .ok_or(BankError::Overflow)?;

        position.deposit_shares = position
            .deposit_shares
            .checked_add(shares)
            .ok_or(BankError::Overflow)?;

        Ok(())
    }

    pub fn withdraw(&mut self, now: i64, amount: u64, position: &mut Position) -> Result<()> {
        require!(amount > 0, BankError::InvalidArguments);
        require!(self.total_deposited > 0, BankError::InvalidBankState);
        require!(self.total_deposit_shares > 0, BankError::InvalidBankState);

        self.accrue_interest(now)?;

        let shares = mul_div_ceil(amount, self.total_deposit_shares, self.total_deposited)?;
        require!(shares > 0, BankError::WithdrawalTooSmall);
        require!(
            shares <= position.deposit_shares,
            BankError::InvalidWithdrawal
        );

        self.total_deposited = self
            .total_deposited
            .checked_sub(amount)
            .ok_or(BankError::Underflow)?;
        self.total_deposit_shares = self
            .total_deposit_shares
            .checked_sub(shares)
            .ok_or(BankError::Underflow)?;

        position.deposit_shares = position
            .deposit_shares
            .checked_sub(shares)
            .ok_or(BankError::Underflow)?;

        Ok(())
    }

    pub fn borrow(&mut self, now: i64, amount: u64, position: &mut Position) -> Result<()> {
        require!(amount > 0, BankError::InvalidArguments);
        require!(self.total_deposited > 0, BankError::InvalidBankState);
        require!(self.total_deposit_shares > 0, BankError::InvalidBankState);

        self.accrue_interest(now)?;

        let shares = if self.total_borrow_shares == 0 {
            amount
        } else {
            mul_div_ceil(amount, self.total_borrow_shares, self.total_borrowed)?
        };

        require!(shares > 0, BankError::BorrowTooSmall);

        self.total_borrowed = self
            .total_borrowed
            .checked_add(amount)
            .ok_or(BankError::Overflow)?;
        self.total_borrow_shares = self
            .total_borrow_shares
            .checked_add(shares)
            .ok_or(BankError::Overflow)?;

        position.borrow_shares = position
            .borrow_shares
            .checked_add(shares)
            .ok_or(BankError::Overflow)?;

        Ok(())
    }

    pub fn repay(&mut self, now: i64, amount: u64, position: &mut Position) -> Result<u64> {
        require!(amount > 0, BankError::InvalidArguments);
        require!(self.total_borrowed > 0, BankError::InvalidBankState);
        require!(self.total_borrow_shares > 0, BankError::InvalidBankState);

        self.accrue_interest(now)?;

        let debt = mul_div_ceil(
            position.borrow_shares,
            self.total_borrowed,
            self.total_borrow_shares,
        )?;
        let repay_amount = amount.min(debt);

        let shares = if repay_amount == debt {
            position.borrow_shares
        } else {
            mul_div_floor(repay_amount, self.total_borrow_shares, self.total_borrowed)?
        };
        require!(shares > 0, BankError::RepayTooSmall);
        require!(shares <= position.borrow_shares, BankError::InvalidRepay);

        self.total_borrowed = self
            .total_borrowed
            .checked_sub(repay_amount)
            .ok_or(BankError::Underflow)?;
        self.total_borrow_shares = self
            .total_borrow_shares
            .checked_sub(shares)
            .ok_or(BankError::Underflow)?;

        position.borrow_shares = position
            .borrow_shares
            .checked_sub(shares)
            .ok_or(BankError::Underflow)?;

        Ok(repay_amount)
    }
}

#[account]
#[derive(InitSpace)]
pub struct UserAccount {
    #[max_len(10)]
    pub position: Vec<Position>,
    pub bump: u8,
}
impl UserAccount {
    pub fn position_mut(&mut self, bank: Pubkey) -> Result<&mut Position> {
        if let Some(i) = self
            .position
            .iter()
            .position(|position| position.bank == bank)
        {
            Ok(&mut self.position[i])
        } else {
            require!(self.position.len() < 10, BankError::TooManyPosition);
            self.position.push(Position {
                bank,
                deposit_shares: 0,
                borrow_shares: 0,
            });
            Ok(self.position.last_mut().unwrap())
        }
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, InitSpace)]
pub struct Position {
    pub bank: Pubkey,
    pub deposit_shares: u64,
    pub borrow_shares: u64,
}
