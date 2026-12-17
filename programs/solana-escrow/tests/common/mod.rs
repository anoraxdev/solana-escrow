use anchor_lang::{
    prelude::Pubkey,
    AccountDeserialize,
    InstructionData,
    ToAccountMetas,
};

use litesvm::LiteSVM;

use litesvm_token::{
    get_spl_account,
    spl_token::state::Account as SplTokenAccount,
    CreateAssociatedTokenAccount,
    CreateMint,
    MintTo,
};

use solana_instruction::Instruction;
use solana_keypair::Keypair;
use solana_message::Message;
use solana_signer::Signer;
use solana_transaction::Transaction;

use solana_escrow::{
    accounts,
    instruction,
    state::Escrow,
    ID,
};

pub struct TestContext {
    pub svm: LiteSVM,

    pub seller: Keypair,
    pub buyer: Keypair,

    pub escrow_pda: Pubkey,

    pub usdc_mint: Pubkey,
    pub buyer_usdc_account: Pubkey,

    pub offer_id: u64,
    pub sol_amount: u64,
    pub usdc_amount: u64,
}

// Creates an isolated test environment.
pub fn setup() -> TestContext {
    let mut svm = LiteSVM::new();

    // Load escrow program.
    let program_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/deploy/solana_escrow.so"
    );

    svm.add_program_from_file(ID, program_path)
        .expect("Failed to load escrow program");

    // Create seller and fund wallet.
    let seller = Keypair::new();

    svm.airdrop(&seller.pubkey(), 10_000_000_000)
        .expect("Failed to fund seller");

    // Create buyer and fund wallet.
    let buyer = Keypair::new();

    svm.airdrop(&buyer.pubkey(), 5_000_000_000)
        .expect("Failed to fund buyer");

    // Offer configuration.
    let offer_id: u64 = 1;
    let sol_amount: u64 = 2_000_000_000;
    let usdc_amount: u64 = 300_000_000;

    // Create a six-decimal test USDC mint.
    // Seller acts as mint authority and transaction payer.
    let usdc_mint = CreateMint::new(&mut svm, &seller)
        .authority(&seller.pubkey())
        .decimals(6)
        .send()
        .expect("Failed to create USDC mint");

    // Create buyer's associated token account.
    let buyer_usdc_account = CreateAssociatedTokenAccount::new(
        &mut svm,
        &seller,
        &usdc_mint,
    )
    .owner(&buyer.pubkey())
    .send()
    .expect("Failed to create buyer USDC account");

    // Mint 1,000 USDC to buyer.
    MintTo::new(
        &mut svm,
        &seller,
        &usdc_mint,
        &buyer_usdc_account,
        1_000_000_000,
    )
    .owner(&seller)
    .send()
    .expect("Failed to mint USDC to buyer");

    // Derive escrow PDA.
    let (escrow_pda, _) = Pubkey::find_program_address(
        &[
            b"escrow",
            seller.pubkey().as_ref(),
            &offer_id.to_le_bytes(),
        ],
        &ID,
    );

    TestContext {
        svm,
        seller,
        buyer,
        escrow_pda,
        usdc_mint,
        buyer_usdc_account,
        offer_id,
        sol_amount,
        usdc_amount,
    }
}

// Initializes the escrow offer.
pub fn initialize_offer(ctx: &mut TestContext) {
    let initialize_ix = Instruction {
        program_id: ID,

        accounts: accounts::Initialize {
            seller: ctx.seller.pubkey(),
            escrow: ctx.escrow_pda,
            system_program: anchor_lang::system_program::ID,
        }
        .to_account_metas(None),

        data: instruction::Initialize {
            offer_id: ctx.offer_id,
            sol_amount: ctx.sol_amount,
            usdc_amount: ctx.usdc_amount,
            usdc_mint: ctx.usdc_mint,
        }
        .data(),
    };

    let message = Message::new(
        &[initialize_ix],
        Some(&ctx.seller.pubkey()),
    );

    let transaction = Transaction::new(
        &[&ctx.seller],
        message,
        ctx.svm.latest_blockhash(),
    );

    ctx.svm
        .send_transaction(transaction)
        .expect("Initialize transaction failed");
}

// Constructs a SOL deposit instruction.
pub fn create_deposit_instruction(
    seller: Pubkey,
    escrow_pda: Pubkey,
) -> Instruction {
    Instruction {
        program_id: ID,

        accounts: accounts::DepositSol {
            seller,
            escrow: escrow_pda,
            system_program: anchor_lang::system_program::ID,
        }
        .to_account_metas(None),

        data: instruction::DepositSol {}.data(),
    }
}

// Executes a SOL deposit.
pub fn deposit_sol(ctx: &mut TestContext) {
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

    ctx.svm
        .send_transaction(transaction)
        .expect("Deposit transaction failed");
}

// Reads and deserializes the escrow account.
pub fn read_escrow(ctx: &TestContext) -> Escrow {
    let account = ctx
        .svm
        .get_account(&ctx.escrow_pda)
        .expect("Escrow account not found");

    let mut data = account.data.as_slice();

    Escrow::try_deserialize(&mut data)
        .expect("Failed to deserialize escrow")
}

// Reads the balance of an SPL token account.
pub fn read_token_balance(
    ctx: &TestContext,
    token_account: &Pubkey,
) -> u64 {
    let account: SplTokenAccount = get_spl_account(
        &ctx.svm,
        token_account,
    )
    .expect("Failed to read SPL token account");

    account.amount
}