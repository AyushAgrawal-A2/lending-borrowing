use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{Mint, TokenAccount, TokenInterface},
};

use crate::{Bank, BANK_SEED};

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

pub fn handle_initialize_bank(ctx: Context<InitializeBank>) -> Result<()> {
    ctx.accounts.bank.set_inner(Bank {
        authority: ctx.accounts.authority.key(),
        total_deposited: 0,
        total_deposit_shares: 0,
        total_borrowed: 0,
        total_borrow_shares: 0,
        bump: ctx.bumps.bank,
    });
    Ok(())
}
