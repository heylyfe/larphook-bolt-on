// SPDX-License-Identifier: GPL-3.0-or-later
//! Detour planning, branch relocation and a thread-safe patch.
//!
//! Before a function's first bytes are replaced, iced-x86 decodes complete
//! instructions from the call site until at least the checked pattern length
//! (and at least 5 bytes) are covered. That gives the nearest clean boundary
//! that is not the middle of an instruction. Short and near branches in those
//! instructions are relocated by iced-x86's block encoder into a nearby slot;
//! if the encoder cannot move a branch, no patch is placed.
//!
//! On Windows the patch follows RhaiHook's approach: allocate a slot within
//! ±2 GB before freezing other threads, freeze the process's other threads
//! with `CreateToolhelp32Snapshot` / `SuspendThread`, move any thread stopped
//! in the replaced bytes to the matching relocated instruction, make the page
//! writable, write the jump, restore protection, flush the instruction cache
//! and resume the threads.

use iced_x86::{
    BlockEncoder, BlockEncoderOptions, Decoder, DecoderOptions, FlowControl, Instruction,
    InstructionBlock,
};

/// A checked plan for one function prologue. It is only patched after the
/// window decodes to a clean instruction boundary and can be relocated.
#[derive(Clone, Debug)]
pub struct DetourPlan {
    pub target: usize,
    pub entry_len: usize,
    pub pattern_len: usize,
    pub branch_count: usize,
    pub instructions: Vec<Instruction>,
}

impl DetourPlan {
    /// Encode the moved instructions at `copy_addr`. Returns the bytes and the
    /// offset of every moved instruction in that buffer.
    pub fn relocate(&self, copy_addr: usize) -> Result<(Vec<u8>, Vec<u32>), String> {
        let block = InstructionBlock::new(&self.instructions, copy_addr as u64);
        let encoded = BlockEncoder::encode(64, block, BlockEncoderOptions::RETURN_NEW_INSTRUCTION_OFFSETS)
            .map_err(|error| format!("branch relocation failed: {error}"))?;
        if encoded.new_instruction_offsets.len() != self.instructions.len() {
            return Err("branch relocation returned a mismatched instruction map".to_string());
        }
        Ok((encoded.code_buffer, encoded.new_instruction_offsets))
    }

    /// Offsets of each original instruction: (`delta from target`, `delta in moved copy`).
    pub fn moved_offsets(&self, copy_offsets: &[u32]) -> Vec<(usize, usize)> {
        let mut offset = 0usize;
        self.instructions
            .iter()
            .zip(copy_offsets)
            .map(|(instruction, &moved)| {
                let entry = (offset, moved as usize);
                offset += instruction.len();
                entry
            })
            .collect()
    }
}

/// Decode complete instructions from the start of `bytes` until `min_len`
/// bytes are covered. Relative branches are checked and left for the block
/// encoder; an incomplete instruction or a branch into the middle of the
/// moved block is rejected before any patch.
pub fn plan_window(
    bytes: &[u8],
    target: usize,
    pattern_len: usize,
    min_len: usize,
) -> Result<DetourPlan, String> {
    if pattern_len == 0 || bytes.len() < pattern_len {
        return Err(format!(
            "only {} byte(s) can be read, but the checked pattern needs {pattern_len}",
            bytes.len()
        ));
    }
    let need = min_len.max(pattern_len).max(5);
    let Some(window_end) = target.checked_add(bytes.len()) else {
        return Err("target address plus scan window overflows the address space".to_string());
    };
    let mut decoder = Decoder::with_ip(64, bytes, target as u64, DecoderOptions::NONE);
    let mut instructions: Vec<Instruction> = Vec::new();
    let mut covered = 0usize;
    let mut branch_count = 0usize;
    let mut direct_branches: Vec<(usize, usize)> = Vec::new();

    while covered < need {
        if !decoder.can_decode() {
            return Err(format!(
                "instruction at +0x{covered:X} is incomplete: the scan ended after {covered} byte(s)"
            ));
        }
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            return Err(format!(
                "cannot read instruction at +0x{covered:X} (incomplete or invalid bytes)"
            ));
        }
        let len = instruction.len();
        if len == 0 || covered + len > bytes.len() {
            return Err(format!(
                "instruction at +0x{covered:X} is incomplete: it needs {} byte(s) but only {} are left",
                len.max(1),
                bytes.len().saturating_sub(covered)
            ));
        }
        let flow = instruction.flow_control();
        let start = covered;
        let address = target + start;
        if matches!(flow, FlowControl::Return | FlowControl::Interrupt | FlowControl::Exception)
            && covered < need
        {
            return Err(format!(
                "function stops at +0x{start:X} before {need} byte(s) can be moved"
            ));
        }
        match flow {
            FlowControl::Call | FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch => {
                branch_count += 1;
                let destination = instruction.near_branch_target() as usize;
                if destination >= target && destination < window_end {
                    direct_branches.push((address, destination));
                }
            }
            _ => {}
        }
        covered += len;
        instructions.push(instruction);
    }

    let block_end = target + covered;
    let starts: Vec<usize> = {
        let mut offset = 0usize;
        instructions
            .iter()
            .map(|instruction| {
                let address = target + offset;
                offset += instruction.len();
                address
            })
            .collect()
    };
    for (from, to) in direct_branches {
        if to >= target && to < block_end && !starts.contains(&to) {
            return Err(format!(
                "branch at +0x{:X} lands inside the middle of a moved instruction at +0x{:X}",
                from - target,
                to - target
            ));
        }
    }

    Ok(DetourPlan {
        target,
        entry_len: covered,
        pattern_len,
        branch_count,
        instructions,
    })
}

