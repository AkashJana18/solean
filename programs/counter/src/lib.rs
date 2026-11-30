//! A minimal sBPF program used as a conformance fixture.
//!
//! Instruction data:
//! - `0`: reset the first eight bytes of the first account to zero
//! - `1`: increment the little-endian u64 in the first eight bytes
//! - `2`: set return data to the first eight bytes
//!
//! Any other value returns `InvalidInstructionData`.

use solana_program::{
    account_info::AccountInfo,
    entrypoint,
    entrypoint::ProgramResult,
    msg,
    program::set_return_data,
    program_error::ProgramError,
    pubkey::Pubkey,
};

entrypoint!(process_instruction);

pub fn process_instruction(
    _program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    let account = accounts.first().ok_or(ProgramError::NotEnoughAccountKeys)?;
    if account.data_len() < 8 {
        return Err(ProgramError::InvalidAccountData);
    }

    let mut data = account.try_borrow_mut_data()?;
    match instruction_data.first().copied().unwrap_or(u8::MAX) {
        0 => data[..8].copy_from_slice(&0u64.to_le_bytes()),
        1 => {
            let current = u64::from_le_bytes(
                data[..8]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            );
            let next = current.checked_add(1).ok_or(ProgramError::InvalidArgument)?;
            data[..8].copy_from_slice(&next.to_le_bytes());
        }
        2 => set_return_data(&data[..8]),
        _ => return Err(ProgramError::InvalidInstructionData),
    }

    msg!("counter ok");
    Ok(())
}
