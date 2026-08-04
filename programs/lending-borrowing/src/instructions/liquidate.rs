use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{self, Mint, TokenAccount, TokenInterface},
};
use pyth_solana_receiver_sdk::price_update::PriceUpdateV2;

use crate::{
    get_price, mul_div_ceil, mul_div_floor, token_value, value_to_token, Bank, BankError,
    HealthResult, UserAccount, BANK_SEED, BPS_SCALE, CLOSE_FACTOR_BPS, USER_SEED,
};

#[derive(Accounts)]
pub struct Liquidate<'info> {
    #[account(mut)]
    pub liquidator: Signer<'info>,

    /// CHECK: seeds in borrower account pda
    pub borrower: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [USER_SEED, borrower.key().as_ref()],
        bump = borrower_account.bump
    )]
    pub borrower_account: Box<Account<'info, UserAccount>>,

    pub debt_mint: InterfaceAccount<'info, Mint>,

    #[account(
        mut,
        seeds = [BANK_SEED, debt_mint.key().as_ref()],
        bump = debt_bank.bump
    )]
    pub debt_bank: Box<Account<'info, Bank>>,

    #[account(
        mut,
        associated_token::mint = debt_mint,
        associated_token::authority = debt_bank,
        associated_token::token_program = token_program
    )]
    pub debt_vault: InterfaceAccount<'info, TokenAccount>,

    pub debt_price_update: Box<Account<'info, PriceUpdateV2>>,

    #[account(
        mut,
        associated_token::mint = debt_mint,
        associated_token::authority = liquidator,
        associated_token::token_program = token_program
    )]
    pub liquidator_debt_ata: InterfaceAccount<'info, TokenAccount>,

    pub collateral_mint: InterfaceAccount<'info, Mint>,

    #[account(
        mut,
        seeds = [BANK_SEED, collateral_mint.key().as_ref()],
        bump = collateral_bank.bump
    )]
    pub collateral_bank: Box<Account<'info, Bank>>,

    pub collateral_price_update: Box<Account<'info, PriceUpdateV2>>,

    #[account(
        init_if_needed,
        payer = liquidator,
        space = 8 + UserAccount::INIT_SPACE,
        seeds = [USER_SEED, liquidator.key().as_ref()],
        bump
    )]
    pub liquidator_account: Box<Account<'info, UserAccount>>,

    pub associated_token_program: Program<'info, AssociatedToken>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handle_liquidate<'a>(ctx: Context<'a, Liquidate<'a>>, repay_amount: u64) -> Result<()> {
    require!(repay_amount > 0, BankError::InvalidArguments);

    let clock = Clock::get()?;

    let debt_bank_key = ctx.accounts.debt_bank.key();
    let collateral_bank_key = ctx.accounts.collateral_bank.key();
    require!(
        debt_bank_key != collateral_bank_key,
        BankError::InvalidArguments
    );

    ctx.accounts
        .debt_bank
        .accrue_interest(clock.unix_timestamp)?;
    ctx.accounts
        .collateral_bank
        .accrue_interest(clock.unix_timestamp)?;

    let health = HealthResult::get_portfolio_health(
        &ctx.accounts.borrower_account,
        &[
            (
                debt_bank_key,
                &ctx.accounts.debt_bank,
                &ctx.accounts.debt_price_update,
            ),
            (
                collateral_bank_key,
                &ctx.accounts.collateral_bank,
                &ctx.accounts.collateral_price_update,
            ),
        ],
        ctx.remaining_accounts,
        &clock,
    )?;
    require!(
        health.debt > health.liq_collateral,
        BankError::HealthyPosition
    );

    let (debt_price, debt_expo) = get_price(
        &ctx.accounts.debt_price_update,
        &clock,
        &ctx.accounts.debt_bank.feed_id,
    )?;
    let (coll_price, coll_expo) = get_price(
        &ctx.accounts.collateral_price_update,
        &clock,
        &ctx.accounts.collateral_bank.feed_id,
    )?;

    let borrower_borrow_shares = ctx
        .accounts
        .borrower_account
        .position
        .iter()
        .find(|p| p.bank == debt_bank_key)
        .map(|p| p.borrow_shares)
        .unwrap_or(0);
    require!(borrower_borrow_shares > 0, BankError::InvalidArguments);

    let debt = mul_div_ceil(
        borrower_borrow_shares,
        ctx.accounts.debt_bank.total_borrowed,
        ctx.accounts.debt_bank.total_borrow_shares,
    )?;
    let max_repay = mul_div_floor(debt, CLOSE_FACTOR_BPS, BPS_SCALE)?;
    let repay_cap = repay_amount.min(max_repay);
    require!(repay_cap > 0, BankError::RepayTooSmall);

    let before = ctx.accounts.debt_vault.amount;
    token_interface::transfer_checked(
        CpiContext::new(
            ctx.accounts.token_program.key(),
            token_interface::TransferChecked {
                from: ctx.accounts.liquidator_debt_ata.to_account_info(),
                mint: ctx.accounts.debt_mint.to_account_info(),
                to: ctx.accounts.debt_vault.to_account_info(),
                authority: ctx.accounts.liquidator.to_account_info(),
            },
        ),
        repay_cap,
        ctx.accounts.debt_mint.decimals,
    )?;
    ctx.accounts.debt_vault.reload()?;
    let received = ctx
        .accounts
        .debt_vault
        .amount
        .checked_sub(before)
        .ok_or(BankError::Underflow)?;

    let borrower_debt_position = ctx.accounts.borrower_account.position_mut(debt_bank_key)?;
    ctx.accounts
        .debt_bank
        .repay(clock.unix_timestamp, received, borrower_debt_position)?;

    let repay_value = token_value(
        received,
        ctx.accounts.debt_bank.mint_decimals,
        debt_price,
        debt_expo,
    )?;
    let seize_value = repay_value
        .checked_mul((BPS_SCALE + ctx.accounts.collateral_bank.liquidation_bonus_bps) as u128)
        .ok_or(BankError::Overflow)?
        / (BPS_SCALE as u128);
    let seize_amount = value_to_token(
        seize_value,
        ctx.accounts.collateral_bank.mint_decimals,
        coll_price,
        coll_expo,
    )?;
    let mut seize_shares = mul_div_floor(
        seize_amount,
        ctx.accounts.collateral_bank.total_deposit_shares,
        ctx.accounts.collateral_bank.total_deposited,
    )?;

    let borrower_deposit_shares = ctx
        .accounts
        .borrower_account
        .position
        .iter()
        .find(|p| p.bank == collateral_bank_key)
        .map(|p| p.deposit_shares)
        .unwrap_or(0);
    require!(
        borrower_deposit_shares > 0,
        BankError::InsufficientCollateral
    );
    if seize_shares > borrower_deposit_shares {
        seize_shares = borrower_deposit_shares;
    }
    require!(seize_shares > 0, BankError::InsufficientCollateral);

    let borrower_collateral_position = ctx
        .accounts
        .borrower_account
        .position_mut(collateral_bank_key)?;
    borrower_collateral_position.deposit_shares = borrower_collateral_position
        .deposit_shares
        .checked_sub(seize_shares)
        .ok_or(BankError::Underflow)?;

    ctx.accounts.liquidator_account.bump = ctx.bumps.liquidator_account;
    let liquidator_collateral_position = ctx
        .accounts
        .liquidator_account
        .position_mut(collateral_bank_key)?;
    liquidator_collateral_position.deposit_shares = liquidator_collateral_position
        .deposit_shares
        .checked_add(seize_shares)
        .ok_or(BankError::Overflow)?;

    // Bad-debt floor: if the borrower has no collateral left in any position, the
    // rest of their debt in this bank can never be recovered by liquidation. Write
    // it off against the debt bank's depositors instead of leaving unbacked debt on
    // the books (which would inflate the borrow index for everyone else forever).
    let has_collateral_left = ctx
        .accounts
        .borrower_account
        .position
        .iter()
        .any(|p| p.deposit_shares > 0);
    if !has_collateral_left {
        let debt_bank = &mut ctx.accounts.debt_bank;
        let borrower_debt_position = ctx.accounts.borrower_account.position_mut(debt_bank_key)?;
        let bad_shares = borrower_debt_position.borrow_shares;
        if bad_shares > 0 {
            let bad_debt = mul_div_ceil(
                bad_shares,
                debt_bank.total_borrowed,
                debt_bank.total_borrow_shares,
            )?
            .min(debt_bank.total_borrowed);

            borrower_debt_position.borrow_shares = 0;
            debt_bank.total_borrow_shares = debt_bank
                .total_borrow_shares
                .checked_sub(bad_shares)
                .ok_or(BankError::Underflow)?;
            debt_bank.total_borrowed = debt_bank
                .total_borrowed
                .checked_sub(bad_debt)
                .ok_or(BankError::Underflow)?;
            // Socialize the shortfall across the debt bank's depositors, floored at
            // zero so the write-off itself can never underflow.
            debt_bank.total_deposited = debt_bank.total_deposited.saturating_sub(bad_debt);
        }
    }

    Ok(())
}
