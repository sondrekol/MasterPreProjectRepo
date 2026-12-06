use crate::options::SearchParams;
use crate::binary::{BinaryFile, Endianness, Opcode, Instruction};
use std::collections::HashMap;
use std::fmt;
use crate::utils::{is_op, operand_imm};

type CallAddressResolver = fn(opcode: &Opcode, instruction: &Instruction) -> Vec<i128>;

type ChanceModel = fn(opcode: &Opcode, instruction: &Instruction, binary: &BinaryFile) -> f64;



fn operand_len(opcode: &Opcode, instruction: &Instruction) -> usize {
    instruction.len - opcode.opcode_len
}

fn signed_operand(opcode: &Opcode, instruction: &Instruction) -> i128 {
    let k = operand_len(opcode, instruction);
    let a = operand_imm(opcode, instruction) as i128;
    if k == 0 {
        0
    } else if (a >> (k - 1)) & 1 == 1 {
        a - (1i128 << k)
    } else {
        a
    }
}

fn pc_relative(opcode: &Opcode, instruction: &Instruction, scale: i128) -> Vec<i128> {
    return vec![instruction.addr as i128 + scale * signed_operand(opcode, instruction)];
}

const PC_REL_ADDRESS_RESOLVE: CallAddressResolver = |opcode: &Opcode, instruction: &Instruction| pc_relative(opcode, instruction, 1);
const PC_REL_X2_ADDRESS_RESOLVE: CallAddressResolver = |opcode: &Opcode, instruction: &Instruction| pc_relative(opcode, instruction, 2);
const PC_REL_X4_ADDRESS_RESOLVE: CallAddressResolver = |opcode: &Opcode, instruction: &Instruction| pc_relative(opcode, instruction, 4);


const ABS_IMM_ADDR_RESOLVE: CallAddressResolver = |opcode: &Opcode, instruction: &Instruction| {
    return vec![operand_imm(opcode, instruction) as i128];
};


fn count_between(lo: i128, hi: i128) -> i128 {
    if hi < lo { 0 } else { hi - lo + 1 }
}

fn floor_div(a: i128, b: i128) -> i128 {
    let q = a / b;
    if (a % b != 0) && ((a < 0) != (b < 0)) { q - 1 } else { q }
}

fn ceil_div(a: i128, b: i128) -> i128 {
    -floor_div(-a, b)
}

fn pc_relative_chance(opcode: &Opcode, instruction: &Instruction, binary: &BinaryFile, scale: i128) -> f64 {
    let k = operand_len(opcode, instruction);
    let pc = instruction.addr as i128;
    let (start, end) = (binary.start_addr as i128, binary.end_addr as i128);
    if k == 0 {
        return if pc >= start && pc <= end { 1.0 } else { 0.0 };
    }
    let (omin, omax) = (-(1i128 << (k - 1)), (1i128 << (k - 1)) - 1);
    let lo = ceil_div(start - pc, scale).max(omin);
    let hi = floor_div(end - pc, scale).min(omax);
    count_between(lo, hi) as f64 / (1u128 << k) as f64
}

/// Random unsigned k-bit operand a: P(start <= scale*a <= end).
fn absolute_chance(opcode: &Opcode, instruction: &Instruction, binary: &BinaryFile, scale: i128) -> f64 {
    let k = operand_len(opcode, instruction);
    let (start, end) = (binary.start_addr as i128, binary.end_addr as i128);
    let lo = ceil_div(start, scale).max(0);
    let hi = floor_div(end, scale).min((1i128 << k) - 1);
    count_between(lo, hi) as f64 / (1u128 << k) as f64
}

const PC_REL_CHANCE: ChanceModel = |o: &Opcode, i: &Instruction, b: &BinaryFile| pc_relative_chance(o, i, b, 1);
const PC_REL_X2_CHANCE: ChanceModel = |o: &Opcode, i: &Instruction, b: &BinaryFile| pc_relative_chance(o, i, b, 2);
const PC_REL_X4_CHANCE: ChanceModel = |o: &Opcode, i: &Instruction, b: &BinaryFile| pc_relative_chance(o, i, b, 4);
const ABS_IMM_CHANCE: ChanceModel = |o: &Opcode, i: &Instruction, b: &BinaryFile| absolute_chance(o, i, b, 1);


