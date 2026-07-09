use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{Mint, TokenAccount, TokenInterface},
};

use crate::{Bank, BankError, BANK_SEED, BPS_SCALE};

#[derive(Accounts)]
pub struct InitializeBank<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        init,
        payer = authority,
        space = 8 + Bank::INIT_SPACE,
        seeds = [BANK_SEED, mint.key().as_ref()],
        bump
    )]
    pub bank: Account<'info, Bank>,

    #[account(
        init,
        payer = authority,
        associated_token::mint = mint,
        associated_token::authority = bank,
        associated_token::token_program = token_program
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,

    pub associated_token_program: Program<'info, AssociatedToken>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handle_initialize_bank(
    ctx: Context<InitializeBank>,
    lending_rate_bps: u64,
    bank_interest_cut_bps: u64,
) -> Result<()> {
    require!(lending_rate_bps <= BPS_SCALE, BankError::InvalidArguments);
    require!(
        bank_interest_cut_bps <= BPS_SCALE,
        BankError::InvalidArguments
    );

    ctx.accounts.bank.set_inner(Bank {
        authority: ctx.accounts.authority.key(),
        total_deposited: 0,
        total_deposit_shares: 0,
        total_borrowed: 0,
        total_borrow_shares: 0,
        total_bank_cut: 0,
        lending_rate_bps,
        bank_interest_cut_bps,
        last_update: Clock::get()?.unix_timestamp,
        bump: ctx.bumps.bank,
    });
    Ok(())
}
