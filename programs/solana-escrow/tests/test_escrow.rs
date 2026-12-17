mod common;

use common::{
    setup,
    initialize_offer,
    deposit_sol,
    read_escrow,
    create_deposit_instruction,
};

use solana_message::Message;
use solana_keypair::Keypair;
use solana_signer::Signer;
use solana_transaction::Transaction;

#[test]
fn test_initialize_and_deposit_sol() {
    let mut ctx = setup();

    initialize_offer(&mut ctx);

    let escrow = read_escrow(&ctx);

    assert_eq!(escrow.seller, ctx.seller.pubkey());
    assert_eq!(escrow.buyer, None);
    assert_eq!(escrow.usdc_mint, ctx.usdc_mint);
    assert_eq!(escrow.offer_id, ctx.offer_id);
    assert_eq!(escrow.sol_amount, ctx.sol_amount);
    assert_eq!(escrow.usdc_amount, ctx.usdc_amount);
    assert_eq!(escrow.status, 0);

    println!("Escrow initialized successfully");

    let balance_before = ctx
        .svm
        .get_account(&ctx.escrow_pda)
        .unwrap()
        .lamports;

    deposit_sol(&mut ctx);

    let balance_after = ctx
        .svm
        .get_account(&ctx.escrow_pda)
        .unwrap()
        .lamports;

    assert_eq!(
        balance_after - balance_before,
        ctx.sol_amount,
        "Escrow did not receive the expected SOL amount"
    );

    let escrow = read_escrow(&ctx);

    assert_eq!(escrow.status, 1);

    println!("SOL deposited successfully");
}

#[test]
fn test_unauthorized_deposit() {
    let mut ctx = setup();

    initialize_offer(&mut ctx);

    let balance_before = ctx
        .svm
        .get_account(&ctx.escrow_pda)
        .unwrap()
        .lamports;

    let attacker = Keypair::new();

    ctx.svm
        .airdrop(&attacker.pubkey(), 1_000_000_000)
        .expect("Failed to fund unauthorized wallet");

    let deposit_ix = create_deposit_instruction(
        attacker.pubkey(),
        ctx.escrow_pda,
    );

    let message = Message::new(
        &[deposit_ix],
        Some(&attacker.pubkey()),
    );

    let transaction = Transaction::new(
        &[&attacker],
        message,
        ctx.svm.latest_blockhash(),
    );

    assert!(
        ctx.svm.send_transaction(transaction).is_err(),
        "Unauthorized deposit should fail"
    );

    let escrow_account = ctx
        .svm
        .get_account(&ctx.escrow_pda)
        .expect("Escrow account not found");

    assert_eq!(
        escrow_account.lamports,
        balance_before,
        "Escrow balance changed after unauthorized deposit"
    );

    println!("Unauthorized deposit correctly rejected");
}

#[test]
fn test_duplicate_deposit() {
    let mut ctx = setup();

    initialize_offer(&mut ctx);
    deposit_sol(&mut ctx);

    let balance_before = ctx
        .svm
        .get_account(&ctx.escrow_pda)
        .unwrap()
        .lamports;

    let deposit_ix = create_deposit_instruction(
        ctx.seller.pubkey(),
        ctx.escrow_pda,
    );

    let message = Message::new(
        &[deposit_ix],
        Some(&ctx.seller.pubkey()),
    );

    let transaction = Transaction::new(
        &[&ctx.seller],
        message,
        ctx.svm.latest_blockhash(),
    );

    assert!(
        ctx.svm.send_transaction(transaction).is_err(),
        "Duplicate deposit should fail"
    );

    let balance_after = ctx
        .svm
        .get_account(&ctx.escrow_pda)
        .unwrap()
        .lamports;

    assert_eq!(balance_after, balance_before);

    let escrow = read_escrow(&ctx);

    assert_eq!(escrow.status, 1);

    println!("Duplicate deposit correctly rejected");
}