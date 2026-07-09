use anchor_lang::prelude::*;
use anchor_spl::token_interface::{self, Mint, TokenAccount, TokenInterface};

use crate::{Bank, BankError, UserAccount, BANK_SEED, USER_SEED};

#[derive(Accounts)]
pub struct Repay<'info> {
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
        mut,
        associated_token::mint = mint,
        associated_token::authority = user,
        associated_token::token_program = token_program
    )]
    pub user_ata: InterfaceAccount<'info, TokenAccount>,

    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handle_repay(ctx: Context<Repay>, amount: u64) -> Result<()> {
    require!(amount > 0, BankError::InvalidArguments);

    let before_vault_balance = ctx.accounts.vault.amount;
    token_interface::transfer_checked(
        CpiContext::new(
            ctx.accounts.token_program.key(),
            token_interface::TransferChecked {
                from: ctx.accounts.user_ata.to_account_info(),
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        amount,
        ctx.accounts.mint.decimals,
    )?;
    ctx.accounts.vault.reload()?;
    let amount_received = ctx
        .accounts
        .vault
        .amount
        .checked_sub(before_vault_balance)
        .ok_or(BankError::Underflow)?;

    let now = Clock::get()?.unix_timestamp;

    let position = ctx
        .accounts
        .user_account
        .position_mut(ctx.accounts.bank.key())?;
    let repay_amount = ctx.accounts.bank.repay(now, amount_received, position)?;
    if amount_received > repay_amount {
        let extra_repay_amount = amount_received
            .checked_sub(repay_amount)
            .ok_or(BankError::Underflow)?;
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
            extra_repay_amount,
            ctx.accounts.mint.decimals,
        )?;
    }

    Ok(())
}
