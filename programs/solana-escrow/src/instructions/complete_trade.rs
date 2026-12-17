use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{
        self,
        Mint,
        Token,
        TokenAccount,
        TransferChecked,
    },
};

use crate::{
    constants::{
        ESCROW_SEED,
        STATUS_USDC_DEPOSITED,
        STATUS_COMPLETED,
    },
    error::EscrowError,
    state::Escrow,
};

#[derive(Accounts)]
pub struct CompleteTrade<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,

    #[account(
        address = escrow.seller
    )]
    pub seller: SystemAccount<'info>,

    #[account(
        mut,
        seeds = [
            ESCROW_SEED,
            escrow.seller.as_ref(),
            escrow.offer_id.to_le_bytes().as_ref()
        ],
        bump = escrow.bump,
        constraint = escrow.buyer == Some(buyer.key())
            @ EscrowError::Unauthorized
    )]
    pub escrow: Account<'info, Escrow>,

    #[account(
        address = escrow.usdc_mint
            @ EscrowError::InvalidUsdcMint
    )]
    pub usdc_mint: Account<'info, Mint>,

    #[account(
        mut,
        associated_token::mint = usdc_mint,
        associated_token::authority = escrow
    )]
    pub escrow_usdc_account: Account<'info, TokenAccount>,

    #[account(
        init_if_needed,
        payer = buyer,
        associated_token::mint = usdc_mint,
        associated_token::authority = seller
    )]
    pub seller_usdc_account: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handle_complete_trade(
    ctx: Context<CompleteTrade>,
) -> Result<()> {

    let escrow = &ctx.accounts.escrow;

    // 1. Verify escrow status
    require!(
        escrow.status == STATUS_USDC_DEPOSITED,
        EscrowError::InvalidStatus
    );

    // 2. Verify buyer
    require!(
        escrow.buyer == Some(ctx.accounts.buyer.key()),
        EscrowError::Unauthorized
    );

    // 3. Prepare PDA signer seeds
    let seller_key = escrow.seller;
    let offer_id = escrow.offer_id.to_le_bytes();
    let bump = [escrow.bump];

    let signer_seeds: &[&[u8]] = &[
        ESCROW_SEED,
        seller_key.as_ref(),
        offer_id.as_ref(),
        bump.as_ref(),
    ];

    let signer = &[signer_seeds];

    // 4. Transfer USDC from escrow to seller
    let cpi_accounts = TransferChecked {
        from: ctx.accounts.escrow_usdc_account.to_account_info(),
        mint: ctx.accounts.usdc_mint.to_account_info(),
        to: ctx.accounts.seller_usdc_account.to_account_info(),
        authority: ctx.accounts.escrow.to_account_info(),
    };

    let cpi_ctx = CpiContext::new_with_signer(
        ctx.accounts.token_program.key(),
        cpi_accounts,
        signer,
    );

    token::transfer_checked(
        cpi_ctx,
        escrow.usdc_amount,
        ctx.accounts.usdc_mint.decimals,
    )?;

    // 5. Transfer SOL from escrow PDA to buyer
    //
    // The escrow account is owned by this program.
    // Therefore, we can directly debit its lamports.
    // Preserve the rent-exempt minimum.

    let escrow_info = ctx.accounts.escrow.to_account_info();
    let buyer_info = ctx.accounts.buyer.to_account_info();

    let sol_amount = escrow.sol_amount;

    let rent_minimum = Rent::get()?
        .minimum_balance(escrow_info.data_len());

    let remaining_lamports = escrow_info
        .lamports()
        .checked_sub(sol_amount)
        .ok_or(ProgramError::ArithmeticOverflow)?;

    require!(
        remaining_lamports >= rent_minimum,
        EscrowError::InsufficientEscrowBalance
    );

    let buyer_new_balance = buyer_info
        .lamports()
        .checked_add(sol_amount)
        .ok_or(ProgramError::ArithmeticOverflow)?;

    **escrow_info.try_borrow_mut_lamports()? = remaining_lamports;

    **buyer_info.try_borrow_mut_lamports()? = buyer_new_balance;

    // 6. Mark escrow as completed
    ctx.accounts.escrow.status = STATUS_COMPLETED;

    msg!("Trade completed successfully");
    msg!("USDC transferred to seller");
    msg!("SOL transferred to buyer");

    Ok(())
}