/// A slot: relay jump (14 bytes), relocated instructions, jump back (14 bytes).
#[cfg(windows)]
mod win {
    use super::DetourPlan;
    use std::sync::Mutex;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::Debug::{
        CONTEXT, CONTEXT_CONTROL_AMD64, FlushInstructionCache, GetThreadContext, SetThreadContext,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc, VirtualProtect,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, OpenThread, ResumeThread,
        SuspendThread, THREAD_GET_CONTEXT, THREAD_QUERY_INFORMATION, THREAD_SET_CONTEXT,
        THREAD_SUSPEND_RESUME,
    };

    const SLOT: usize = 256;
    const PAGE: usize = 0x1000;
    const ABS_JUMP: usize = 14;
    const REACH: usize = 0x7FF0_0000;
    const GRANULE: usize = 0x1_0000;

    static PAGES: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

    fn abs_jump(to: u64) -> [u8; ABS_JUMP] {
        let mut jump = [0u8; ABS_JUMP];
        jump[..6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
        jump[6..].copy_from_slice(&to.to_le_bytes());
        jump
    }

    fn slot_near(near: usize) -> Result<usize, String> {
        let mut pages = PAGES.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(page) = pages
            .iter_mut()
            .find(|(base, used)| base.abs_diff(near) < REACH && *used + SLOT <= PAGE)
        {
            let at = page.0 + page.1;
            page.1 += SLOT;
            return Ok(at);
        }
        let start = near & !(GRANULE - 1);
        for step in 1..(REACH / GRANULE) {
            for at in [
                start.checked_sub(step * GRANULE),
                start.checked_add(step * GRANULE),
            ]
            .into_iter()
            .flatten()
            {
                if at < GRANULE {
                    continue;
                }
                // SAFETY: reserve one page at a chosen free address; null if taken.
                let page = unsafe {
                    VirtualAlloc(
                        at as *const _,
                        PAGE,
                        MEM_COMMIT | MEM_RESERVE,
                        PAGE_EXECUTE_READWRITE,
                    )
                } as usize;
                if page != 0 {
                    pages.push((page, SLOT));
                    return Ok(page);
                }
            }
        }
        Err("no free memory page within reach of the function".to_string())
    }

    struct Frozen {
        threads: Vec<HANDLE>,
    }

    impl Frozen {
        fn all() -> Frozen {
            // SAFETY: snapshot and thread handles are closed in drop / on failure.
            let me = unsafe { GetCurrentThreadId() };
            let pid = unsafe { GetCurrentProcessId() };
            let mut ids = Vec::with_capacity(256);
            unsafe {
                let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
                if snapshot != INVALID_HANDLE_VALUE {
                    let mut entry: THREADENTRY32 = std::mem::zeroed();
                    entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
                    if Thread32First(snapshot, &mut entry) != 0 {
                        loop {
                            if entry.th32OwnerProcessID == pid && entry.th32ThreadID != me {
                                ids.push(entry.th32ThreadID);
                            }
                            if Thread32Next(snapshot, &mut entry) == 0 {
                                break;
                            }
                        }
                    }
                    CloseHandle(snapshot);
                }
            }
            let mut threads = Vec::with_capacity(ids.len());
            for id in ids {
                let access = THREAD_SUSPEND_RESUME
                    | THREAD_GET_CONTEXT
                    | THREAD_SET_CONTEXT
                    | THREAD_QUERY_INFORMATION;
                // SAFETY: a thread of this process; null if it has ended.
                let handle = unsafe { OpenThread(access, 0, id) };
                if handle.is_null() {
                    continue;
                }
                // SAFETY: handle opened above; on failure close it.
                if unsafe { SuspendThread(handle) } == u32::MAX {
                    unsafe { CloseHandle(handle) };
                    continue;
                }
                threads.push(handle);
            }
            Frozen { threads }
        }

        fn move_out(
            &self,
            from: usize,
            len: usize,
            map: &[(usize, usize)],
        ) -> Result<(), String> {
            #[repr(C, align(16))]
            struct Aligned(CONTEXT);
            for &handle in &self.threads {
                // SAFETY: an aligned context filled by Windows for a frozen thread.
                unsafe {
                    let mut context: Aligned = std::mem::zeroed();
                    context.0.ContextFlags = CONTEXT_CONTROL_AMD64;
                    if GetThreadContext(handle, &mut context.0) == 0 {
                        return Err("cannot read a frozen thread context".to_string());
                    }
                    let rip = context.0.Rip as usize;
                    if rip >= from && rip < from + len {
                        let Some(&(_, to)) = map.iter().find(|(offset, _)| from + offset == rip) else {
                            return Err(format!(
                                "a frozen thread is inside the replaced prologue at +0x{:X}",
                                rip - from
                            ));
                        };
                        context.0.Rip = to as u64;
                        if SetThreadContext(handle, &context.0) == 0 {
                            return Err(
                                "cannot move a frozen thread out of the replaced prologue".to_string()
                            );
                        }
                    }
                }
            }
            Ok(())
        }
    }

    impl Drop for Frozen {
        fn drop(&mut self) {
            for &handle in &self.threads {
                // SAFETY: handles frozen in `all`.
                unsafe {
                    ResumeThread(handle);
                    CloseHandle(handle);
                }
            }
        }
    }

    /// Place the detour. The trampoline (original function) is written to
    /// `original_out` and published through `publish` while the other game
    /// threads are still frozen, before they can enter the hook. No patch is
    /// made if relocation or protection fails.
    pub fn install_plan_with_publish(
        target: usize,
        plan: &DetourPlan,
        detour: usize,
        original_out: &mut usize,
        publish: &mut dyn FnMut(usize),
    ) -> Result<(), String> {
        if target != plan.target {
            return Err("detour plan target does not match patch address".to_string());
        }
        let Some(resume_target) = target.checked_add(plan.entry_len) else {
            return Err("detour target plus prologue length overflows the address space".to_string());
        };
        let slot = slot_near(target)?;
        let Some(copy) = slot.checked_add(ABS_JUMP) else {
            return Err("detour trampoline address overflows the address space".to_string());
        };
        let (moved, copy_offsets) = plan.relocate(copy)?;
        if ABS_JUMP + moved.len() + ABS_JUMP > SLOT {
            return Err(format!(
                "relocated prologue is {} bytes, too large for the nearby slot",
                moved.len()
            ));
        }
        let map = plan.moved_offsets(&copy_offsets);
        let mut slot_bytes = Vec::with_capacity(SLOT);
        slot_bytes.extend_from_slice(&abs_jump(detour as u64));
        slot_bytes.extend_from_slice(&moved);
        slot_bytes.extend_from_slice(&abs_jump(resume_target as u64));

        let mut patch = vec![0x90u8; plan.entry_len];
        patch[0] = 0xe9;
        let relative = slot as i128 - target as i128 - 5;
        if relative < i32::MIN as i128 || relative > i32::MAX as i128 {
            return Err("nearby slot is out of jump range".to_string());
        }
        patch[1..5].copy_from_slice(&(relative as i32).to_le_bytes());

        // SAFETY: our executable slot, allocated above.
        unsafe { std::ptr::copy_nonoverlapping(slot_bytes.as_ptr(), slot as *mut u8, slot_bytes.len()) };

        let frozen = Frozen::all();
        let mut old_protect = 0u32;
        // SAFETY: the function's prologue is made writable only while the
        // other threads are frozen; protection is restored before returning.
        let protect_ok = unsafe {
            VirtualProtect(
                target as *const _,
                plan.entry_len,
                PAGE_EXECUTE_READWRITE,
                &mut old_protect,
            )
        };
        if protect_ok == 0 {
            drop(frozen);
            return Err("the game code page cannot be made writable".to_string());
        }
        if let Err(why) = frozen.move_out(target, plan.entry_len, &map) {
            // SAFETY: restore the original protection before aborting the patch.
            unsafe {
                VirtualProtect(
                    target as *const _,
                    plan.entry_len,
                    old_protect,
                    &mut old_protect,
                );
            }
            drop(frozen);
            return Err(why);
        }
        // SAFETY: target is writable and other threads are frozen.
        unsafe {
            std::ptr::copy_nonoverlapping(patch.as_ptr(), target as *mut u8, plan.entry_len);
            VirtualProtect(
                target as *const _,
                plan.entry_len,
                old_protect,
                &mut old_protect,
            );
            FlushInstructionCache(GetCurrentProcess(), target as *const _, plan.entry_len);
        }
        *original_out = copy;
        publish(copy);
        drop(frozen);
        Ok(())
    }
}

/// Install a planned detour on Windows. On other systems no patch is placed.
#[cfg(windows)]
pub fn install_plan_with_publish(
    target: usize,
    plan: &DetourPlan,
    detour: usize,
    original_out: &mut usize,
    publish: &mut dyn FnMut(usize),
) -> Result<(), String> {
    win::install_plan_with_publish(target, plan, detour, original_out, publish)
}

#[cfg(windows)]
pub fn install_plan(
    target: usize,
    plan: &DetourPlan,
    detour: usize,
    original_out: &mut usize,
) -> Result<(), String> {
    install_plan_with_publish(target, plan, detour, original_out, &mut |_| {})
}

#[cfg(not(windows))]
pub fn install_plan_with_publish(
    _target: usize,
    _plan: &DetourPlan,
    _detour: usize,
    _original_out: &mut usize,
    _publish: &mut dyn FnMut(usize),
) -> Result<(), String> {
    Err("detour patch is only available on Windows".to_string())
}

#[cfg(not(windows))]
pub fn install_plan(
    target: usize,
    plan: &DetourPlan,
    detour: usize,
    original_out: &mut usize,
) -> Result<(), String> {
    install_plan_with_publish(target, plan, detour, original_out, &mut |_| {})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extends_an_incomplete_pattern_to_a_clean_boundary() {
        // SetCurrentPedWeapon pattern ends in the middle of `sub rsp, ...`.
        let mut bytes = vec![0x90u8; 64];
        bytes[..12].copy_from_slice(&[
            0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28,
        ]);
        let plan = plan_window(&bytes, 0x1000, 10, 10).unwrap();
        assert_eq!(plan.entry_len, 12);
        assert_eq!(plan.branch_count, 0);
        // 10 bytes would stop inside `sub rsp, 0x28`; 10 is not a clean boundary.
        assert_eq!(plan.instructions.last().unwrap().len(), 4);
    }

    #[test]
    fn rejects_an_incomplete_instruction_at_the_end_of_the_window() {
        let bytes = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83];
        // The trailing `48 83` has no ModRM or displacement bytes.
        let error = plan_window(&bytes, 0x1000, 10, 10).unwrap_err();
        assert!(error.contains("incomplete"), "{error}");
    }

