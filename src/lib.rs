#![allow(unexpected_cfgs)]

use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, TransferChecked};

#[cfg(not(feature = "no-entrypoint"))]
solana_security_txt::security_txt! {
    name: "STARTVEX SVEX",
    project_url: "https://startvex.com/",
    contacts: "email:startvex@startvex.com",
    policy: "https://startvex.com/seguranca.html",
    preferred_languages: "pt,en",
    source_code: "https://github.com/startvex-dev/svex"
}

#[cfg(any(feature = "mainnet", not(feature = "devnet-isolated")))]
declare_id!("HYfg5mj6J3DuNH2rTfdRF7DAdVqeJtuUio5UkXApNMbk");
#[cfg(all(feature = "devnet-isolated", not(feature = "mainnet")))]
declare_id!("FqfEQHGiDgeVMPpdQwQVehtSute3MutZFZtd4AJNm66K");

pub const SALE_SUPPLY: u64 = 200_000_000;
pub const START_PRICE: u128 = 500;
pub const END_PRICE: u128 = 24_500;
const SVEX_DECIMALS: u8 = 9;
const USDC_DECIMALS: u8 = 6;
const SVEX_SCALE: u64 = 1_000_000_000;
const COMPANY_WALLET: Pubkey = pubkey!("DJWTqdg1udZF2FH98oAwo5vvSsz6WAajY3hYPjfi4wXu");
#[cfg(not(feature = "mainnet"))]
const SVEX: Pubkey = pubkey!("Ayy2vzbj4mCEptH51EjHXj4BrWJN2Hs8iG6kKoxjRwuo");
#[cfg(not(feature = "mainnet"))]
const USDC: Pubkey = pubkey!("4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU");
#[cfg(feature = "mainnet")]
const SVEX: Pubkey = pubkey!("BN76vBHuchebLcN5Fa8oF4UfdvipeG49Z9EDhdBa2uSR");
#[cfg(feature = "mainnet")]
const USDC: Pubkey = pubkey!("EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v");
#[cfg(not(feature = "mainnet"))]
const COMPANY_USDC: Pubkey = pubkey!("Hp3m2gi8WQHHdUEemWm3wGgTN5gRRP7LARY6hxbn6Zzg");
#[cfg(not(feature = "mainnet"))]
const COMPANY_SVEX: Pubkey = pubkey!("9gvYK74QBVAJN5Zns9JWLUWG9zz1ixPP98GEGiv1XU7K");
#[cfg(feature = "mainnet")]
const MAINNET_VAULT: Pubkey = pubkey!("eDskMdQ88vVWpUotiLQKienR23isMhPHo2N6nVCaAY8");
#[cfg(feature = "mainnet")]
const COMPANY_USDC: Pubkey = pubkey!("EgT1zyiBGMeewmUDFoaxgXWTbAu98rAWrzsWCoLX6rdU");
#[cfg(feature = "mainnet")]
const COMPANY_SVEX: Pubkey = pubkey!("A9NTbnvrMoVUY4WwB7nhWH9DhCRVQ8jRnyRmas42GFBD");

#[program]
pub mod svex_sale {
    use super::*;

    pub fn initialize(
        ctx: Context<Initialize>,
        starts_at: i64,
        max_per_wallet_tokens: u64,
    ) -> Result<()> {
        #[cfg(feature = "mainnet")]
        require_keys_eq!(
            ctx.accounts.sale_vault.key(),
            MAINNET_VAULT,
            SaleError::InvalidVault
        );
        require_keys_eq!(
            ctx.accounts.treasury_usdc.key(),
            COMPANY_USDC,
            SaleError::InvalidBeneficiaryAccount
        );
        // Keep the original wire format and forbid configuring a wallet cap.
        require_eq!(
            max_per_wallet_tokens,
            SALE_SUPPLY,
            SaleError::InvalidWalletLimit
        );
        ctx.accounts.sale.set_inner(Sale {
            authority: ctx.accounts.authority.key(),
            svex_mint: ctx.accounts.svex_mint.key(),
            usdc_mint: ctx.accounts.usdc_mint.key(),
            treasury_wallet: ctx.accounts.treasury_wallet.key(),
            treasury_usdc: ctx.accounts.treasury_usdc.key(),
            sale_vault: ctx.accounts.sale_vault.key(),
            sold_tokens: 0,
            max_per_wallet_tokens,
            starts_at,
            paused: true,
            bump: ctx.bumps.sale,
        });
        Ok(())
    }