pub struct AddressResolver {
    pub name: &'static str,
    pub resolve: CallAddressResolver,
    pub chance: ChanceModel,
}

pub static ADDR_RESOLVERS: [AddressResolver; 4] = [
    AddressResolver { name: "pc_relative",    resolve: PC_REL_ADDRESS_RESOLVE,    chance: PC_REL_CHANCE },
    AddressResolver { name: "pc_relative_x2", resolve: PC_REL_X2_ADDRESS_RESOLVE, chance: PC_REL_X2_CHANCE },
    AddressResolver { name: "pc_relative_x4", resolve: PC_REL_X4_ADDRESS_RESOLVE, chance: PC_REL_X4_CHANCE },
    AddressResolver { name: "abs_immediate",  resolve: ABS_IMM_ADDR_RESOLVE,      chance: ABS_IMM_CHANCE },
];

pub static ENDIANNESSES: [Endianness; 2] = [Endianness::Big, Endianness::Little];


#[derive(Clone, Copy, Debug)]
pub struct CallValidity {
    pub occurrences: usize,
    pub valid_targets: usize,
    pub expected_valid: f64,
    pub distinct_operands: usize,
    pub ret_instr: Option<Instruction>,
    pub ret_instr_occurrences: usize,
}

impl CallValidity {

    pub fn score(&self) -> f64 {

        if self.occurrences == 0 {
            return 0.0;
        }
        if self.valid_targets == 0 {
            return 0.0;
        }
        (self.valid_targets as f64 - self.expected_valid)
            * (self.distinct_operands as f64 / self.occurrences as f64)
            * (self.ret_instr_occurrences as f64 / self.valid_targets as f64)
    }
}


fn check_call_validity(opcode: &Opcode, binary: &BinaryFile, resolver: &AddressResolver) -> CallValidity {
    let mut occurences: usize = 0;
    let mut valid_targets: usize = 0;
    let mut expected: f64 = 0.0;

    let mut operands: Vec<u128> = Vec::new();// ! Better to use a HashSet for uniqueness instead of sorting and deduping later

    let (start, end) = (binary.start_addr as i128, binary.end_addr as i128);

    let mut common_prefix: HashMap<u128, usize> = HashMap::new();
    
    for instruction in binary.instructions.iter() {
        if is_op(opcode, instruction) {
            occurences += 1;
            operands.push(operand_imm(opcode, instruction));
            let address = (resolver.resolve)(opcode, instruction)[0];
            if address <= end && address >= start {
                valid_targets += 1;
                let idx = binary.addr_to_index(address as usize).unwrap_or(0);
                if idx > 0 {
                    let prev_instruction = &binary.instructions[idx - 1];
                    *common_prefix.entry(prev_instruction.raw).or_insert(0) += 1;
                }
            }
            expected += (resolver.chance)(opcode, instruction, binary);//kanskje skrive denne mer generelt
        }
    }
    
    operands.sort_unstable();
    operands.dedup();

    let (ret_instr, ret_instr_occurrences) = common_prefix
        .iter()
        .max_by_key(|(_, count)| *count)
        .map(|(raw, count)| (Instruction { raw: *raw, len: 0, addr: 0 }, *count))
        .unwrap_or((Instruction { raw: 0, len: 0, addr: 0 }, 0));

    CallValidity {
        occurrences: occurences,
        valid_targets,
        expected_valid: expected,
        distinct_operands: operands.len(),
        ret_instr: Some(ret_instr),
        ret_instr_occurrences: ret_instr_occurrences
    }
    
}

/// One coordinate in the parameter space the search runs through.
// TODO: ret opcode
#[derive(Clone, Copy)]
pub struct SearchPoint {
    pub call_opcode: Opcode,
    pub addr_resolver: &'static AddressResolver,
    pub endian: Endianness,
}

impl fmt::Display for SearchPoint {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let len = self.call_opcode.opcode_len;
        let value = self.call_opcode.opcode >> (64 - len);
        return write!(
            f,
            "call_opcode={:0width$b} (len={}, value=0x{:x}, raw={:016x}) addr_resolver={} endian={}",
            value, len, value, self.call_opcode.opcode, self.addr_resolver.name, self.endian,
            width = len
        );
    }
}

