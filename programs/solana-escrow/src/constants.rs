use anchor_lang::prelude::*;

#[constant]
pub const ESCROW_SEED: &[u8] = b"escrow";

// Escrow lifecycle states
pub const STATUS_INITIALIZED: u8 = 0;
pub const STATUS_FUNDED: u8 = 1;
pub const STATUS_ACCEPTED: u8 = 2;
pub const STATUS_USDC_DEPOSITED: u8 = 3;
pub const STATUS_COMPLETED: u8 = 4;
pub const STATUS_CANCELLED: u8 = 5;