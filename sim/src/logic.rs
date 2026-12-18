//! Three-valued logic: 0, 1 and X (unknown, like VHDL's 'U' before a value
//! is assigned).

pub const ZERO: u8 = 0;
pub const ONE: u8 = 1;
pub const X: u8 = 2;

pub fn not(a: u8) -> u8 {
    match a {
        ZERO => ONE,
        ONE => ZERO,
        _ => X,
    }
}

pub fn and(a: u8, b: u8) -> u8 {
    if a == ZERO || b == ZERO {
        ZERO
    } else if a == ONE && b == ONE {
        ONE
    } else {
        X
    }
}

pub fn or(a: u8, b: u8) -> u8 {
    if a == ONE || b == ONE {
        ONE
    } else if a == ZERO && b == ZERO {
        ZERO
    } else {
        X
    }
}

pub fn xor(a: u8, b: u8) -> u8 {
    if a == X || b == X { X } else { a ^ b }
}

/// `s ? b : a`. With an unknown select the result is known only when both
/// inputs agree.
pub fn mux(s: u8, a: u8, b: u8) -> u8 {
    match s {
        ZERO => a,
        ONE => b,
        _ if a == b => a,
        _ => X,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_only_where_it_matters() {
        assert_eq!(and(ZERO, X), ZERO);
        assert_eq!(and(ONE, X), X);
        assert_eq!(or(ONE, X), ONE);
        assert_eq!(or(ZERO, X), X);
        assert_eq!(xor(ONE, X), X);
        assert_eq!(xor(ONE, ONE), ZERO);
        assert_eq!(not(X), X);
        assert_eq!(mux(X, ONE, ONE), ONE);
        assert_eq!(mux(X, ONE, ZERO), X);
        assert_eq!(mux(ONE, ZERO, ONE), ONE);
    }
}