/// A search point together with its score.
#[derive(Clone, Copy)]
pub struct SearchResult {
    pub point: SearchPoint,
    pub address_validity: f64,
    pub validity: CallValidity,
}

impl fmt::Display for SearchResult {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let v = &self.validity;
        return write!(
            f,
            "{} score={:.3} occurrences={} valid_targets={} expected_valid={:.1} distinct_operands={}",
            self.point, self.address_validity, v.occurrences, v.valid_targets, v.expected_valid, v.distinct_operands
        );
    }
}


// TODO: Locking of certain parameters
/// Iterates over every combination of
///   endianness (ENDIANNESSES)
///   x call opcode length (opcode_minlen..=opcode_maxlen)
///   x call opcode value (0..2^len)
///   x address resolver (ADDR_RESOLVERS).
/// The resolver changes fastest, then the opcode value, then the length, then the byte order.
pub struct ParamIterator {
    min_len: usize,
    max_len: usize,
    endian_idx: usize,
    call_len: usize,
    call_opcode: u64,
    resolver_idx: usize,
}

impl ParamIterator {
    pub fn new(params: &SearchParams) -> Self {
        ParamIterator {
            min_len: params.opcode_minlen,
            max_len: params.opcode_maxlen,
            endian_idx: 0,
            call_len: params.opcode_minlen,
            call_opcode: 0,
            resolver_idx: 0,
        }
    }
}

impl Iterator for ParamIterator {
    type Item = SearchPoint;

    fn next(&mut self) -> Option<Self::Item> {
        // Opcode::new shifts the opcode into a u64, so the length must be 1..=64
        if self.min_len == 0 || self.max_len > 64 || self.min_len > self.max_len
            || self.endian_idx >= ENDIANNESSES.len() {
            return None;
        }

        let point = SearchPoint {
            call_opcode: Opcode::new(self.call_opcode, self.call_len),
            addr_resolver: &ADDR_RESOLVERS[self.resolver_idx],
            endian: ENDIANNESSES[self.endian_idx],
        };

        // Advance to the next coordinate
        self.resolver_idx += 1;
        if self.resolver_idx == ADDR_RESOLVERS.len() {
            self.resolver_idx = 0;
            self.call_opcode += 1;
            // Number of opcodes of this length, written so that len=64 cannot overflow
            let count_exhausted = self.call_len == 64 && self.call_opcode == 0
                || self.call_len < 64 && self.call_opcode >= (1u64 << self.call_len);
            if count_exhausted {
                self.call_opcode = 0;
                self.call_len += 1;
                if self.call_len > self.max_len {
                    self.call_len = self.min_len;
                    self.endian_idx += 1;
                }
            }
        }

        Some(point)
    }
}

/// One view of the code section per byte order.
pub struct Search {
    params: SearchParams,
    binaries: Vec<(Endianness, BinaryFile)>, //? wtf is this????
    pub best: Option<SearchResult>,
}


impl Search {
    pub fn new(params: SearchParams, binaries: Vec<(Endianness, BinaryFile)>) -> Self {
        Search { params, binaries, best: None }
    }

    fn binary(&self, endian: Endianness) -> Option<&BinaryFile> {
        self.binaries.iter().find(|(e, _)| *e == endian).map(|(_, b)| b)
    }

    pub fn start(&mut self){
        for point in ParamIterator::new(&self.params) {
            // byte orders that were not loaded (see --endian) are skipped
            let Some(binary) = self.binary(point.endian) else { continue };

            let validity = check_call_validity(&point.call_opcode, binary, point.addr_resolver);

            let address_validity = validity.score();

            // strictly better score wins; on a tie, more valid targets wins (iteration
            // order no longer decides)
            let is_better = match &self.best {
                None => true,
                Some(best) => address_validity > best.address_validity
                    || (address_validity == best.address_validity && validity.valid_targets > best.validity.valid_targets),
            };

            if is_better {
                let result = SearchResult { point, address_validity, validity };
                println!("New best: {}", result);
                self.best = Some(result);
            }
        }
    }
}