pub mod constants;
pub mod error;
pub mod health;
pub mod helpers;
pub mod instructions;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use error::*;
pub use health::*;
pub use helpers::*;
pub use instructions::*;
pub use state::*;

declare_id!("7mc9wGJUwF4Fc89EL3rc5etnFrY3WWzb6pPSmfSBxA9e");

#[program]
pub mod lending_borrowing {
    use super::*;

    pub fn initialize_bank(
        ctx: Context<InitializeBank>,
        lending_rate_bps: u64,
        bank_interest_cut_bps: u64,
        feed_id: [u8; 32],
        ltv_bps: u64,
        liquidation_threshold_bps: u64,
        liquidation_bonus_bps: u64,
    ) -> Result<()> {
        crate::instructions::initialize_bank::handle_initialize_bank(
            ctx,
            lending_rate_bps,
            bank_interest_cut_bps,
            feed_id,
            ltv_bps,
            liquidation_threshold_bps,
            liquidation_bonus_bps,
        )
    }

    pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
        crate::instructions::deposit::handle_deposit(ctx, amount)
    }

    pub fn withdraw<'a>(ctx: Context<'a, Withdraw<'a>>, amount: u64) -> Result<()> {
        crate::instructions::withdraw::handle_withdraw(ctx, amount)
    }

    pub fn borrow<'a>(ctx: Context<'a, Borrow<'a>>, amount: u64) -> Result<()> {
        crate::instructions::borrow::handle_borrow(ctx, amount)
    }

    pub fn repay(ctx: Context<Repay>, amount: u64) -> Result<()> {
        crate::instructions::repay::handle_repay(ctx, amount)
    }

    pub fn liquidate<'a>(ctx: Context<'a, Liquidate<'a>>, repay_amount: u64) -> Result<()> {
        crate::instructions::liquidate::handle_liquidate(ctx, repay_amount)
    }

    pub fn withdraw_bank_cut(ctx: Context<WithdrawBankCut>, amount: u64) -> Result<()> {
        crate::instructions::withdraw_bank_cut::handle_withdraw_bank_cut(ctx, amount)
    }
}
