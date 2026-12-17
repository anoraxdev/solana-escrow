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

use litesvm_token::CreateAssociatedTokenAccount;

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
fn test_successful_trade_completion() {
    let mut ctx = setup();

    // 1. Initialize and fund escrow.
    initialize_offer(&mut ctx);
    deposit_sol(&mut ctx);

    // 2. Buyer accepts the offer.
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

    // 3. Buyer deposits USDC.
    let escrow_usdc_account =
        anchor_spl::associated_token::get_associated_token_address(
            &ctx.escrow_pda,
            &ctx.usdc_mint,
        );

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

    // 4. Create seller's USDC associated token account.
    // Seller pays the account creation rent so we can isolate
    // the SOL transfer received by the buyer during completion.
    let seller_usdc_account = CreateAssociatedTokenAccount::new(
        &mut ctx.svm,
        &ctx.seller,
        &ctx.usdc_mint,
    )
    .owner(&ctx.seller.pubkey())
    .send()
    .expect("Failed to create seller USDC account");

    // 5. Record balances before completing the trade.
    let buyer_sol_before = ctx
        .svm
        .get_account(&ctx.buyer.pubkey())
        .unwrap()
        .lamports;

    let escrow_sol_before = ctx
        .svm
        .get_account(&ctx.escrow_pda)
        .unwrap()
        .lamports;

    let seller_usdc_before = read_token_balance(
        &ctx,
        &seller_usdc_account,
    );

    let escrow_usdc_before = read_token_balance(
        &ctx,
        &escrow_usdc_account,
    );

    assert_eq!(escrow_usdc_before, ctx.usdc_amount);
    assert_eq!(seller_usdc_before, 0);

    // 6. Construct complete trade instruction.
    let complete_ix = Instruction {
        program_id: ID,
        accounts: accounts::CompleteTrade {
            buyer: ctx.buyer.pubkey(),
            seller: ctx.seller.pubkey(),
            escrow: ctx.escrow_pda,
            usdc_mint: ctx.usdc_mint,
            escrow_usdc_account,
            seller_usdc_account,
            token_program: anchor_spl::token::ID,
            associated_token_program:
                anchor_spl::associated_token::ID,
            system_program: anchor_lang::system_program::ID,
        }
        .to_account_metas(None),
        data: instruction::CompleteTrade {}.data(),
    };

    let message = Message::new(
        &[complete_ix],
        Some(&ctx.buyer.pubkey()),
    );

    let transaction = Transaction::new(
        &[&ctx.buyer],
        message,
        ctx.svm.latest_blockhash(),
    );

    ctx.svm
        .send_transaction(transaction)
        .expect("Trade completion failed");

    // 7. Verify USDC was transferred to seller.
    let seller_usdc_after = read_token_balance(
        &ctx,
        &seller_usdc_account,
    );

    let escrow_usdc_after = read_token_balance(
        &ctx,
        &escrow_usdc_account,
    );

    assert_eq!(
        seller_usdc_after - seller_usdc_before,
        ctx.usdc_amount,
        "Seller did not receive the expected USDC amount"
    );

    assert_eq!(
        escrow_usdc_after,
        0,
        "Escrow should no longer hold USDC"
    );

    // 8. Verify SOL was transferred to buyer.
    let buyer_sol_after = ctx
        .svm
        .get_account(&ctx.buyer.pubkey())
        .unwrap()
        .lamports;

    let escrow_sol_after = ctx
        .svm
        .get_account(&ctx.escrow_pda)
        .unwrap()
        .lamports;

    assert_eq!(
        escrow_sol_before - escrow_sol_after,
        ctx.sol_amount,
        "Incorrect SOL amount removed from escrow"
    );

    assert!(
        buyer_sol_after >= buyer_sol_before + ctx.sol_amount - 100_000,
        "Buyer did not receive the expected SOL amount"
    );

    // 9. Verify escrow status.
    let escrow = read_escrow(&ctx);

    assert_eq!(escrow.status, 4);
    assert_eq!(escrow.buyer, Some(ctx.buyer.pubkey()));

    println!("Trade completed successfully");
    println!("Seller received USDC");
    println!("Buyer received SOL");
}