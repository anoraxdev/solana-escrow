use anchor_lang::prelude::*;

#[error_code]
pub enum EscrowError {
    #[msg("Unauthorized access")]
    Unauthorized,

    #[msg("Invalid escrow status")]
    InvalidStatus,

    #[msg("Offer has already been accepted")]
    OfferAlreadyAccepted,

    #[msg("Invalid USDC mint")]
    InvalidUsdcMint,

    #[msg("Insufficient SOL balance in escrow")]
    InsufficientEscrowBalance,
}