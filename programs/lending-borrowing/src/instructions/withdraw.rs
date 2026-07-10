use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{self, Mint, TokenAccount, TokenInterface},
};
use pyth_solana_receiver_sdk::price_update::PriceUpdateV2;

use crate::{Bank, BankError, HealthResult, UserAccount, BANK_SEED, USER_SEED};

#[derive(Accounts)]
pub struct Withdraw<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        mut,
        seeds = [BANK_SEED, mint.key().as_ref()],
        bump = bank.bump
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
        mut,
        seeds = [USER_SEED, user.key().as_ref()],
        bump
    )]
    pub user_account: Account<'info, UserAccount>,

    #[account(
        init_if_needed,
        payer = user,
        associated_token::mint = mint,
        associated_token::authority = user,
        associated_token::token_program = token_program
    )]
    pub user_ata: InterfaceAccount<'info, TokenAccount>,

    pub price_update: Account<'info, PriceUpdateV2>,

    pub associated_token_program: Program<'info, AssociatedToken>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handle_withdraw<'a>(ctx: Context<'a, Withdraw<'a>>, amount: u64) -> Result<()> {
    require!(
        amount <= ctx.accounts.vault.amount,
        BankError::InsufficientLiquidity
    );

    let clock = Clock::get()?;

    let position = ctx
        .accounts
        .user_account
        .position_mut(ctx.accounts.bank.key())?;
    ctx.accounts
        .bank
        .withdraw(clock.unix_timestamp, amount, position)?;

    let health = HealthResult::get_portfolio_health(
        &ctx.accounts.user_account,
        &[(
            ctx.accounts.bank.key(),
            &ctx.accounts.bank,
            &ctx.accounts.price_update,
        )],
        ctx.remaining_accounts,
        &clock,
    )?;
    require!(
        health.debt <= health.ltv_collateral,
        BankError::InsufficientCollateral
    );

    let mint_address = ctx.accounts.mint.key();
    let seeds = [BANK_SEED, mint_address.as_ref(), &[ctx.accounts.bank.bump]];
    token_interface::transfer_checked(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.key(),
            token_interface::TransferChecked {
                from: ctx.accounts.vault.to_account_info(),
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.user_ata.to_account_info(),
                authority: ctx.accounts.bank.to_account_info(),
            },
            &[&seeds],
        ),
        amount,
        ctx.accounts.mint.decimals,
    )?;

    Ok(())
}
