use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{Mint, TokenAccount, TokenInterface},
};
use pyth_solana_receiver_sdk::price_update::PriceUpdateV2;

use crate::{get_price, Bank, BankError, BANK_SEED, BPS_SCALE};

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

    pub price_update: Account<'info, PriceUpdateV2>,

    #[account(constraint = program.programdata_address()? == Some(program_data.key()) @ BankError::Unauthorized)]
    pub program: Program<'info, crate::program::LendingBorrowing>,

    #[account(constraint = program_data.upgrade_authority_address == Some(authority.key()) @ BankError::Unauthorized)]
    pub program_data: Account<'info, ProgramData>,

    pub associated_token_program: Program<'info, AssociatedToken>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handle_initialize_bank(
    ctx: Context<InitializeBank>,
    lending_rate_bps: u64,
    bank_interest_cut_bps: u64,
    feed_id: [u8; 32],
    ltv_bps: u64,
    liquidation_threshold_bps: u64,
    liquidation_bonus_bps: u64,
) -> Result<()> {
    require!(lending_rate_bps <= BPS_SCALE, BankError::InvalidArguments);
    require!(
        bank_interest_cut_bps <= BPS_SCALE,
        BankError::InvalidArguments
    );
    require!(ltv_bps <= BPS_SCALE, BankError::InvalidArguments);
    require!(
        liquidation_threshold_bps <= BPS_SCALE,
        BankError::InvalidArguments
    );
    require!(
        liquidation_bonus_bps <= BPS_SCALE,
        BankError::InvalidArguments
    );
    require!(
        ltv_bps < liquidation_threshold_bps,
        BankError::InvalidArguments
    );

    let clock = Clock::get()?;

    // The feed must resolve against the provided price update account: this proves
    // the feed id exists, is live (fresh, positive price, bounded confidence), and
    // that the caller wired the right oracle for it.
    get_price(&ctx.accounts.price_update, &clock, &feed_id)?;

    ctx.accounts.bank.set_inner(Bank {
        authority: ctx.accounts.authority.key(),
        mint_decimals: ctx.accounts.mint.decimals,
        total_deposited: 0,
        total_deposit_shares: 0,
        total_borrowed: 0,
        total_borrow_shares: 0,
        lending_rate_bps,
        total_bank_cut: 0,
        bank_interest_cut_bps,
        last_update: clock.unix_timestamp,
        feed_id,
        ltv_bps,
        liquidation_threshold_bps,
        liquidation_bonus_bps,
        bump: ctx.bumps.bank,
    });
    Ok(())
}
