pub mod op {
    pub const UNDEFINED: u32 = 1;
    pub const NAME: u32 = 5;
    pub const TELLS_OF_AN_ID: [u32; 4] = [NAME, 6, 71, 72];
    pub const LINE: u32 = 8;
    pub const EXTENDED_SET: u32 = 11;
    pub const EXTENDED: u32 = 12;
    pub const TYPE_VOID: u32 = 19;
    pub const TYPE_BOOL: u32 = 20;
    pub const TYPE_INT: u32 = 21;
    pub const TYPE_FLOAT: u32 = 22;
    pub const TYPE_VECTOR: u32 = 23;
    pub const TYPE_MATRIX: u32 = 24;
    pub const TYPE_ARRAY: u32 = 28;
    pub const TYPE_STRUCT: u32 = 30;
    pub const TYPE_POINTER: u32 = 32;
    pub const TYPE_FUNCTION: u32 = 33;
    pub const LAST_OF_THE_TYPES: u32 = 39;
    pub const TRUE: u32 = 41;
    pub const FALSE: u32 = 42;
    pub const CONSTANT: u32 = 43;
    pub const COMPOSITE: u32 = 44;
    pub const NULL: u32 = 46;
    pub const FUNCTION: u32 = 54;
    pub const PARAMETER: u32 = 55;
    pub const FUNCTION_END: u32 = 56;
    pub const CALL: u32 = 57;
    pub const VARIABLE: u32 = 59;
    pub const LOAD: u32 = 61;
    pub const STORE: u32 = 62;
    pub const ACCESS: u32 = 65;
    pub const ACCESS_IN_BOUNDS: u32 = 66;
    pub const EXTRACT_AT: u32 = 77;
    pub const INSERT_AT: u32 = 78;
    pub const SHUFFLE: u32 = 79;
    pub const CONSTRUCT: u32 = 80;
    pub const EXTRACT: u32 = 81;
    pub const INSERT: u32 = 82;
    pub const COPY: u32 = 83;
    pub const TRANSPOSE: u32 = 84;
    pub const FLOAT_TO_UNSIGNED: u32 = 109;
    pub const FLOAT_TO_SIGNED: u32 = 110;
    pub const SIGNED_TO_FLOAT: u32 = 111;
    pub const UNSIGNED_TO_FLOAT: u32 = 112;
    pub const BITCAST: u32 = 124;
    pub const INT_NEGATE: u32 = 126;
    pub const FLOAT_NEGATE: u32 = 127;
    pub const INT_ADD: u32 = 128;
    pub const FLOAT_ADD: u32 = 129;
    pub const INT_SUBTRACT: u32 = 130;
    pub const FLOAT_SUBTRACT: u32 = 131;
    pub const INT_MULTIPLY: u32 = 132;
    pub const FLOAT_MULTIPLY: u32 = 133;
    pub const UNSIGNED_DIVIDE: u32 = 134;
    pub const SIGNED_DIVIDE: u32 = 135;
    pub const FLOAT_DIVIDE: u32 = 136;
    pub const UNSIGNED_MODULO: u32 = 137;
    pub const SIGNED_MODULO: u32 = 139;
    pub const FLOAT_REMAINDER: u32 = 140;
    pub const FLOAT_MODULO: u32 = 141;
    pub const VECTOR_BY_SCALAR: u32 = 142;
    pub const MATRIX_BY_SCALAR: u32 = 143;
    pub const VECTOR_BY_MATRIX: u32 = 144;
    pub const MATRIX_BY_VECTOR: u32 = 145;
    pub const MATRIX_BY_MATRIX: u32 = 146;
    pub const DOT: u32 = 148;
    pub const ANY: u32 = 154;
    pub const ALL: u32 = 155;
    pub const IS_NAN: u32 = 156;
    pub const IS_INFINITE: u32 = 157;
    pub const LOGICAL_EQUAL: u32 = 164;
    pub const LOGICAL_AND: u32 = 167;
    pub const LOGICAL_NOT: u32 = 168;
    pub const SELECT: u32 = 169;
    pub const INT_EQUAL: u32 = 170;
    pub const UNSIGNED_MORE: u32 = 172;
    pub const SIGNED_MORE: u32 = 173;
    pub const UNSIGNED_AT_LEAST: u32 = 174;
    pub const SIGNED_AT_LEAST: u32 = 175;
    pub const UNSIGNED_LESS: u32 = 176;
    pub const SIGNED_LESS: u32 = 177;
    pub const UNSIGNED_AT_MOST: u32 = 178;
    pub const SIGNED_AT_MOST: u32 = 179;
    pub const FLOAT_EQUAL: u32 = 180;
    pub const FLOAT_UNORDERED_AT_LEAST: u32 = 191;
    pub const SHIFT_RIGHT: u32 = 194;
    pub const BITS_AND: u32 = 199;
    pub const BITS_NOT: u32 = 200;
    pub const BITS_REVERSED: u32 = 204;
    pub const BITS_COUNTED: u32 = 205;
    pub const DERIVATIVE: u32 = 207;
    pub const LAST_OF_THE_DERIVATIVES: u32 = 215;
    pub const PHI: u32 = 245;
    pub const LOOP_MERGE: u32 = 246;
    pub const SELECTION_MERGE: u32 = 247;
    pub const LABEL: u32 = 248;
    pub const BRANCH: u32 = 249;
    pub const BRANCH_IF: u32 = 250;
    pub const SWITCH: u32 = 251;
    pub const RETURN: u32 = 253;
    pub const RETURN_VALUE: u32 = 254;
    pub const UNREACHABLE: u32 = 255;
    pub const NO_LINE: u32 = 317;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    Type,
    Result,
    Id,
    Literal,
}

