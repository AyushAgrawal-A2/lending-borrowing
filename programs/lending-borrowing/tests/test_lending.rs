use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{
            bpf_loader_upgradeable, clock::Clock, instruction::Instruction, system_program,
        },
        AccountDeserialize, AccountSerialize, InstructionData, ToAccountMetas,
    },
    anchor_spl::{
        associated_token::{self, get_associated_token_address_with_program_id},
        token,
    },
    lending_borrowing::{Bank, BANK_SEED, USER_SEED},
    litesvm::LiteSVM,
    litesvm_token::{
        get_spl_account, spl_token::state::Account as SplAccount, CreateAssociatedTokenAccount,
        CreateMint, MintTo,
    },
    pyth_solana_receiver_sdk::price_update::{PriceUpdateV2, VerificationLevel},
    solana_account::Account,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

const FEED_ID: [u8; 32] = [7u8; 32];

fn send_tx(
    svm: &mut LiteSVM,
    instruction: Instruction,
    payer: &Keypair,
) -> std::result::Result<(), ()> {
    let blockhash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[instruction], Some(&payer.pubkey()), &blockhash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[payer]).unwrap();
    let res = svm.send_transaction(tx).map(|_| ()).map_err(|_| ());
    svm.expire_blockhash();
    res
}

/// Overwrite the programdata metadata litesvm wrote (upgrade authority `None`)
/// so the program has `authority` as its upgrade authority.
/// bincode layout of `UpgradeableLoaderState::ProgramData`:
/// u32 variant tag (3) | u64 slot | u8 Option tag (1) | 32-byte authority.
fn set_upgrade_authority(svm: &mut LiteSVM, program_id: &Pubkey, authority: &Pubkey) {
    let (programdata_address, _) =
        Pubkey::find_program_address(&[program_id.as_ref()], &bpf_loader_upgradeable::ID);
    let mut account = svm.get_account(&programdata_address).unwrap();
    let slot = svm.get_sysvar::<Clock>().slot;
    let mut meta = Vec::with_capacity(45);
    meta.extend_from_slice(&3u32.to_le_bytes());
    meta.extend_from_slice(&slot.to_le_bytes());
    meta.push(1);
    meta.extend_from_slice(authority.as_ref());
    account.data[..45].copy_from_slice(&meta);
    svm.set_account(programdata_address, account).unwrap();
}

/// Write a synthetic, fully verified Pyth `PriceUpdateV2` account owned by the
/// Pyth receiver program. Price is `price * 10^expo` USD per whole token.
fn write_price_update(svm: &mut LiteSVM, address: Pubkey, price: i64, expo: i32) {
    let clock = svm.get_sysvar::<Clock>();
    let update = PriceUpdateV2 {
        write_authority: Pubkey::default(),
        verification_level: VerificationLevel::Full,
        price_message: pyth_solana_receiver_sdk::price_update::PriceFeedMessage {
            feed_id: FEED_ID,
            price,
            conf: 1_000,
            exponent: expo,
            publish_time: clock.unix_timestamp,
            prev_publish_time: clock.unix_timestamp,
            ema_price: price,
            ema_conf: 1_000,
        },
        posted_slot: clock.slot,
    };
    let mut data = Vec::new();
    update.try_serialize(&mut data).unwrap();
    svm.set_account(
        address,
        Account {
            lamports: 10_000_000,
            data,
            owner: pyth_solana_receiver_sdk::ID,
            executable: false,
            rent_epoch: 0,
        },
    )
    .unwrap();
}