    #[test]
    fn relocates_a_short_branch_in_the_scanned_window() {
        // LookupModelByKey starts with four pushes, test rcx,rcx and a short je.
        let mut bytes = vec![0x90u8; 64];
        bytes[..16].copy_from_slice(&[
            0x56, 0x57, 0x55, 0x53, 0x48, 0x85, 0xC9, 0x74, 0x4B, 0x44, 0x8B, 0x1D, 0x00, 0x00,
            0x00, 0x00,
        ]);
        let plan = plan_window(&bytes, 0x2000, 10, 10).unwrap();
        assert_eq!(plan.branch_count, 1);
        assert!(plan.entry_len >= 16);
        let (moved, offsets) = plan.relocate(0x3000_0000).unwrap();
        assert!(!moved.is_empty());
        assert_eq!(offsets.len(), plan.instructions.len());
    }

    #[test]
    fn relocates_a_near_call_in_the_scanned_window() {
        // FindWeaponSpec: sub rsp, 0x28 then call rel32 (near branch).
        let mut bytes = vec![0x90u8; 64];
        bytes[..12].copy_from_slice(&[
            0x48, 0x83, 0xEC, 0x28, 0xE8, 0x27, 0x19, 0xE8, 0xFE, 0x48, 0x85, 0xC0,
        ]);
        let plan = plan_window(&bytes, 0x4000, 10, 10).unwrap();
        assert_eq!(plan.branch_count, 1);
        assert_eq!(plan.entry_len, 12);
        plan.relocate(0x5000_0000).unwrap();
    }

    #[test]
    fn rejecting_a_target_that_wraps_the_scan_window_does_not_panic() {
        let bytes = [0x90u8; 16];
        let error = plan_window(&bytes, usize::MAX - 8, 1, 5).unwrap_err();
        assert!(error.contains("overflows"), "{error}");
        // Just below the top is still a clean plan.
        let plan = plan_window(&bytes, usize::MAX - 16, 1, 5).unwrap();
        assert_eq!(plan.entry_len, 5);
    }

    #[test]
    fn rejects_a_branch_into_the_middle_of_a_moved_instruction() {
        let mut bytes = vec![0x90u8; 32];
        // jmp +3 lands in the middle of the next 4-byte instruction.
        bytes[..7].copy_from_slice(&[0xEB, 0x03, 0x48, 0x83, 0xEC, 0x28, 0x90]);
        let error = plan_window(&bytes, 0x1000, 5, 5).unwrap_err();
        assert!(error.contains("middle of a moved instruction"), "{error}");
    }
}
