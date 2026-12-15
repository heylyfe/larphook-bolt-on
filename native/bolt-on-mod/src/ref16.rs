// SPDX-License-Identifier: GPL-3.0-or-later
//! Runtime-derived inverse of the game's `EntityToRef16` function.
//!
//! The game's 16-byte entity reference is built from an entity pointer and a
//! pool descriptor. Bolt-On does not hard-code the pool base, stride or index
//! mask: at runtime it reads the verified `EntityToRef16` code, decodes every
//! instruction with iced-x86 and follows direct calls. From the decoded code
//! it reads the pool descriptor global, the pool base field, the stride and
//! the index mask, then builds only the inverse:
//!
//! `entity = pool_base + ((handle >> shift) & mask) * stride`
//!
//! Every read is checked. A bad handle returns `None`; a null, odd or
//! non-entity pointer rejects the layout so the host can log
//! `handle: path off` and keep the game running.

use std::collections::{BTreeMap, BTreeSet};

use iced_x86::{Decoder, DecoderOptions, Instruction, Mnemonic, OpKind, Register};

/// Read-only view of game memory (or a fake buffer in tests).
pub trait Memory {
    fn read(&self, address: usize, out: &mut [u8]) -> bool;
}

/// A decoded handle layout: the inverse of what `EntityToRef16` does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ref16Layout {
    pub pool_base: usize,
    pub stride: u32,
    pub index_mask: u64,
    pub index_shift: u32,
    /// Byte offset of the handle inside the 16-byte reference (0 or 8).
    pub handle_offset: usize,
    /// Width of the handle field in bytes (2, 4 or 8).
    pub handle_size: usize,
}

/// Why a reference could not be turned into an entity pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ref16Error {
    /// The verified code did not give a readable pool descriptor, base,
    /// stride, mask or output handle.
    Layout,
    /// The pool base is zero, odd or outside the sane pointer range.
    BadPool,
    /// The reference has no handle, is out of range or points at a slot that
    /// does not look like an entity.
    BadHandle,
    /// The resolved entity pointer is null, odd or outside the sane range.
    BadPointer,
    /// A game-memory read failed.
    Read,
}

impl Ref16Error {
    /// One plain reason used in tests and documentation.
    pub fn reason(self) -> &'static str {
        match self {
            Ref16Error::Layout => "no pool layout in code",
            Ref16Error::BadPool => "null or odd pool pointer",
            Ref16Error::BadHandle => "bad handle",
            Ref16Error::BadPointer => "null or odd entity pointer",
            Ref16Error::Read => "unreadable memory",
        }
    }
}

impl Ref16Layout {
    /// The exact once-only log line. `stride` and `mask` are plain decimal
    /// numbers; the pool address is hexadecimal.
    pub fn pool_line(&self) -> String {
        format!(
            "handle: pool 0x{:X} stride {} mask {}",
            self.pool_base, self.stride, self.index_mask
        )
    }

    /// Inverse formula a stacked handle would produce, without entity checks.
    pub fn decode_handle(&self, handle: u64) -> Option<usize> {
        if handle == 0 || self.index_mask == 0 || self.stride == 0 {
            return None;
        }
        let index = (handle >> self.index_shift) & self.index_mask;
        if index == 0 && self.index_mask == 0 {
            return None;
        }
        let offset = index.checked_mul(self.stride as u64)?;
        if offset > MAX_POOL_SPAN {
            return None;
        }
        self.pool_base.checked_add(offset as usize)
    }

