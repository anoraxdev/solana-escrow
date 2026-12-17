mod common;

use common::{
    setup,
    initialize_offer,
    deposit_sol,
    read_escrow,
};

use anchor_lang::{
    prelude::Pubkey,
    InstructionData,
    ToAccountMetas,
};

use solana_instruction::Instruction;
use solana_keypair::Keypair;
use solana_message::Message;
use solana_signer::Signer;
use solana_transaction::Transaction;

use solana_escrow::{
    accounts,
    instruction,
    ID,
};

// Constructs an accept offer instruction.
fn create_accept_instruction(
    buyer: Pubkey,
    escrow_pda: Pubkey,
) -> Instruction {
    Instruction {
        program_id: ID,
        accounts: accounts::AcceptOffer {
            buyer,
            escrow: escrow_pda,
        }
        .to_account_metas(None),

        data: instruction::AcceptOffer {}.data(),
    }
}

#[test]
fn test_successful_offer_acceptance() {
    let mut ctx = setup();

    initialize_offer(&mut ctx);
    deposit_sol(&mut ctx);

    let buyer = Keypair::new();

    ctx.svm
        .airdrop(&buyer.pubkey(), 2_000_000_000)
        .expect("Failed to fund buyer");

    let accept_ix = create_accept_instruction(
        buyer.pubkey(),
        ctx.escrow_pda,
    );

    let message = Message::new(
        &[accept_ix],
        Some(&buyer.pubkey()),
    );

    let transaction = Transaction::new(
        &[&buyer],
        message,
        ctx.svm.latest_blockhash(),
    );

    ctx.svm
        .send_transaction(transaction)
        .expect("Offer acceptance failed");

    let escrow = read_escrow(&ctx);

    assert_eq!(escrow.buyer, Some(buyer.pubkey()));
    assert_eq!(escrow.status, 2);

    println!("Offer accepted successfully");
}

#[test]
fn test_seller_cannot_accept_own_offer() {
    let mut ctx = setup();

    initialize_offer(&mut ctx);
    deposit_sol(&mut ctx);

    let accept_ix = create_accept_instruction(
        ctx.seller.pubkey(),
        ctx.escrow_pda,
    );

    let message = Message::new(
        &[accept_ix],
        Some(&ctx.seller.pubkey()),
    );

    let transaction = Transaction::new(
        &[&ctx.seller],
        message,
        ctx.svm.latest_blockhash(),
    );

    assert!(
        ctx.svm.send_transaction(transaction).is_err(),
        "Seller should not be able to accept their own offer"
    );

    let escrow = read_escrow(&ctx);

    assert_eq!(escrow.buyer, None);
    assert_eq!(escrow.status, 1);

    println!("Seller self-acceptance correctly rejected");
}

#[test]
fn test_second_buyer_cannot_accept_offer() {
    let mut ctx = setup();

    initialize_offer(&mut ctx);
    deposit_sol(&mut ctx);

    let buyer1 = Keypair::new();

    ctx.svm
        .airdrop(&buyer1.pubkey(), 2_000_000_000)
        .unwrap();

    let accept_ix = create_accept_instruction(
        buyer1.pubkey(),
        ctx.escrow_pda,
    );

    let message = Message::new(
        &[accept_ix],
        Some(&buyer1.pubkey()),
    );

    let transaction = Transaction::new(
        &[&buyer1],
        message,
        ctx.svm.latest_blockhash(),
    );

    ctx.svm
        .send_transaction(transaction)
        .expect("First buyer should be able to accept");

    let buyer2 = Keypair::new();

    ctx.svm
        .airdrop(&buyer2.pubkey(), 2_000_000_000)
        .unwrap();

    let accept_ix = create_accept_instruction(
        buyer2.pubkey(),
        ctx.escrow_pda,
    );

    let message = Message::new(
        &[accept_ix],
        Some(&buyer2.pubkey()),
    );

    let transaction = Transaction::new(
        &[&buyer2],
        message,
        ctx.svm.latest_blockhash(),
    );

    assert!(
        ctx.svm.send_transaction(transaction).is_err(),
        "Second buyer should not be able to accept an already accepted offer"
    );

    let escrow = read_escrow(&ctx);

    assert_eq!(escrow.buyer, Some(buyer1.pubkey()));
    assert_eq!(escrow.status, 2);

    println!("Second buyer correctly rejected");
}