fn beside_the_result(op: u32, at: usize) -> Is {
    let ids = match op {
        op::EXTRACT | op::LOAD => 1,
        op::INSERT | op::SHUFFLE => 2,

        op::EXTENDED if at == 1 => return Is::Literal,
        op::VARIABLE if at == 0 => return Is::Literal,

        op::CONSTANT => 0,
        op::FUNCTION if at == 0 => return Is::Literal,
        _ => usize::MAX,
    };

    if at < ids { Is::Id } else { Is::Literal }
}

const fn of_a_type(op: u32, at: usize) -> Is {
    match (op, at) {
        (op::TYPE_INT | op::TYPE_FLOAT, _)
        | (op::TYPE_VECTOR | op::TYPE_MATRIX, 1)
        | (op::TYPE_POINTER, 0) => Is::Literal,

        _ => Is::Id,
    }
}

const fn gives_nothing(op: u32) -> bool {
    matches!(
        op,
        op::FUNCTION_END
            | op::STORE
            | op::LOOP_MERGE
            | op::SELECTION_MERGE
            | op::BRANCH
            | op::BRANCH_IF
            | op::SWITCH
            | op::RETURN
            | op::RETURN_VALUE
            | op::UNREACHABLE
    )
}

const fn of_what_gives_nothing(op: u32, at: usize) -> Is {
    match (op, at) {
        (op::STORE | op::LOOP_MERGE, 2..)
        | (op::SELECTION_MERGE, 1..)
        | (op::BRANCH_IF, 3..)
        | (op::SWITCH, 2..) => {
            if op == op::SWITCH && at % 2 == 1 {
                Is::Id
            } else {
                Is::Literal
            }
        }

        _ => Is::Id,
    }
}

pub fn operand(op: u32, at: usize) -> Is {
    if gives_nothing(op) {
        return of_what_gives_nothing(op, at);
    }

    if (op::TYPE_VOID..=op::LAST_OF_THE_TYPES).contains(&op)
        || op == op::LABEL
        || op == op::EXTENDED_SET
    {
        return match at {
            0 => Is::Result,
            _ if op == op::EXTENDED_SET => Is::Literal,
            at => of_a_type(op, at - 1),
        };
    }

    match at {
        0 => Is::Type,
        1 => Is::Result,
        at => beside_the_result(op, at - 2),
    }
}

pub fn result_of(op: u32, operands: &[u32]) -> Option<u32> {
    (0..2)
        .find(|at| operand(op, *at) == Is::Result)
        .and_then(|at| operands.get(at).copied())
}

pub fn named_by(op: u32, operands: &[u32]) -> impl Iterator<Item = u32> {
    operands
        .iter()
        .enumerate()
        .filter(move |(at, _)| matches!(operand(op, *at), Is::Type | Is::Id))
        .map(|(_, id)| *id)
}