    /// Read the handle from a 16-byte reference and turn it into an entity
    /// pointer. Performs every safety check: null/odd pool or entity pointer,
    /// sane address range, first bytes look like an entity and entity type is
    /// in the verified range 1..=4.
    pub fn resolve(&self, ref16: [u64; 2], memory: &dyn Memory) -> Result<usize, Ref16Error> {
        if self.pool_base < MIN_POINTER || self.pool_base & 7 != 0 || !sane_pointer(self.pool_base)
        {
            return Err(Ref16Error::BadPool);
        }
        if self.stride == 0 || self.index_mask == 0 || self.index_shift >= 64 {
            return Err(Ref16Error::Layout);
        }
        let (word, offset) = match self.handle_offset {
            0 => (ref16[0], 0usize),
            8 => (ref16[1], 8usize),
            _ => return Err(Ref16Error::Layout),
        };
        let mask_by_size = match self.handle_size {
            2 => 0xFFFFu64,
            4 => 0xFFFF_FFFFu64,
            8 => u64::MAX,
            _ => return Err(Ref16Error::Layout),
        };
        let handle = word & mask_by_size;
        if handle == 0 {
            return Err(Ref16Error::BadHandle);
        }
        let _ = offset;
        let Some(entity) = self.decode_handle(handle) else {
            return Err(Ref16Error::BadHandle);
        };
        if entity < MIN_POINTER || entity & 3 != 0 || !sane_pointer(entity) {
            return Err(Ref16Error::BadPointer);
        }
        if !entity_looks_like_entity(entity, memory) {
            return Err(Ref16Error::BadHandle);
        }
        Ok(entity)
    }

    /// Packing side used by the round-trip tests: turns an entity pointer
    /// into the 16-byte reference exactly as the decoded layout describes.
    /// `tag` is OR-ed into the upper, masked-off bits (generation/flags).
    pub fn pack_with_tag(&self, entity: usize, tag: u64) -> Option<[u64; 2]> {
        if self.index_mask == 0 || self.stride == 0 || self.index_shift >= 64 {
            return None;
        }
        let delta = entity.checked_sub(self.pool_base)?;
        let stride = self.stride as usize;
        if stride == 0 || delta % stride != 0 {
            return None;
        }
        let index = (delta / stride) as u64;
        if index & !self.index_mask != 0 {
            return None;
        }
        let index_bits = self.index_mask << self.index_shift;
        let handle = ((index & self.index_mask) << self.index_shift) | (tag & !index_bits);
        let mut out = [0u64; 2];
        match self.handle_offset {
            0 => out[0] = handle,
            8 => out[1] = handle,
            _ => return None,
        }
        Some(out)
    }
}

const MIN_POINTER: usize = 0x1_0000;
const MAX_POINTER: usize = 0x0000_8000_0000_0000;
const MAX_POOL_SPAN: u64 = 0x1000_0000;

fn sane_pointer(address: usize) -> bool {
    (MIN_POINTER..MAX_POINTER).contains(&address)
}

/// Read the first bytes of a candidate entity. A real entity starts with a
/// vtable pointer inside the game image and carries an entity type byte at
/// `+0x30` (1 building, 2 vehicle, 3 ped, 4 object).
fn entity_looks_like_entity(entity: usize, memory: &dyn Memory) -> bool {
    let mut head = [0u8; 8];
    if !memory.read(entity, &mut head) {
        return false;
    }
    let vtable = u64::from_le_bytes(head) as usize;
    if vtable < MIN_POINTER || vtable & 7 != 0 || !sane_pointer(vtable) {
        return false;
    }
    let mut ty = [0u8; 1];
    if !memory.read(entity.wrapping_add(0x30), &mut ty) {
        return false;
    }
    (1..=4).contains(&ty[0])
}

// ---------------------------------------------------------------------------
// Runtime analysis of EntityToRef16 with iced-x86
// ---------------------------------------------------------------------------

#[derive(Default)]
struct PoolFacts {
    global: usize,
    desc: usize,
    base: Option<usize>,
    stride: Option<u32>,
    mask: Option<u64>,
}

#[derive(Default)]
struct Facts {
    pools: BTreeMap<usize, PoolFacts>,
    and_masks: Vec<u64>,
    imul_strides: Vec<u32>,
    stores: Vec<StoreFact>,
}

#[derive(Clone, Debug)]
struct StoreFact {
    offset: i64,
    size: usize,
    expr: Expr,
}

#[derive(Clone, Debug)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    And,
    Or,
    Xor,
    Shl,
    Shr,
}

#[derive(Clone, Debug)]
enum Expr {
    Unknown,
    Const(u64),
    Entity,
    Out,
    PoolPtr { global: usize, desc: usize },
    PoolField { value: u64 },
    Global { value: u64 },
    Addr(usize),
    Mem,
    Bin(BinOp, Box<Expr>, Box<Expr>),
}

