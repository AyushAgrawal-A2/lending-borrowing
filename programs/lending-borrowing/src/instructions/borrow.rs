use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{self, Mint, TokenAccount, TokenInterface},
};

use crate::{Bank, BankError, BorrowAccount, BANK_SEED, BORROW_SEED};

#[derive(Accounts)]
pub struct Borrow<'info> {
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
        init_if_needed,
        payer = borrower,
        space = 8 + BorrowAccount::INIT_SPACE,
        seeds = [BORROW_SEED, mint.key().as_ref(), borrower.key().as_ref()],
        bump
    )]
    pub borrower_account: Account<'info, BorrowAccount>,

    #[account(
        init_if_needed,
        payer = borrower,
        associated_token::mint = mint,
        associated_token::authority = borrower,
        associated_token::token_program = token_program
    )]
    pub borrower_ata: InterfaceAccount<'info, TokenAccount>,

    pub associated_token_program: Program<'info, AssociatedToken>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handle_borrow(ctx: Context<Borrow>, amount: u64) -> Result<()> {
    require!(
        amount <= ctx.accounts.vault.amount,
        BankError::InsufficientLiquidity
    );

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
        amount,
        ctx.accounts.mint.decimals,
    )?;

    ctx.accounts.borrower_account.bump = ctx.bumps.borrower_account;

    let now = Clock::get()?.unix_timestamp;

    ctx.accounts
        .bank
        .borrow(now, amount, &mut ctx.accounts.borrower_account)?;

    Ok(())
}
