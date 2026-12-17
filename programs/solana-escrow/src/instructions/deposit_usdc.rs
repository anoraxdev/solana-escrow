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
        STATUS_ACCEPTED,
        STATUS_USDC_DEPOSITED,
    },
    error::EscrowError,
    state::Escrow,
};

#[derive(Accounts)]
pub struct DepositUsdc<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,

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
        address = escrow.usdc_mint @ EscrowError::InvalidUsdcMint
    )]
    pub usdc_mint: Account<'info, Mint>,

    #[account(
        mut,
        token::mint = usdc_mint,
        token::authority = buyer
    )]
    pub buyer_usdc_account: Account<'info, TokenAccount>,

    #[account(
        init_if_needed,
        payer = buyer,
        associated_token::mint = usdc_mint,
        associated_token::authority = escrow
    )]
    pub escrow_usdc_account: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handle_deposit_usdc(ctx: Context<DepositUsdc>) -> Result<()> {
    let escrow = &mut ctx.accounts.escrow;

    require!(
        escrow.status == STATUS_ACCEPTED,
        EscrowError::InvalidStatus
    );

    let cpi_accounts = TransferChecked {
        from: ctx.accounts.buyer_usdc_account.to_account_info(),
        mint: ctx.accounts.usdc_mint.to_account_info(),
        to: ctx.accounts.escrow_usdc_account.to_account_info(),
        authority: ctx.accounts.buyer.to_account_info(),
    };

    let cpi_ctx = CpiContext::new(
        ctx.accounts.token_program.key(),
        cpi_accounts,
    );

    token::transfer_checked(
        cpi_ctx,
        escrow.usdc_amount,
        ctx.accounts.usdc_mint.decimals,
    )?;

    escrow.status = STATUS_USDC_DEPOSITED;

    msg!("USDC deposited into escrow");

    Ok(())
}