    pub fn initialize_buyer(ctx: Context<InitializeBuyer>) -> Result<()> {
        ctx.accounts.position.set_inner(BuyerPosition {
            sale: ctx.accounts.sale.key(),
            buyer: ctx.accounts.buyer.key(),
            purchased_tokens: 0,
            bump: ctx.bumps.position,
        });
        Ok(())
    }

    pub fn buy(
        ctx: Context<Buy>,
        svex_tokens: u64,
        max_usdc_atomic: u64,
        expected_sold_tokens: u64,
    ) -> Result<()> {
        let a = ctx.accounts;
        require!(!a.sale.paused, SaleError::SalePaused);
        require!(
            Clock::get()?.unix_timestamp >= a.sale.starts_at,
            SaleError::SaleNotStarted
        );
        require_eq!(
            a.sale.sold_tokens,
            expected_sold_tokens,
            SaleError::CurveMoved
        );
        let cost = quote(expected_sold_tokens, svex_tokens)?;
        require!(cost <= max_usdc_atomic, SaleError::SlippageExceeded);
        let units = svex_tokens
            .checked_mul(SVEX_SCALE)
            .ok_or(SaleError::ArithmeticOverflow)?;
        require!(
            a.sale_vault.amount >= units,
            SaleError::InsufficientVaultBalance
        );
        a.sale.sold_tokens = expected_sold_tokens
            .checked_add(svex_tokens)
            .ok_or(SaleError::ArithmeticOverflow)?;
        a.position.purchased_tokens = a
            .position
            .purchased_tokens
            .checked_add(svex_tokens)
            .ok_or(SaleError::ArithmeticOverflow)?;

        token::transfer_checked(
            CpiContext::new(
                a.token_program.key(),
                TransferChecked {
                    from: a.buyer_usdc.to_account_info(),
                    mint: a.usdc_mint.to_account_info(),
                    to: a.treasury_usdc.to_account_info(),
                    authority: a.buyer.to_account_info(),
                },
            ),
            cost,
            USDC_DECIMALS,
        )?;
        let seeds: &[&[u8]] = &[b"sale", a.sale.svex_mint.as_ref(), &[a.sale.bump]];
        token::transfer_checked(
            CpiContext::new_with_signer(
                a.token_program.key(),
                TransferChecked {
                    from: a.sale_vault.to_account_info(),
                    mint: a.svex_mint.to_account_info(),
                    to: a.buyer_svex.to_account_info(),
                    authority: a.sale.to_account_info(),
                },
                &[seeds],
            ),
            units,
            SVEX_DECIMALS,
        )
    }

    pub fn set_paused(ctx: Context<ManageSale>, paused: bool) -> Result<()> {
        ctx.accounts.sale.paused = paused;
        Ok(())
    }

    /// Return unsold inventory in SVEX base units to the company's canonical account.
    pub fn withdraw_unsold(ctx: Context<WithdrawUnsold>, amount: u64) -> Result<()> {
        let a = ctx.accounts;
        require!(a.sale.paused, SaleError::WithdrawalRequiresPause);
        require!(amount > 0, SaleError::ZeroWithdrawal);
        require!(
            amount <= a.sale_vault.amount,
            SaleError::InsufficientVaultBalance
        );

        let bump = [a.sale.bump];
        let seeds: &[&[u8]] = &[b"sale", a.sale.svex_mint.as_ref(), &bump];
        token::transfer_checked(
            CpiContext::new_with_signer(
                a.token_program.key(),
                TransferChecked {
                    from: a.sale_vault.to_account_info(),
                    mint: a.svex_mint.to_account_info(),
                    to: a.company_svex.to_account_info(),
                    authority: a.sale.to_account_info(),
                },
                &[seeds],
            ),
            amount,
            SVEX_DECIMALS,
        )
    }

