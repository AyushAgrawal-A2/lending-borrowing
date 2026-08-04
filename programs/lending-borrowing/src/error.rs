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
    #[msg("InsufficientLiquidity")]
    InsufficientLiquidity,
    #[msg("Borrow too small")]
    BorrowTooSmall,
    #[msg("Repay too small")]
    RepayTooSmall,
    #[msg("Invalid repay")]
    InvalidRepay,
    #[msg("Invalid price")]
    InvalidPrice,
    #[msg("Unreliable price")]
    UnreliablePrice,
    #[msg("Too many position")]
    TooManyPosition,
    #[msg("Missing account")]
    MissingAccount,
    #[msg("Insufficient collateral")]
    InsufficientCollateral,
    #[msg("Position is healthy")]
    HealthyPosition,
    #[msg("Unauthorized")]
    Unauthorized,
}