impl Expr {
    fn as_const(&self) -> Option<u64> {
        match self {
            Expr::Const(value) => Some(*value),
            Expr::PoolField { value } => Some(*value),
            Expr::Global { value } => Some(*value),
            Expr::Addr(address) => Some(*address as u64),
            Expr::Bin(op, lhs, rhs) => {
                let a = lhs.as_const()?;
                let b = rhs.as_const()?;
                Some(match op {
                    BinOp::Add => a.wrapping_add(b),
                    BinOp::Sub => a.wrapping_sub(b),
                    BinOp::Mul => a.wrapping_mul(b),
                    BinOp::Div => {
                        if b == 0 {
                            return None;
                        }
                        a / b
                    }
                    BinOp::And => a & b,
                    BinOp::Or => a | b,
                    BinOp::Xor => a ^ b,
                    BinOp::Shl => a.wrapping_shl((b & 63) as u32),
                    BinOp::Shr => a.wrapping_shr((b & 63) as u32),
                })
            }
            _ => None,
        }
    }
}

fn read_sized(memory: &dyn Memory, address: usize, size: usize) -> Option<u64> {
    if !(1..=8).contains(&size) {
        return None;
    }
    let mut bytes = [0u8; 8];
    if !memory.read(address, &mut bytes[..size]) {
        return None;
    }
    Some(u64::from_le_bytes(bytes))
}

fn is_pointer_value(value: u64) -> bool {
    value >= MIN_POINTER as u64 && value < MAX_POINTER as u64 && value & 7 == 0
}

fn add_disp(address: usize, disp: i64) -> usize {
    address.wrapping_add(disp as usize)
}

/// Decode and analyse `EntityToRef16` code at `ip`, following direct `call`
/// targets with iced-x86. `code` is the verified function bytes.
pub fn analyze(code: &[u8], ip: usize, memory: &dyn Memory) -> Result<Ref16Layout, Ref16Error> {
    if code.is_empty() || ip < MIN_POINTER || !sane_pointer(ip) {
        return Err(Ref16Error::Layout);
    }
    let mut facts = Facts::default();
    let mut visited = BTreeSet::new();
    visited.insert(ip);
    let mut regs = entry_regs();
    scan_function(code, ip, memory, &mut facts, &mut visited, 0, &mut regs);
    build_layout(&facts, memory)
}

fn entry_regs() -> BTreeMap<Register, Expr> {
    let mut regs = BTreeMap::new();
    regs.insert(Register::RCX, Expr::Entity);
    regs.insert(Register::RDX, Expr::Out);
    regs
}

