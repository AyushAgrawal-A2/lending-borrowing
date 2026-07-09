use anchor_lang::prelude::*;

use crate::{mul_div_ceil, mul_div_floor, BankError};

#[account]
#[derive(InitSpace)]
pub struct Bank {
    pub authority: Pubkey,
    pub total_deposited: u64,
    pub total_deposit_shares: u64,
    pub total_borrowed: u64,
    pub total_borrow_shares: u64,
    pub bump: u8,
}
impl Bank {
    pub fn deposit(&mut self, amount: u64, depositor_account: &mut DepositAccount) -> Result<()> {
        require!(amount > 0, BankError::InvalidArguments);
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

    pub fn withdraw(&mut self, amount: u64, depositor_account: &mut DepositAccount) -> Result<()> {
        require!(self.total_deposited > 0, BankError::InvalidBankState);
        require!(self.total_deposit_shares > 0, BankError::InvalidBankState);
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
