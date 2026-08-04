use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{self, Mint, TokenAccount, TokenInterface},
};

use crate::{Bank, BankError, BANK_SEED};

#[derive(Accounts)]
pub struct WithdrawBankCut<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        mut,
        seeds = [BANK_SEED, mint.key().as_ref()],
        bump = bank.bump,
        constraint = bank.authority == authority.key() @ BankError::Unauthorized
    )]
    pub bank: Account<'info, Bank>,

    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = bank,
        associated_token::token_program = token_program
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,

    #[account(
        init_if_needed,
        payer = authority,
        associated_token::mint = mint,
        associated_token::authority = authority,
        associated_token::token_program = token_program
    )]
    pub authority_ata: InterfaceAccount<'info, TokenAccount>,

    pub associated_token_program: Program<'info, AssociatedToken>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handle_withdraw_bank_cut(ctx: Context<WithdrawBankCut>, amount: u64) -> Result<()> {
    require!(amount > 0, BankError::InvalidArguments);

    let now = Clock::get()?.unix_timestamp;
    ctx.accounts.bank.accrue_interest(now)?;

    require!(
        amount <= ctx.accounts.bank.total_bank_cut,
        BankError::InvalidArguments
    );
    require!(
        amount <= ctx.accounts.vault.amount,
        BankError::InsufficientLiquidity
    );

    ctx.accounts.bank.total_bank_cut = ctx
        .accounts
        .bank
        .total_bank_cut
        .checked_sub(amount)
        .ok_or(BankError::Underflow)?;

    let mint_address = ctx.accounts.mint.key();
    let seeds = [BANK_SEED, mint_address.as_ref(), &[ctx.accounts.bank.bump]];
    token_interface::transfer_checked(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.key(),
            token_interface::TransferChecked {
                from: ctx.accounts.vault.to_account_info(),
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.authority_ata.to_account_info(),
                authority: ctx.accounts.bank.to_account_info(),
            },
            &[&seeds],
        ),
        amount,
        ctx.accounts.mint.decimals,
    )?;

    Ok(())
}
