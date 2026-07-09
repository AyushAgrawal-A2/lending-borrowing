use anchor_lang::prelude::*;

#[error_code]
pub enum BankError {
    #[msg("Divide by zero")]
    DivideByZero,
    #[msg("Overflow")]
    Overflow,
    #[msg("Underflow")]
    Underflow,
    #[msg("Invalid bank state")]
    InvalidBankState,
    #[msg("Invalid arguments")]
    InvalidArguments,
    #[msg("Deposit too small")]
    DepositTooSmall,
    #[msg("Withdrawal too small")]
    WithdrawalTooSmall,
    #[msg("Invalid withdrawal")]
    InvalidWithdrawal,
}