    pub fn transfer_authority(ctx: Context<ManageSale>, new_authority: Pubkey) -> Result<()> {
        require!(
            new_authority != Pubkey::default(),
            SaleError::InvalidAuthority
        );
        ctx.accounts.sale.authority = new_authority;
        Ok(())
    }
}

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut, address = COMPANY_WALLET)]
    pub authority: Signer<'info>,
    #[account(init, payer = authority, space = 8 + Sale::INIT_SPACE, seeds = [b"sale", svex_mint.key().as_ref()], bump)]
    pub sale: Box<Account<'info, Sale>>,
    #[account(address = SVEX, mint::decimals = SVEX_DECIMALS)]
    pub svex_mint: Box<Account<'info, Mint>>,
    #[account(address = USDC, mint::decimals = USDC_DECIMALS)]
    pub usdc_mint: Box<Account<'info, Mint>>,
    /// CHECK: Validated against the fixed beneficiary address and USDC account authority.
    #[account(address = COMPANY_WALLET)]
    pub treasury_wallet: UncheckedAccount<'info>,
    #[account(token::mint = usdc_mint, token::authority = treasury_wallet)]
    pub treasury_usdc: Box<Account<'info, TokenAccount>>,
    #[account(token::mint = svex_mint, token::authority = sale)]
    pub sale_vault: Box<Account<'info, TokenAccount>>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct InitializeBuyer<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(seeds = [b"sale", sale.svex_mint.as_ref()], bump = sale.bump)]
    pub sale: Box<Account<'info, Sale>>,
    #[account(init, payer = buyer, space = 8 + BuyerPosition::INIT_SPACE, seeds = [b"buyer", sale.key().as_ref(), buyer.key().as_ref()], bump)]
    pub position: Box<Account<'info, BuyerPosition>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct Buy<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(mut, seeds = [b"sale", sale.svex_mint.as_ref()], bump = sale.bump,
        has_one = svex_mint, has_one = usdc_mint, has_one = treasury_wallet,
        has_one = treasury_usdc, has_one = sale_vault)]
    pub sale: Box<Account<'info, Sale>>,
    #[account(mut, seeds = [b"buyer", sale.key().as_ref(), buyer.key().as_ref()],
        bump = position.bump, has_one = sale, has_one = buyer)]
    pub position: Box<Account<'info, BuyerPosition>>,
    pub svex_mint: Box<Account<'info, Mint>>,
    pub usdc_mint: Box<Account<'info, Mint>>,
    /// CHECK: The sale pins this public key and the USDC account checks it as authority.
    pub treasury_wallet: UncheckedAccount<'info>,
    #[account(mut, token::mint = usdc_mint, token::authority = buyer)]
    pub buyer_usdc: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = svex_mint, token::authority = buyer)]
    pub buyer_svex: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = usdc_mint, token::authority = treasury_wallet)]
    pub treasury_usdc: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = svex_mint, token::authority = sale)]
    pub sale_vault: Box<Account<'info, TokenAccount>>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct ManageSale<'info> {
    pub authority: Signer<'info>,
    #[account(mut, has_one = authority, seeds = [b"sale", sale.svex_mint.as_ref()], bump = sale.bump)]
    pub sale: Account<'info, Sale>,
}

#[derive(Accounts)]
pub struct WithdrawUnsold<'info> {
    #[account(address = COMPANY_WALLET)]
    pub company: Signer<'info>,
    #[account(seeds = [b"sale", svex_mint.key().as_ref()], bump = sale.bump,
        has_one = svex_mint, has_one = sale_vault)]
    pub sale: Box<Account<'info, Sale>>,
    #[account(address = SVEX, mint::decimals = SVEX_DECIMALS)]
    pub svex_mint: Box<Account<'info, Mint>>,
    #[account(mut, token::mint = svex_mint, token::authority = sale)]
    pub sale_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, address = COMPANY_SVEX, token::mint = svex_mint, token::authority = company)]
    pub company_svex: Box<Account<'info, TokenAccount>>,
    pub token_program: Program<'info, Token>,
}

