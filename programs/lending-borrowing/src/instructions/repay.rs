use anchor_lang::prelude::*;
use anchor_spl::token_interface::{self, Mint, TokenAccount, TokenInterface};

use crate::{Bank, BankError, BorrowAccount, BANK_SEED, BORROW_SEED};

#[derive(Accounts)]
pub struct Repay<'info> {
    #[account(mut)]
    pub borrower: Signer<'info>,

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
        seeds = [BORROW_SEED, mint.key().as_ref(), borrower.key().as_ref()],
        bump
    )]
    pub borrower_account: Account<'info, BorrowAccount>,

    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = borrower,
        associated_token::token_program = token_program
    )]
    pub borrower_ata: InterfaceAccount<'info, TokenAccount>,

    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handle_repay(ctx: Context<Repay>, amount: u64) -> Result<()> {
    require!(amount > 0, BankError::InvalidArguments);

    let before_vault_balance = ctx.accounts.vault.amount;
    token_interface::transfer_checked(
        CpiContext::new(
            ctx.accounts.token_program.key(),
            token_interface::TransferChecked {
                from: ctx.accounts.borrower_ata.to_account_info(),
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
                authority: ctx.accounts.borrower.to_account_info(),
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

    let repay_amount =
        ctx.accounts
            .bank
            .repay(now, amount_received, &mut ctx.accounts.borrower_account)?;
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
                    to: ctx.accounts.borrower_ata.to_account_info(),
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
