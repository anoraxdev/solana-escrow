mod common;

use common::{
    setup,
    initialize_offer,
    deposit_sol,
    read_escrow,
    read_token_balance,
};

use anchor_lang::{
    InstructionData,
    ToAccountMetas,
};

use solana_instruction::Instruction;
use solana_message::Message;
use solana_signer::Signer;
use solana_transaction::Transaction;

use solana_escrow::{
    accounts,
    instruction,
    ID,
};

#[test]
fn test_successful_usdc_deposit() {
    let mut ctx = setup();

    // Initialize and fund escrow.
    initialize_offer(&mut ctx);
    deposit_sol(&mut ctx);

    // Buyer accepts offer.
    let accept_ix = Instruction {
        program_id: ID,
        accounts: accounts::AcceptOffer {
            buyer: ctx.buyer.pubkey(),
            escrow: ctx.escrow_pda,
        }
        .to_account_metas(None),
        data: instruction::AcceptOffer {}.data(),
    };

    let message = Message::new(
        &[accept_ix],
        Some(&ctx.buyer.pubkey()),
    );

    let transaction = Transaction::new(
        &[&ctx.buyer],
        message,
        ctx.svm.latest_blockhash(),
    );

    ctx.svm
        .send_transaction(transaction)
        .expect("Offer acceptance failed");

    // Record buyer balance before deposit.
    let buyer_balance_before = read_token_balance(
        &ctx,
        &ctx.buyer_usdc_account,
    );

    // Derive escrow's associated token account.
    let escrow_usdc_account =
        anchor_spl::associated_token::get_associated_token_address(
            &ctx.escrow_pda,
            &ctx.usdc_mint,
        );

    // Construct USDC deposit instruction.
    let deposit_ix = Instruction {
        program_id: ID,

        accounts: accounts::DepositUsdc {
            buyer: ctx.buyer.pubkey(),
            escrow: ctx.escrow_pda,
            usdc_mint: ctx.usdc_mint,
            buyer_usdc_account: ctx.buyer_usdc_account,
            escrow_usdc_account,
            token_program: anchor_spl::token::ID,
            associated_token_program:
                anchor_spl::associated_token::ID,
            system_program: anchor_lang::system_program::ID,
        }
        .to_account_metas(None),

        data: instruction::DepositUsdc {}.data(),
    };

    let message = Message::new(
        &[deposit_ix],
        Some(&ctx.buyer.pubkey()),
    );

    let transaction = Transaction::new(
        &[&ctx.buyer],
        message,
        ctx.svm.latest_blockhash(),
    );

    ctx.svm
        .send_transaction(transaction)
        .expect("USDC deposit failed");

    // Verify buyer token balance.
    let buyer_balance_after = read_token_balance(
        &ctx,
        &ctx.buyer_usdc_account,
    );

    assert_eq!(
        buyer_balance_before - buyer_balance_after,
        ctx.usdc_amount,
        "Incorrect USDC amount deducted from buyer"
    );

    // Verify escrow token balance.
    let escrow_balance = read_token_balance(
        &ctx,
        &escrow_usdc_account,
    );

    assert_eq!(
        escrow_balance,
        ctx.usdc_amount,
        "Incorrect USDC amount deposited into escrow"
    );

    // Verify escrow status.
    let escrow = read_escrow(&ctx);

    assert_eq!(escrow.status, 3);
    assert_eq!(escrow.buyer, Some(ctx.buyer.pubkey()));

    println!("USDC deposited successfully");
}