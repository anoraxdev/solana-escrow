use anchor_lang::prelude::*;

use crate::{
    constants::{
        ESCROW_SEED,
        STATUS_FUNDED,
        STATUS_ACCEPTED,
    },
    error::EscrowError,
    state::Escrow,
};

#[derive(Accounts)]
pub struct AcceptOffer<'info> {
    pub buyer: Signer<'info>,

    #[account(
        mut,
        seeds = [
            ESCROW_SEED,
            escrow.seller.as_ref(),
            escrow.offer_id.to_le_bytes().as_ref()
        ],
        bump = escrow.bump
    )]
    pub escrow: Account<'info, Escrow>,
}

pub fn handle_accept_offer(ctx: Context<AcceptOffer>) -> Result<()> {
    let escrow = &mut ctx.accounts.escrow;

    require!(
        escrow.status == STATUS_FUNDED,
        EscrowError::InvalidStatus
    );

    require!(
        escrow.buyer.is_none(),
        EscrowError::OfferAlreadyAccepted
    );

    require!(
        ctx.accounts.buyer.key() != escrow.seller,
        EscrowError::Unauthorized
    );

    escrow.buyer = Some(ctx.accounts.buyer.key());
    escrow.status = STATUS_ACCEPTED;

    msg!("Escrow offer accepted");

    Ok(())
}