#[account]
#[derive(InitSpace)]
pub struct Sale {
    pub authority: Pubkey,
    pub svex_mint: Pubkey,
    pub usdc_mint: Pubkey,
    pub treasury_wallet: Pubkey,
    pub treasury_usdc: Pubkey,
    pub sale_vault: Pubkey,
    pub sold_tokens: u64,
    // Stored for compatibility with the original 226-byte account.
    pub max_per_wallet_tokens: u64,
    pub starts_at: i64,
    pub paused: bool,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct BuyerPosition {
    pub sale: Pubkey,
    pub buyer: Pubkey,
    pub purchased_tokens: u64,
    pub bump: u8,
}

pub fn quote(sold: u64, amount: u64) -> Result<u64> {
    require!(amount > 0, SaleError::ZeroPurchase);
    let end = sold
        .checked_add(amount)
        .ok_or(SaleError::ArithmeticOverflow)?;
    require!(end <= SALE_SUPPLY, SaleError::SaleSupplyExceeded);
    let quantity = u128::from(amount);
    let area = quantity * (u128::from(sold) + u128::from(end));
    let premium = ((END_PRICE - START_PRICE) * area).div_ceil(2 * u128::from(SALE_SUPPLY));
    u64::try_from(START_PRICE * quantity + premium)
        .map_err(|_| error!(SaleError::ArithmeticOverflow))
}

#[error_code]
pub enum SaleError {
    #[msg("Invalid wallet limit in legacy initialization")]
    InvalidWalletLimit = 2,
    #[msg("Purchase must be greater than zero")]
    ZeroPurchase = 3,
    #[msg("Sale is paused")]
    SalePaused = 4,
    #[msg("Sale has not started")]
    SaleNotStarted = 5,
    #[msg("Curve moved; refresh the quote")]
    CurveMoved = 6,
    #[msg("Sale supply would be exceeded")]
    SaleSupplyExceeded = 7,
    #[msg("Maximum USDC amount exceeded")]
    SlippageExceeded = 9,
    #[msg("Sale vault has insufficient SVEX")]
    InsufficientVaultBalance = 10,
    #[msg("Arithmetic overflow")]
    ArithmeticOverflow = 11,
    #[msg("Invalid authority")]
    InvalidAuthority = 13,
    #[msg("Invalid Mainnet sale vault")]
    InvalidVault = 18,
    #[msg("Invalid Mainnet USDC beneficiary account")]
    InvalidBeneficiaryAccount = 19,
    #[msg("Unsold inventory can only be withdrawn while the sale is paused")]
    WithdrawalRequiresPause = 20,
    #[msg("Withdrawal must be greater than zero")]
    ZeroWithdrawal = 21,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deployed_account_layouts_are_preserved() {
        assert_eq!(8 + Sale::INIT_SPACE, 226);
        assert_eq!(8 + BuyerPosition::INIT_SPACE, 81);
        assert_eq!(Sale::DISCRIMINATOR, &[202, 64, 232, 171, 178, 172, 34, 183]);
        assert_eq!(
            BuyerPosition::DISCRIMINATOR,
            &[232, 163, 167, 95, 170, 210, 214, 83]
        );
    }

    #[test]
    fn preserves_curve_and_rounding() {
        for (sold, cost) in [(0, 175), (50, 475), (100, 775), (150, 1_075)] {
            assert_eq!(
                quote(sold * 1_000_000, 50_000_000).unwrap(),
                cost * 1_000_000_000
            );
        }
        assert_eq!(quote(0, SALE_SUPPLY).unwrap(), 2_500_000_000_000);
        assert_eq!(quote(0, 1).unwrap(), 501);
        assert_eq!(quote(SALE_SUPPLY - 1, 1).unwrap(), 24_500);
    }

    #[test]
    fn permits_large_quotes_and_rejects_overselling() {
        assert!(quote(2_999, 3_000_000).unwrap() > 2_000_000_000);
        assert!(quote(SALE_SUPPLY, 1).is_err());
        assert!(quote(0, 0).is_err());
        assert!(quote(u64::MAX, 1).is_err());
    }
}
