use borsh::{BorshDeserialize, BorshSerialize};

use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint,
    entrypoint::ProgramResult,
    program::invoke,
    program::invoke_signed,
    program_error::ProgramError,
    pubkey::Pubkey,
    system_instruction,
};

entrypoint!(process_instruction);

pub fn process_instruction(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    let instructions = VaultInstruction::try_from_slice(&instruction_data)
        .map_err(|_| ProgramError::InvalidInstructionData)?;

    match instructions {
        VaultInstruction::Initialize => initialize(accounts, program_id),
        VaultInstruction::Deposit { amount } => deposit(accounts, amount, program_id),
        VaultInstruction::Withdraw { amount } => withdraw(accounts, amount, program_id),
    }
}

fn initialize(accounts: &[AccountInfo], program_id: &Pubkey) -> Result<(), ProgramError> {
    let accounts_iter = &mut accounts.iter();
    let authority = next_account_info(accounts_iter)?;
    let vault_pda = next_account_info(accounts_iter)?;
    let vaultamount = next_account_info(accounts_iter)?;
    let _global = next_account_info(accounts_iter)?;

    if !authority.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }

    let (expected_vault_pda, bump) = Pubkey::find_program_address(
        &[b"vault", authority.key.as_ref()],
        program_id,
    );

    let (expected_vaultamount_pda, _amount_bump) = Pubkey::find_program_address(
        &[b"vaultamount", authority.key.as_ref()],
        program_id,
    );

    if *vault_pda.key != expected_vault_pda {
        return Err(ProgramError::InvalidSeeds);
    }

    if *vaultamount.key != expected_vaultamount_pda {
        return Err(ProgramError::InvalidSeeds);
    }

    let vs = VaultState {
        authority: *authority.key,
        bump,
    };

    let va = VaultAmount {
        owner: *authority.key,
        amount: 0,
    };

    vs.serialize(&mut &mut vault_pda.data.borrow_mut()[..])?;
    va.serialize(&mut &mut vaultamount.data.borrow_mut()[..])?;

    Ok(())
}

fn deposit(
    accounts: &[AccountInfo],
    amount: u64,
    program_id: &Pubkey,
) -> Result<(), ProgramError> {
    let accounts_iter = &mut accounts.iter();

    let authority = next_account_info(accounts_iter)?;
    let _vault_pda = next_account_info(accounts_iter)?;
    let vaultamount = next_account_info(accounts_iter)?;
    let global = next_account_info(accounts_iter)?;
    let system_program_account = next_account_info(accounts_iter)?;

    if !authority.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }

    let (expected_vaultamount_pda, _) = Pubkey::find_program_address(
        &[b"vaultamount", authority.key.as_ref()],
        program_id,
    );

    if *vaultamount.key != expected_vaultamount_pda {
        return Err(ProgramError::InvalidSeeds);
    }

    let (expected_global_pda, _) = Pubkey::find_program_address(
        &[b"global"],
        program_id,
    );

    if *global.key != expected_global_pda {
        return Err(ProgramError::InvalidSeeds);
    }

    if vaultamount.owner != program_id {
        return Err(ProgramError::IllegalOwner);
    }

    let mut user_vaultamount = VaultAmount::try_from_slice(&vaultamount.data.borrow())?;

    let transfer_ix = system_instruction::transfer(authority.key, global.key, amount);

    invoke(
        &transfer_ix,
        &[
            authority.clone(),
            global.clone(),
            system_program_account.clone(),
        ],
    )?;

    user_vaultamount.amount = user_vaultamount
        .amount
        .checked_add(amount)
        .ok_or(ProgramError::ArithmeticOverflow)?;

    user_vaultamount.serialize(&mut &mut vaultamount.data.borrow_mut()[..])?;

    Ok(())
}

fn withdraw(
    accounts: &[AccountInfo],
    amount: u64,
    program_id: &Pubkey,
) -> Result<(), ProgramError> {
    let accounts_iter = &mut accounts.iter();
    let authority = next_account_info(accounts_iter)?;
    let vault_pda = next_account_info(accounts_iter)?;
    let vaultamount = next_account_info(accounts_iter)?;
    let global = next_account_info(accounts_iter)?;
    let system_program_account = next_account_info(accounts_iter)?;

    if !authority.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }

    let (expected_vault_pda, _bump) = Pubkey::find_program_address(
        &[b"vault", authority.key.as_ref()],
        program_id,
    );

    if *vault_pda.key != expected_vault_pda {
        return Err(ProgramError::InvalidSeeds);
    }

    if vault_pda.owner != program_id {
        return Err(ProgramError::IllegalOwner);
    }

    let va = VaultState::try_from_slice(&vault_pda.data.borrow())?;

    if va.authority != *authority.key {
        return Err(ProgramError::InvalidArgument);
    }

    let (expected_vaultamount_pda, _) = Pubkey::find_program_address(
        &[b"vaultamount", authority.key.as_ref()],
        program_id,
    );

    if *vaultamount.key != expected_vaultamount_pda {
        return Err(ProgramError::InvalidSeeds);
    }

    if vaultamount.owner != program_id {
        return Err(ProgramError::IllegalOwner);
    }

    let (expected_global_pda, global_bump) = Pubkey::find_program_address(
        &[b"global"],
        program_id,
    );

    if *global.key != expected_global_pda {
        return Err(ProgramError::InvalidSeeds);
    }

    if global.owner != program_id {
        return Err(ProgramError::IllegalOwner);
    }

    let mut user_vaultamount = VaultAmount::try_from_slice(&vaultamount.data.borrow())?;

    if user_vaultamount.amount < amount {
        return Err(ProgramError::InsufficientFunds);
    }

    if **global.lamports.borrow() < amount {
        return Err(ProgramError::InsufficientFunds);
    }

    user_vaultamount.amount = user_vaultamount
        .amount
        .checked_sub(amount)
        .ok_or(ProgramError::ArithmeticOverflow)?;

    user_vaultamount.serialize(&mut &mut vaultamount.data.borrow_mut()[..])?;

    let transfer_ix = system_instruction::transfer(global.key, authority.key, amount);

    invoke_signed(
        &transfer_ix,
        &[
            global.clone(),
            authority.clone(),
            system_program_account.clone(),
        ],
        &[&[b"global", &[global_bump]]],
    )?;

    Ok(())
}

#[derive(BorshSerialize, BorshDeserialize, Debug)]
pub enum VaultInstruction {
    Initialize,
    Deposit { amount: u64 },
    Withdraw { amount: u64 },
}

#[derive(BorshSerialize, BorshDeserialize, Debug)]
pub struct VaultState {
    pub authority: Pubkey,
    pub bump: u8,
}

#[derive(BorshSerialize, BorshDeserialize, Debug)]
pub struct VaultAmount {
    pub owner: Pubkey,
    pub amount: u64,
}