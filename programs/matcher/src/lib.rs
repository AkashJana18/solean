//! A minimal external PropAMM matcher fixture for the Percolator `TradeWithMatcher`
//! CPI-Out path.
//!
//! The Percolator core calls this program with the matcher context account as
//! account 0 and the offer request as instruction data:
//!
//! - byte 0: request version (2)
//! - byte 1: `k`, the number of market offers
//! - bytes 24..32: `reqSeq`, the sequence the response must echo
//! - for each offer `i`: 48 bytes at offset `32 + i * 48`
//!   - byte 0: mode, byte 1: takerIsLong, byte 2: isRamping
//!   - offset 8: market id, offset 16: maxQty, offset 24: limitPrice,
//!   - offset 32: markPrice, offset 40: maxMoveBps
//!
//! This fixture answers every offer with a quote at the mark price for the full
//! quantity, which is the simplest conforming quote: no spread, no partial fill.
//! The response is written into the matcher context account:
//!
//! - bytes 0..4: `MAGIC_MRET` ("MRET"), bytes 4..8: status 0,
//! - bytes 8..16: the echoed `reqSeq`,
//! - for each leg: 16 bytes at offset `16 + i * 16` with execPrice and fillQty.

use solana_program::{
    account_info::AccountInfo, entrypoint, entrypoint::ProgramResult,
    program_error::ProgramError, pubkey::Pubkey,
};

entrypoint!(process_instruction);

const MAGIC_MRET: u32 = 0x5445_524D;

pub fn process_instruction(
    _program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    let ctx = accounts
        .first()
        .ok_or(ProgramError::NotEnoughAccountKeys)?;
    if instruction_data.len() < 32 {
        return Err(ProgramError::InvalidInstructionData);
    }
    let k = usize::from(instruction_data[1]);
    let offers = 32usize
        .checked_add(k.checked_mul(48).ok_or(ProgramError::InvalidInstructionData)?)
        .ok_or(ProgramError::InvalidInstructionData)?;
    if instruction_data.len() < offers {
        return Err(ProgramError::InvalidInstructionData);
    }
    let req_seq = u64::from_le_bytes(
        instruction_data[24..32]
            .try_into()
            .map_err(|_| ProgramError::InvalidInstructionData)?,
    );

    let mut data = ctx.try_borrow_mut_data()?;
    let need = 16usize
        .checked_add(k.checked_mul(16).ok_or(ProgramError::AccountDataTooSmall)?)
        .ok_or(ProgramError::AccountDataTooSmall)?;
    if data.len() < need {
        return Err(ProgramError::AccountDataTooSmall);
    }
    data[0..4].copy_from_slice(&MAGIC_MRET.to_le_bytes());
    data[4..8].copy_from_slice(&0u32.to_le_bytes());
    data[8..16].copy_from_slice(&req_seq.to_le_bytes());

    for i in 0..k {
        let base = 32 + i * 48;
        let mark_price = u64::from_le_bytes(
            instruction_data[base + 32..base + 40]
                .try_into()
                .map_err(|_| ProgramError::InvalidInstructionData)?,
        );
        let max_qty = u64::from_le_bytes(
            instruction_data[base + 16..base + 24]
                .try_into()
                .map_err(|_| ProgramError::InvalidInstructionData)?,
        );
        let off = 16 + i * 16;
        data[off..off + 8].copy_from_slice(&mark_price.to_le_bytes());
        data[off + 8..off + 16].copy_from_slice(&max_qty.to_le_bytes());
    }
    Ok(())
}
