//! The operators (nuclear-base.md §6.1).

use crate::interp::Interp;
use crate::value::*;
use nuclear_syntax::ast::{BinaryOp, UnaryOp};
use std::cmp::Ordering;

/// The order of two values of the same kind; `None` when they have none.
pub fn compare(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Some(x.cmp(y)),
        (Value::Str(x), Value::Str(y)) => Some(x.cmp(y)),
        (Value::Bool(x), Value::Bool(y)) => Some(x.cmp(y)),
        _ => a.as_f64()?.partial_cmp(&b.as_f64()?),
    }
}

pub fn unary(it: &Interp, op: UnaryOp, v: &Value) -> R {
    Ok(match (op, v) {
        (UnaryOp::Neg, Value::Int(i)) => Value::Int(i.wrapping_neg()),
        (UnaryOp::Neg, Value::Double(d)) => Value::Double(-d),
        (UnaryOp::Neg, Value::BigInt(_) | Value::BigDouble(_)) => {
            return binary(it, BinaryOp::Sub, &Value::Int(0), v);
        }
        (UnaryOp::Not, v) => Value::Bool(!v.truthy()),
        (UnaryOp::BitNot, Value::Int(i)) => Value::Int(!i),
        (UnaryOp::Await, v) => it.wait(v.clone())?,
        _ => return Err(it.error(format!("this operator does not take {}", v.display()))),
    })
}

pub fn binary(it: &Interp, op: BinaryOp, l: &Value, r: &Value) -> R {
    use BinaryOp::*;
    if super::exact::is_exact(l) || super::exact::is_exact(r) {
        match op {
            Add | Sub | Mul | Div | Rem | IntDiv | Pow => {
                return super::operator(it, op, l, r).unwrap_or_else(|| {
                    Err(it.error(format!("`{}` does not take {} and {}", op.key(), l.display(), r.display())))
                });
            }
            _ => {}
        }
    }
    let bad = || it.error(format!("`{}` does not take {} and {}", op.key(), l.display(), r.display()));
    Ok(match op {
        Eq => Value::Bool(l.equals(r)),
        NotEq => Value::Bool(!l.equals(r)),
        Lt | Gt | LtEq | GtEq => {
            let Some(order) = super::compare_any(l, r) else {
                // a comparison with a value that is not a number (NaN) is false
                return if l.as_f64().is_some() && r.as_f64().is_some() { Ok(Value::Bool(false)) } else { Err(bad()) };
            };
            Value::Bool(match op {
                Lt => order == Ordering::Less,
                Gt => order == Ordering::Greater,
                LtEq => order != Ordering::Greater,
                _ => order != Ordering::Less,
            })
        }
        In => Value::Bool(match r {
            Value::List(items) => items.read().unwrap().iter().any(|x| x.equals(l)),
            Value::Str(text) => matches!(l, Value::Str(part) if text.contains(&**part)),
            Value::Map(m) => m.read().unwrap().contains_key(&l.key()),
            Value::Set(s) => s.read().unwrap().contains_key(&l.key()),
            _ => return Err(bad()),
        }),
        Range => match (l, r) {
            (Value::Int(a), Value::Int(b)) => Value::list((*a..*b).map(Value::Int).collect()),
            _ => return Err(bad()),
        },
        Add => match (l, r) {
            (Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_add(*b)),
            (Value::Str(a), b) => Value::str(format!("{a}{}", b.display())),
            (a, Value::Str(b)) => Value::str(format!("{}{b}", a.display())),
            (Value::List(a), Value::List(b)) => {
                Value::list(a.read().unwrap().iter().chain(b.read().unwrap().iter()).cloned().collect())
            }
            _ => match (l.as_f64(), r.as_f64()) {
                (Some(a), Some(b)) => Value::Double(a + b),
                _ => return super::operator(it, op, l, r).unwrap_or_else(|| Err(bad())),
            },
        },
        Sub | Mul => match (l, r) {
            (Value::Int(a), Value::Int(b)) => {
                Value::Int(if op == Sub { a.wrapping_sub(*b) } else { a.wrapping_mul(*b) })
            }
            _ => match (l.as_f64(), r.as_f64()) {
                (Some(a), Some(b)) => Value::Double(if op == Sub { a - b } else { a * b }),
                _ => return super::operator(it, op, l, r).unwrap_or_else(|| Err(bad())),
            },
        },
        Div => match (l.as_f64(), r.as_f64()) {
            (Some(a), Some(b)) => Value::Double(a / b),
            _ => return super::operator(it, op, l, r).unwrap_or_else(|| Err(bad())),
        },
        Rem => match (l, r) {
            (Value::Int(_), Value::Int(0)) => return Err(it.error("division by zero")),
            (Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_rem(*b)),
            _ => match (l.as_f64(), r.as_f64()) {
                (Some(a), Some(b)) => Value::Double(a % b),
                _ => return super::operator(it, op, l, r).unwrap_or_else(|| Err(bad())),
            },
        },
        IntDiv => match (l, r) {
            (Value::Int(_), Value::Int(0)) => return Err(it.error("division by zero")),
            (Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_div(*b)),
            _ => match (l.as_f64(), r.as_f64()) {
                (Some(a), Some(b)) => Value::Int((a / b).trunc() as i64),
                _ => return super::operator(it, op, l, r).unwrap_or_else(|| Err(bad())),
            },
        },
        Pow => match (l, r) {
            (Value::Int(a), Value::Int(b)) if *b >= 0 => match a.checked_pow(*b as u32) {
                Some(p) => Value::Int(p),
                None => Value::Double((*a as f64).powf(*b as f64)),
            },
            _ => match (l.as_f64(), r.as_f64()) {
                (Some(a), Some(b)) => Value::Double(a.powf(b)),
                _ => return super::operator(it, op, l, r).unwrap_or_else(|| Err(bad())),
            },
        },
        BitAnd | BitOr | BitXor | Shl | Shr | UShr => match (l, r) {
            (Value::Int(a), Value::Int(b)) => Value::Int(match op {
                BitAnd => a & b,
                BitOr => a | b,
                BitXor => a ^ b,
                Shl => a.wrapping_shl(*b as u32),
                Shr => a.wrapping_shr(*b as u32),
                _ => ((*a as u32) >> (*b as u32 & 31)) as i64,
            }),
            _ => return Err(bad()),
        },
        // these stop early: the evaluator answers them before their right side runs
        And => Value::Bool(l.truthy() && r.truthy()),
        Or => Value::Bool(l.truthy() || r.truthy()),
        Coalesce => {
            if l.is_null() {
                r.clone()
            } else {
                l.clone()
            }
        }
    })
}
