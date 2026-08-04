# lending-borrowing

Over-collateralized multi-asset lending: one `Bank` per SPL mint, share-based deposit/borrow
accounting, cross-margin health checks over the user's whole portfolio, Pyth pull-oracle pricing,
and permissionless partial liquidation. A learning build of the Aave-style core, written to get
the accrual, rounding, and health maths right — not to be deployed.

Anchor workspace: `anchor-lang` 1.1.2 (`init-if-needed`), `anchor-spl` 1.1.2,
`pyth-solana-receiver-sdk` 2.0.0, Rust 1.96.0, with `litesvm` 0.13.1 + `litesvm-token` for tests.
The release profile sets `overflow-checks = true`, `lto = "fat"`, `codegen-units = 1`, so
arithmetic that escapes the explicit `checked_*` calls aborts instead of wrapping.

Program ID: `7mc9wGJUwF4Fc89EL3rc5etnFrY3WWzb6pPSmfSBxA9e`

## Accounts

| Account | Seeds | Space |
|---------|-------|-------|
| `Bank` (one per mint) | `["bank", mint]` | 8 + 154 |
| `UserAccount` (one per wallet) | `["user", user]` | 8 + 485 |
| vault | ATA owned by the bank PDA | — |

`Bank`: `authority`, `mint_decimals`, `total_deposited`/`total_deposit_shares`,
`total_borrowed`/`total_borrow_shares`, `lending_rate_bps`, `total_bank_cut`,
`bank_interest_cut_bps`, `last_update`, `feed_id`, `ltv_bps`, `liquidation_threshold_bps`,
`liquidation_bonus_bps`, `bump`. `UserAccount` holds up to 10
`Position { bank, deposit_shares, borrow_shares }` entries, appended on first use of a bank and
never removed.

## Instructions

| Instruction | Notes |
|---|---|
| `initialize_bank(lending_rate_bps, bank_interest_cut_bps, feed_id, ltv_bps, liquidation_threshold_bps, liquidation_bonus_bps)` | Restricted to the program's upgrade authority: the signer is checked against `ProgramData.upgrade_authority_address` via the `program` + `program_data` accounts. `feed_id` must resolve against the `price_update` account passed in, through the same freshness/confidence gate as every later read, so a bank cannot be created pointing at a dead or mismatched feed. Every bps ≤ 10 000 and `ltv < liquidation_threshold`. Creates the bank and its vault ATA; the signer becomes `Bank.authority`. |
| `deposit(amount)` | Credits shares for what the vault actually received (balance delta after `reload()`). |
| `withdraw(amount)` | Burns shares (ceil), full-portfolio health check, then pays out signed by the bank PDA. |
| `borrow(amount)` | Mints borrow shares (ceil), health check, pays out from the vault. |
| `repay(amount)` | Delta-measured transfer in; repays up to the position's debt and refunds any excess. |
| `liquidate(repay_amount)` | Permissionless; see below. |
| `withdraw_bank_cut(amount)` | `Bank.authority` only. Accrues interest, then pays out up to `total_bank_cut` (and no more than the vault holds) to the authority's ATA, decrementing `total_bank_cut`. |

`withdraw`, `borrow`, and `liquidate` price the named bank(s) directly and every other bank the
user has a position in from `remaining_accounts`, passed as `[bank, price_update]` pairs. Those
banks are deserialized through `Account::try_from` (owner + discriminator checked) and have
interest accrued on the in-memory copy before valuation. A position whose pair is missing is a
`MissingAccount` error, never silently skipped.

## Interest and rounding

Simple (non-compounding) interest, accrued lazily on every instruction that touches a bank:

```
interest = total_borrowed * lending_rate_bps * dt / (10_000 * SECONDS_PER_YEAR)   // floor, 365d year
```

`bank_interest_cut_bps` of it goes to `total_bank_cut`, which the bank authority collects
through `withdraw_bank_cut`; the remainder is added to `total_deposited`, which is what makes
deposit shares appreciate. Share rounding always favors the pool: deposit mints floor, withdraw
burns ceil, borrow mints ceil, repay burns floor (exact on full close).

## Health

Values are normalized to 6 decimals: `value = amount * price * 10^(expo - mint_decimals + 6)`.
Deposit amounts convert from shares with floor and are weighted by `ltv_bps` (borrow limit) and
by `liquidation_threshold_bps` (liquidation trigger); debt amounts convert with ceil. `borrow`
and `withdraw` require `debt <= ltv_collateral` after the action; a position is liquidatable
when `debt > liq_collateral`. Prices are Pyth `PriceUpdateV2`, matched against the bank's
`feed_id`, no older than 60 s, `price > 0`, confidence ≤ 2 % of price (`MAX_CONF_BPS = 200`).

## Liquidation

Close factor 50 % (`CLOSE_FACTOR_BPS = 5_000`): a single call repays at most half of the
borrower's debt in the debt bank. The liquidator seizes collateral worth
`repay_value * (1 + liquidation_bonus_bps / 10_000)`, converted at oracle prices into deposit
shares (floor) and capped at the borrower's shares — a liquidation can never seize more
collateral than the borrower has. Seized shares move to the liquidator's own `UserAccount` —
cashing out is a normal `withdraw`, which runs its own health check. Debt bank and collateral
bank must differ.

If a liquidation exhausts the borrower's last collateral shares while debt remains in the debt
bank, that remainder is unrecoverable by any future liquidation, so it is written off in the
same call: the borrower's remaining borrow shares are cancelled and the shortfall is socialized
across the debt bank's depositors (`total_deposited` is reduced, floored at zero), instead of
leaving unbacked debt inflating the borrow index.

## Scope

Rates are fixed per bank — there is no utilization-based rate curve, borrow cap, pause switch,
or post-init parameter update.

## Build and test

The LiteSVM test loads `target/deploy/lending_borrowing.so`, so build the program first:

```bash
anchor build   # or: cargo build-sbf
cargo test
```

`test_deposit_borrow_health_gate` covers: `initialize_bank` rejected for a signer that is not
the upgrade authority and accepted for one that is, deposit share accounting, a borrow past the
LTV limit failing the health gate, and a borrow inside it paying out.
