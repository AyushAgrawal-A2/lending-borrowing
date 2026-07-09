use anchor_lang::prelude::*;

use crate::{mul_div_ceil, mul_div_floor, BankError, BPS_SCALE, SECONDS_PER_YEAR};

#[account]
#[derive(InitSpace)]
pub struct Bank {
    pub authority: Pubkey,
    pub total_deposited: u64,
    pub total_deposit_shares: u64,
    pub total_borrowed: u64,
    pub total_borrow_shares: u64,
    pub total_bank_cut: u64,
    pub lending_rate_bps: u64,
    pub bank_interest_cut_bps: u64,
    pub last_update: i64,
    pub bump: u8,
}
impl Bank {
    fn accrue_interest(&mut self, now: i64) -> Result<()> {
        if self.total_borrowed == 0 || now <= self.last_update {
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

    pub fn deposit(
        &mut self,
        now: i64,
        amount: u64,
        depositor_account: &mut DepositAccount,
    ) -> Result<()> {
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

        depositor_account.shares = depositor_account
            .shares
            .checked_add(shares)
            .ok_or(BankError::Overflow)?;
        Ok(())
    }

    pub fn withdraw(
        &mut self,
        now: i64,
        amount: u64,
        depositor_account: &mut DepositAccount,
    ) -> Result<()> {
        require!(self.total_deposited > 0, BankError::InvalidBankState);
        require!(self.total_deposit_shares > 0, BankError::InvalidBankState);

        self.accrue_interest(now)?;

        require!(
            amount > 0 && amount <= self.total_deposited,
            BankError::InvalidArguments
        );

        let shares = mul_div_ceil(amount, self.total_deposit_shares, self.total_deposited)?;
        require!(shares > 0, BankError::WithdrawalTooSmall);
        require!(
            shares <= depositor_account.shares,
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

        depositor_account.shares = depositor_account
            .shares
            .checked_sub(shares)
            .ok_or(BankError::Underflow)?;

        Ok(())
    }
}

#[account]
#[derive(InitSpace)]
pub struct DepositAccount {
    pub shares: u64,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct BorrowAccount {
    pub shares: u64,
    pub bump: u8,
}