fn scan_function(
    code: &[u8],
    ip: usize,
    memory: &dyn Memory,
    facts: &mut Facts,
    visited: &mut BTreeSet<usize>,
    depth: u32,
    regs: &mut BTreeMap<Register, Expr>,
) -> Expr {
    let mut decoder = Decoder::with_ip(64, code, ip as u64, DecoderOptions::NONE);
    let mut result = Expr::Unknown;
    let limit = code.len().min(1024);
    let mut consumed = 0usize;
    while decoder.can_decode() && consumed < limit {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            break;
        }
        let len = instruction.len();
        if len == 0 || consumed + len > code.len() {
            break;
        }
        consumed += len;
        let mnemonic = instruction.mnemonic();
        match mnemonic {
            Mnemonic::Mov | Mnemonic::Movsxd | Mnemonic::Movzx | Mnemonic::Movsx => {
                let src = read_operand(&instruction, 1, memory, facts, regs);
                store_operand(&instruction, 0, src, facts, regs);
            }
            Mnemonic::Lea => {
                if instruction.op_kind(1) == OpKind::Memory {
                    let base = instruction.memory_base();
                    let disp = instruction.memory_displacement64() as i64;
                    let expr = if base == Register::RIP {
                        Expr::Addr(instruction.ip_rel_memory_address() as usize)
                    } else {
                        let base_expr = regs
                            .get(&base.full_register())
                            .cloned()
                            .unwrap_or(Expr::Unknown);
                        Expr::Bin(
                            BinOp::Add,
                            Box::new(base_expr),
                            Box::new(Expr::Const(disp as u64)),
                        )
                    };
                    store_operand(&instruction, 0, expr, facts, regs);
                }
            }
            Mnemonic::Xor => {
                if instruction.op_kind(0) == OpKind::Register
                    && instruction.op_kind(1) == OpKind::Register
                    && instruction.op0_register().full_register()
                        == instruction.op1_register().full_register()
                {
                    store_operand(&instruction, 0, Expr::Const(0), facts, regs);
                } else {
                    binary_operand(&instruction, BinOp::Xor, memory, facts, regs);
                }
            }
            Mnemonic::Add => binary_operand(&instruction, BinOp::Add, memory, facts, regs),
            Mnemonic::Sub => binary_operand(&instruction, BinOp::Sub, memory, facts, regs),
            Mnemonic::And => {
                let rhs = read_operand(&instruction, 1, memory, facts, regs);
                if let Some(mask) = rhs.as_const() {
                    if mask != 0 && mask != u64::MAX {
                        facts.and_masks.push(mask);
                    }
                }
                binary_operand(&instruction, BinOp::And, memory, facts, regs);
            }
            Mnemonic::Or => binary_operand(&instruction, BinOp::Or, memory, facts, regs),
            Mnemonic::Shl => binary_operand(&instruction, BinOp::Shl, memory, facts, regs),
            Mnemonic::Shr | Mnemonic::Sar => {
                binary_operand(&instruction, BinOp::Shr, memory, facts, regs)
            }
            Mnemonic::Imul => {
                for index in 0..instruction.op_count() {
                    if is_immediate(instruction.op_kind(index)) {
                        let value = instruction.immediate(index);
                        if (8..=0x10_000).contains(&value) {
                            facts.imul_strides.push(value as u32);
                        }
                    }
                }
                binary_operand(&instruction, BinOp::Mul, memory, facts, regs);
            }
            Mnemonic::Mul => binary_operand(&instruction, BinOp::Mul, memory, facts, regs),
            Mnemonic::Div | Mnemonic::Idiv => {
                let rhs = read_operand(&instruction, 0, memory, facts, regs);
                let lhs = regs.get(&Register::RAX).cloned().unwrap_or(Expr::Unknown);
                let expr = Expr::Bin(BinOp::Div, Box::new(lhs), Box::new(rhs));
                regs.insert(Register::RAX, expr);
            }
            Mnemonic::Call => {
                let target = instruction.near_branch_target() as usize;
                let callee = if depth < 2 && target >= MIN_POINTER && sane_pointer(target) {
                    let mut bytes = vec![0u8; 512];
                    let mut got = 0usize;
                    for size in [512usize, 256, 128, 64, 32, 16] {
                        if memory.read(target, &mut bytes[..size]) {
                            got = size;
                            break;
                        }
                    }
                    if got >= 16 && visited.insert(target) {
                        let mut callee_regs = entry_regs();
                        Some(scan_function(
                            &bytes[..got],
                            target,
                            memory,
                            facts,
                            visited,
                            depth + 1,
                            &mut callee_regs,
                        ))
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(value) = callee {
                    regs.insert(Register::RAX, value);
                } else {
                    regs.insert(Register::RAX, Expr::Unknown);
                }
            }
            Mnemonic::Ret => {
                result = regs.get(&Register::RAX).cloned().unwrap_or(Expr::Unknown);
                break;
            }
            Mnemonic::Int3 | Mnemonic::Ud2 => break,
            _ => {}
        }
    }
    result
}

fn is_immediate(kind: OpKind) -> bool {
    matches!(
        kind,
        OpKind::Immediate8
            | OpKind::Immediate8_2nd
            | OpKind::Immediate16
            | OpKind::Immediate32
            | OpKind::Immediate64
            | OpKind::Immediate8to16
            | OpKind::Immediate8to32
            | OpKind::Immediate8to64
            | OpKind::Immediate32to64
    )
}

fn read_operand(
    instruction: &Instruction,
    index: u32,
    memory: &dyn Memory,
    facts: &mut Facts,
    regs: &BTreeMap<Register, Expr>,
) -> Expr {
    if index >= instruction.op_count() {
        return Expr::Unknown;
    }
    match instruction.op_kind(index) {
        OpKind::Register => {
            let reg = instruction.op_register(index).full_register();
            regs.get(&reg).cloned().unwrap_or(Expr::Unknown)
        }
        OpKind::Memory => {
            let size = instruction.memory_size().size();
            read_memory_operand(instruction, size, memory, facts, regs)
        }
        kind if is_immediate(kind) => Expr::Const(instruction.immediate(index)),
        OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64 => {
            Expr::Const(instruction.near_branch_target())
        }
        _ => Expr::Unknown,
    }
}

fn read_memory_operand(
    instruction: &Instruction,
    size: usize,
    memory: &dyn Memory,
    facts: &mut Facts,
    regs: &BTreeMap<Register, Expr>,
) -> Expr {
    let base = instruction.memory_base();
    let disp = instruction.memory_displacement64() as i64;
    if base == Register::RIP {
        let address = instruction.ip_rel_memory_address() as usize;
        let Some(value) = read_sized(memory, address, size) else {
            return Expr::Unknown;
        };
        if size == 8 && is_pointer_value(value) {
            return Expr::PoolPtr {
                global: address,
                desc: value as usize,
            };
        }
        return Expr::Global { value };
    }
    if base == Register::None {
        return Expr::Unknown;
    }
    let base_expr = regs
        .get(&base.full_register())
        .cloned()
        .unwrap_or(Expr::Unknown);
    match &base_expr {
        Expr::PoolPtr { global, desc } => {
            let Some(value) = read_sized(memory, add_disp(*desc, disp), size) else {
                return Expr::Unknown;
            };
            observe_pool_field(facts, *global, *desc, disp, value, size);
            Expr::PoolField { value }
        }
        Expr::Addr(address) => {
            let Some(value) = read_sized(memory, add_disp(*address, disp), size) else {
                return Expr::Unknown;
            };
            Expr::Global { value }
        }
        Expr::Const(value) => {
            let address = add_disp(*value as usize, disp);
            if let Some(loaded) = read_sized(memory, address, size) {
                Expr::Global { value: loaded }
            } else {
                Expr::Mem
            }
        }
        _ => Expr::Mem,
    }
}

fn observe_pool_field(
    facts: &mut Facts,
    global: usize,
    desc: usize,
    offset: i64,
    value: u64,
    size: usize,
) {
    let pool = facts.pools.entry(global).or_default();
    pool.global = global;
    pool.desc = desc;
    match offset {
        0 if size == 8 && is_pointer_value(value) => pool.base = Some(value as usize),
        8 if (1..=8).contains(&size) && value > 0 && value <= 0x10_0000 => {
            pool.stride = Some(value as u32);
        }
        0x30 if (1..=8).contains(&size) => pool.mask = Some(value),
        _ => {}
    }
}

fn binary_operand(
    instruction: &Instruction,
    op: BinOp,
    memory: &dyn Memory,
    facts: &mut Facts,
    regs: &mut BTreeMap<Register, Expr>,
) {
    if instruction.op_kind(0) != OpKind::Register {
        return;
    }
    let lhs = read_operand(instruction, 0, memory, facts, regs);
    let rhs = read_operand(instruction, 1, memory, facts, regs);
    let expr = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
    store_operand(instruction, 0, expr, facts, regs);
}

fn store_operand(
    instruction: &Instruction,
    index: u32,
    expr: Expr,
    facts: &mut Facts,
    regs: &mut BTreeMap<Register, Expr>,
) {
    if index >= instruction.op_count() {
        return;
    }
    match instruction.op_kind(index) {
        OpKind::Register => {
            let reg = instruction.op_register(index).full_register();
            let expr = if instruction.op_register(index).is_gpr32() {
                if let Expr::Const(value) = &expr {
                    Expr::Const(*value & 0xFFFF_FFFF)
                } else {
                    expr
                }
            } else {
                expr
            };
            regs.insert(reg, expr);
        }
        OpKind::Memory => {
            let size = instruction.memory_size().size();
            let base = instruction.memory_base();
            let disp = instruction.memory_displacement64() as i64;
            let base_expr = regs
                .get(&base.full_register())
                .cloned()
                .unwrap_or(Expr::Unknown);
            let offset = match base_expr {
                Expr::Out => Some(disp),
                Expr::Bin(BinOp::Add, lhs, rhs) => match (*lhs, *rhs) {
                    (Expr::Out, other) => other
                        .as_const()
                        .map(|value| disp.wrapping_add(value as i64)),
                    (other, Expr::Out) => other
                        .as_const()
                        .map(|value| disp.wrapping_add(value as i64)),
                    _ => None,
                },
                _ => None,
            };
            if let Some(offset) = offset {
                facts.stores.push(StoreFact { offset, size, expr });
            }
        }
        _ => {}
    }
}

fn build_layout(facts: &Facts, memory: &dyn Memory) -> Result<Ref16Layout, Ref16Error> {
    // Prefer a store whose expression still carries the index mask.
    let mut chosen: Option<(i64, usize, u64, u32)> = None;
    for store in &facts.stores {
        if store.offset != 0 && store.offset != 8 {
            continue;
        }
        if let Some((mask, shift)) = extract_mask_shift(&store.expr) {
            let size = if store.size == 0 || store.size > 8 {
                4
            } else {
                store.size
            };
            chosen = Some((store.offset, size, mask, shift));
            break;
        }
    }

    // A 16-byte SIMD store has no scalar mask expression; the pool mask or a
    // decoded AND immediate still supplies the mask, and the handle sits in
    // the low 32 bits of word 0.
    let fallback_store = facts
        .stores
        .iter()
        .find(|store| store.offset == 0 || store.offset == 8)
        .map(|store| {
            let size = if store.size == 0 || store.size > 8 {
                4
            } else {
                store.size
            };
            (store.offset, size)
        });
    let (handle_offset, handle_size, expr_mask, expr_shift) = match chosen {
        Some((offset, size, mask, shift)) => (offset as usize, size, Some(mask), shift),
        None => {
            let (offset, size) = fallback_store.unwrap_or((0, 4));
            (offset as usize, size, None, 0)
        }
    };
    if handle_offset != 0 && handle_offset != 8 {
        return Err(Ref16Error::Layout);
    }
    if !matches!(handle_size, 2 | 4 | 8) {
        return Err(Ref16Error::Layout);
    }

    let pool = facts
        .pools
        .values()
        .max_by_key(|pool| {
            u8::from(pool.base.is_some())
                + u8::from(pool.stride.is_some())
                + u8::from(pool.mask.is_some())
        })
        .ok_or(Ref16Error::Layout)?;

    let pool_base = pool.base.ok_or(Ref16Error::BadPool)?;
    if pool_base < MIN_POINTER || pool_base & 7 != 0 || !sane_pointer(pool_base) {
        return Err(Ref16Error::BadPool);
    }
    let stride = pool
        .stride
        .or_else(|| facts.imul_strides.first().copied())
        .ok_or(Ref16Error::Layout)?;
    if stride == 0 || stride > 0x10_0000 {
        return Err(Ref16Error::Layout);
    }
    let index_mask = expr_mask
        .or(pool.mask)
        .or_else(|| choose_and_mask(&facts.and_masks))
        .ok_or(Ref16Error::Layout)?;
    if index_mask == 0 || index_mask > u32::MAX as u64 {
        return Err(Ref16Error::Layout);
    }
    if expr_shift >= 64 {
        return Err(Ref16Error::Layout);
    }
    let layout = Ref16Layout {
        pool_base,
        stride,
        index_mask,
        index_shift: expr_shift,
        handle_offset,
        handle_size,
    };
    // Confirm the pool descriptor itself is still readable; this catches a
    // stale global or an unloaded descriptor before it is ever used.
    let mut probe = [0u8; 8];
    if !memory.read(pool.desc, &mut probe) {
        return Err(Ref16Error::Read);
    }
    Ok(layout)
}

fn choose_and_mask(masks: &[u64]) -> Option<u64> {
    masks
        .iter()
        .copied()
        .filter(|mask| *mask != 0 && *mask != u64::MAX && (*mask & mask.wrapping_add(1)) == 0)
        .max()
}

/// Pull `(mask, shift)` out of a handle expression: `(x >> shift) & mask`,
/// `(x & mask) << shift`, or `((x & mask) << shift) | gen_bits`.
fn extract_mask_shift(expr: &Expr) -> Option<(u64, u32)> {
    match expr {
        Expr::Bin(BinOp::And, lhs, rhs) => {
            let (mask, other) = if let Some(mask) = rhs.as_const() {
                (mask, lhs.as_ref())
            } else {
                (lhs.as_const()?, rhs.as_ref())
            };
            if mask == 0 || mask == u64::MAX {
                return None;
            }
            let shift = match other {
                Expr::Bin(BinOp::Shr, _, amount) => amount
                    .as_const()
                    .and_then(|value| u32::try_from(value).ok())
                    .unwrap_or(0),
                _ => 0,
            };
            Some((mask, shift))
        }
        Expr::Bin(BinOp::Or, lhs, rhs) => {
            extract_mask_shift(lhs).or_else(|| extract_mask_shift(rhs))
        }
        Expr::Bin(BinOp::Shl, inner, amount) => {
            let (mask, shift) = extract_mask_shift(inner)?;
            let extra = amount.as_const()?;
            let extra = u32::try_from(extra).ok()?;
            Some((mask, shift.checked_add(extra)?))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: usize = 0x1_4000_0000;
    const GLOBAL: usize = 0x1_4000_1000;
    const DESC: usize = 0x1_5000_0000;
    const POOL: usize = 0x1_6000_0000;
    const STRIDE: u32 = 0x100;
    const MASK: u64 = 0x1_FFFF;
    const VTABLE: usize = 0x1_4000_5000;

    struct MapMemory {
        bytes: BTreeMap<usize, u8>,
    }

    impl MapMemory {
        fn new() -> Self {
            Self {
                bytes: BTreeMap::new(),
            }
        }

        fn write(&mut self, address: usize, data: &[u8]) {
            for (index, byte) in data.iter().enumerate() {
                self.bytes.insert(address + index, *byte);
            }
        }

        fn write_u32(&mut self, address: usize, value: u32) {
            self.write(address, &value.to_le_bytes());
        }

        fn write_u64(&mut self, address: usize, value: u64) {
            self.write(address, &value.to_le_bytes());
        }
    }

    impl Memory for MapMemory {
        fn read(&self, address: usize, out: &mut [u8]) -> bool {
            for (index, slot) in out.iter_mut().enumerate() {
                let Some(byte) = self.bytes.get(&(address + index)) else {
                    return false;
                };
                *slot = *byte;
            }
            true
        }
    }

    fn synthetic_code() -> Vec<u8> {
        // push r14; push rsi; push rdi; push rbx; sub rsp, 0x38
        let mut code = vec![0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x38];
        // mov rsi, rdx (save out pointer)
        code.extend([0x48, 0x89, 0xD6]);
        // mov rax, [rip + disp] (pool descriptor global)
        let disp_at = code.len() + 3;
        code.extend([0x48, 0x8B, 0x05, 0, 0, 0, 0]);
        let next = CODE + code.len();
        let disp = (GLOBAL as isize - next as isize) as i32;
        code[disp_at..disp_at + 4].copy_from_slice(&disp.to_le_bytes());
        code.extend([0x4C, 0x8B, 0x08]); // mov r9, [rax]        pool base
        code.extend([0x44, 0x8B, 0x50, 0x08]); // mov r10d, [rax+8] stride
        code.extend([0x48, 0x89, 0xC8]); // mov rax, rcx
        code.extend([0x4C, 0x29, 0xC8]); // sub rax, r9
        code.extend([0x31, 0xD2]); // xor edx, edx
        code.extend([0x49, 0xF7, 0xF2]); // div r10
        code.extend([0x25, 0xFF, 0xFF, 0x01, 0x00]); // and eax, 0x1FFFF
        code.extend([0x89, 0x06]); // mov [rsi], eax
        code.extend([0x48, 0xC7, 0x46, 0x08, 0, 0, 0, 0]); // mov qword [rsi+8], 0
        code.push(0xC3);
        code
    }

    fn synthetic_memory() -> MapMemory {
        let mut memory = MapMemory::new();
        memory.write(CODE, &synthetic_code());
        memory.write_u64(GLOBAL, DESC as u64);
        memory.write_u64(DESC, POOL as u64);
        memory.write_u32(DESC + 8, STRIDE);
        memory.write_u32(DESC + 0x30, MASK as u32);
        for slot in 0..16usize {
            let entity = POOL + slot * STRIDE as usize;
            memory.write_u64(entity, VTABLE as u64);
            memory.write(entity + 0x30, &[4]);
        }
        memory
    }

    #[test]
    fn runtime_disassembly_finds_pool_stride_and_mask() {
        let memory = synthetic_memory();
        let code = synthetic_code();
        let layout = analyze(&code, CODE, &memory).unwrap();
        assert_eq!(layout.pool_base, POOL);
        assert_eq!(layout.stride, STRIDE);
        assert_eq!(layout.index_mask, MASK);
        assert_eq!(layout.index_shift, 0);
        assert_eq!(layout.handle_offset, 0);
        assert_eq!(layout.handle_size, 4);
        assert_eq!(
            layout.pool_line(),
            "handle: pool 0x160000000 stride 256 mask 131071"
        );
    }

    #[test]
    fn handle_round_trips_through_the_games_packing_and_back() {
        let memory = synthetic_memory();
        let layout = analyze(&synthetic_code(), CODE, &memory).unwrap();
        for index in [0usize, 1, 7, 15] {
            let entity = POOL + index * STRIDE as usize;
            // A live handle carries generation/flags above the index bits.
            let tag = if index == 0 { 0x5A5A_0001u64 << 17 } else { 0 };
            let ref16 = layout.pack_with_tag(entity, tag).unwrap();
            assert_eq!(ref16[0] & MASK, index as u64);
            assert_eq!(layout.resolve(ref16, &memory), Ok(entity));
            // Generation/flags live above the index bits and are masked off.
            let tagged = layout.pack_with_tag(entity, 0xB4B4_0000u64).unwrap();
            assert_ne!(tagged[0] >> 17, 0);
            assert_eq!(layout.resolve(tagged, &memory), Ok(entity));
        }
        // A zero reference is not a handle.
        assert_eq!(layout.resolve([0, 0], &memory), Err(Ref16Error::BadHandle));
    }

    #[test]
    fn a_bad_handle_gives_nothing() {
        let memory = synthetic_memory();
        let layout = analyze(&synthetic_code(), CODE, &memory).unwrap();
        assert_eq!(layout.resolve([0, 0], &memory), Err(Ref16Error::BadHandle));
        // Index points outside the populated slots: the pointer does not read
        // as an entity, so it returns nothing rather than crashing.
        assert_eq!(
            layout.resolve([0x1_FFFF, 0], &memory),
            Err(Ref16Error::BadHandle)
        );
        // A handle whose entity has a zero first word is refused.
        let mut broken = memory;
        broken.write_u64(POOL + 2 * STRIDE as usize, 0);
        assert_eq!(layout.resolve([2, 0], &broken), Err(Ref16Error::BadHandle));
    }

    #[test]
    fn null_or_odd_pool_and_entity_pointers_turn_the_path_off() {
        let mut null_pool = synthetic_memory();
        null_pool.write_u64(DESC, 0);
        assert_eq!(
            analyze(&synthetic_code(), CODE, &null_pool),
            Err(Ref16Error::BadPool)
        );

        let mut odd_pool = synthetic_memory();
        odd_pool.write_u64(DESC, (POOL + 1) as u64);
        assert_eq!(
            analyze(&synthetic_code(), CODE, &odd_pool),
            Err(Ref16Error::BadPool)
        );

        let memory = synthetic_memory();
        let mut layout = analyze(&synthetic_code(), CODE, &memory).unwrap();
        layout.pool_base = POOL + 1;
        assert_eq!(layout.resolve([1, 0], &memory), Err(Ref16Error::BadPool));
        layout.pool_base = POOL;
        let mut odd_entity = memory;
        odd_entity.write_u64(POOL + STRIDE as usize, (VTABLE + 1) as u64);
        assert_eq!(
            layout.resolve([1, 0], &odd_entity),
            Err(Ref16Error::BadHandle)
        );
    }

    #[test]
    fn code_without_pool_layout_turns_the_path_off() {
        let memory = synthetic_memory();
        // A function that only returns its first argument has no pool layout.
        let code = [0x48, 0x89, 0xC8, 0xC3];
        assert_eq!(analyze(&code, CODE, &memory), Err(Ref16Error::Layout));
    }
}