#[test]
fn test_deposit_borrow_health_gate() {
    let program_id = lending_borrowing::id();
    let mut svm = LiteSVM::new();
    let bytes = include_bytes!(concat!(
        env!("CARGO_TARGET_TMPDIR"),
        "/../deploy/lending_borrowing.so"
    ));
    svm.add_program(program_id, bytes).unwrap();

    let admin = Keypair::new();
    let mallory = Keypair::new();
    let user = Keypair::new();
    for kp in [&admin, &mallory, &user] {
        svm.airdrop(&kp.pubkey(), 10_000_000_000).unwrap();
    }

    set_upgrade_authority(&mut svm, &program_id, &admin.pubkey());

    // $1.00 at exponent -8.
    let price_update = Pubkey::new_unique();
    write_price_update(&mut svm, price_update, 100_000_000, -8);

    let mint = CreateMint::new(&mut svm, &admin)
        .authority(&admin.pubkey())
        .decimals(6)
        .send()
        .unwrap();

    let (bank, _) = Pubkey::find_program_address(&[BANK_SEED, mint.as_ref()], &program_id);
    let vault = get_associated_token_address_with_program_id(&bank, &mint, &token::ID);
    let (programdata_address, _) =
        Pubkey::find_program_address(&[program_id.as_ref()], &bpf_loader_upgradeable::ID);

    let init_bank_data = lending_borrowing::instruction::InitializeBank {
        lending_rate_bps: 1_000,
        bank_interest_cut_bps: 1_000,
        feed_id: FEED_ID,
        ltv_bps: 5_000,
        liquidation_threshold_bps: 8_000,
        liquidation_bonus_bps: 500,
    }
    .data();

    // A signer who is not the upgrade authority cannot create a bank.
    let instruction = Instruction::new_with_bytes(
        program_id,
        &init_bank_data,
        lending_borrowing::accounts::InitializeBank {
            authority: mallory.pubkey(),
            mint,
            bank,
            vault,
            price_update,
            program: program_id,
            program_data: programdata_address,
            associated_token_program: associated_token::ID,
            token_program: token::ID,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    );
    assert!(send_tx(&mut svm, instruction, &mallory).is_err());

    // The upgrade authority can.
    let instruction = Instruction::new_with_bytes(
        program_id,
        &init_bank_data,
        lending_borrowing::accounts::InitializeBank {
            authority: admin.pubkey(),
            mint,
            bank,
            vault,
            price_update,
            program: program_id,
            program_data: programdata_address,
            associated_token_program: associated_token::ID,
            token_program: token::ID,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    );
    send_tx(&mut svm, instruction, &admin).unwrap();

    let bank_account = svm.get_account(&bank).unwrap();
    let bank_state = Bank::try_deserialize(&mut bank_account.data.as_slice()).unwrap();
    assert_eq!(bank_state.authority, admin.pubkey());
    assert_eq!(bank_state.feed_id, FEED_ID);

    // Fund the user and deposit 1_000 tokens.
    let deposit_amount = 1_000_000_000u64; // 1_000.000000
    let user_ata = CreateAssociatedTokenAccount::new(&mut svm, &user, &mint)
        .owner(&user.pubkey())
        .send()
        .unwrap();
    MintTo::new(&mut svm, &admin, &mint, &user_ata, deposit_amount)
        .owner(&admin)
        .send()
        .unwrap();

    let (user_account, _) =
        Pubkey::find_program_address(&[USER_SEED, user.pubkey().as_ref()], &program_id);

    let instruction = Instruction::new_with_bytes(
        program_id,
        &lending_borrowing::instruction::Deposit {
            amount: deposit_amount,
        }
        .data(),
        lending_borrowing::accounts::Deposit {
            user: user.pubkey(),
            mint,
            bank,
            vault,
            user_account,
            user_ata,
            token_program: token::ID,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    );
    send_tx(&mut svm, instruction, &user).unwrap();

    let bank_account = svm.get_account(&bank).unwrap();
    let bank_state = Bank::try_deserialize(&mut bank_account.data.as_slice()).unwrap();
    assert_eq!(bank_state.total_deposited, deposit_amount);
    assert_eq!(bank_state.total_deposit_shares, deposit_amount);

    let borrow_accounts = lending_borrowing::accounts::Borrow {
        user: user.pubkey(),
        mint,
        bank,
        vault,
        user_account,
        user_ata,
        price_update,
        associated_token_program: associated_token::ID,
        token_program: token::ID,
        system_program: system_program::ID,
    }
    .to_account_metas(None);

    // ltv is 50%: borrowing 600 against 1_000 of collateral must fail the health gate.
    let instruction = Instruction::new_with_bytes(
        program_id,
        &lending_borrowing::instruction::Borrow {
            amount: 600_000_000,
        }
        .data(),
        borrow_accounts.clone(),
    );
    assert!(send_tx(&mut svm, instruction, &user).is_err());

    // Borrowing 400 passes.
    let instruction = Instruction::new_with_bytes(
        program_id,
        &lending_borrowing::instruction::Borrow {
            amount: 400_000_000,
        }
        .data(),
        borrow_accounts,
    );
    send_tx(&mut svm, instruction, &user).unwrap();

    let user_ata_account: SplAccount = get_spl_account(&svm, &user_ata).unwrap();
    assert_eq!(user_ata_account.amount, 400_000_000);

    let bank_account = svm.get_account(&bank).unwrap();
    let bank_state = Bank::try_deserialize(&mut bank_account.data.as_slice()).unwrap();
    assert_eq!(bank_state.total_borrowed, 400_000_000);
}
