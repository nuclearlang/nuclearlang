//! Numbers and `Math` (library.md §5).

use super::{int, num};
use crate::interp::Interp;
use crate::value::*;
use std::sync::atomic::{AtomicU64, Ordering};

pub fn property(v: &Value, name: &str) -> Option<R> {
    let d = v.as_f64()?;
    Some(Ok(Value::Bool(match name {
        "isNaN" => d.is_nan(),
        "isFinite" => d.is_finite(),
        _ => return None,
    })))
}

/// Fixed decimals, a tie rounded away from zero.
pub fn fixed(d: f64, digits: usize) -> String {
    let scale = 10f64.powi(digits as i32);
    let scaled = d.abs() * scale;
    if scaled.fract() == 0.5 {
        let up = (scaled.floor() + 1.0) / scale;
        return format!("{:.*}", digits, if d < 0.0 { -up } else { up });
    }
    format!("{d:.digits$}")
}

pub fn method(it: &Interp, v: &Value, name: &str, args: &Args) -> Option<R> {
    let d = v.as_f64()?;
    let whole = |x: f64| match v {
        Value::Int(i) => Value::Int(*i),
        _ => Value::Int(x as i64),
    };
    Some(Ok(match name {
        "abs" => match v {
            Value::Int(i) => Value::Int(i.wrapping_abs()),
            _ => Value::Double(d.abs()),
        },
        "sign" => Value::Int(if d > 0.0 {
            1
        } else if d < 0.0 {
            -1
        } else {
            0
        }),
        "round" => whole(d.round()),
        "floor" => whole(d.floor()),
        "ceil" => whole(d.ceil()),
        "truncate" | "toInt" => whole(d.trunc()),
        "toDouble" => Value::Double(d),
        "toString" => Value::str(v.display()),
        "toFixed" => match int(it, args, 0, "digits") {
            Ok(n) => Value::str(fixed(d, n.max(0) as usize)),
            Err(e) => return Some(Err(e)),
        },
        "toRadix" => match (v, int(it, args, 0, "base")) {
            (Value::Int(i), Ok(base)) if (2..=36).contains(&base) => Value::str(radix(*i, base as u32)),
            (_, Err(e)) => return Some(Err(e)),
            _ => return Some(Err(it.error("toRadix takes an int and a base from 2 to 36"))),
        },
        _ => return None,
    }))
}

fn radix(n: i64, base: u32) -> String {
    let mut digits = Vec::new();
    let mut rest = n.unsigned_abs();
    loop {
        digits.push(char::from_digit((rest % base as u64) as u32, base).unwrap_or('0'));
        rest /= base as u64;
        if rest == 0 {
            break;
        }
    }
    if n < 0 {
        digits.push('-');
    }
    digits.iter().rev().collect()
}

pub fn math_get(it: &Interp, name: &str) -> R {
    match name {
        "pi" => Ok(Value::Double(std::f64::consts::PI)),
        "e" => Ok(Value::Double(std::f64::consts::E)),
        _ => Err(it.error(format!("Math has no member {name}"))),
    }
}

/// A `double` in `[0, 1)`: xorshift, seeded by the clock.
pub fn random() -> f64 {
    static STATE: AtomicU64 = AtomicU64::new(0);
    let mut x = STATE.load(Ordering::Relaxed);
    if x == 0 {
        x = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1)
            | 1;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    STATE.store(x, Ordering::Relaxed);
    (x >> 11) as f64 / (1u64 << 53) as f64
}

pub fn math_call(it: &Interp, name: &str, args: Args) -> R {
    let a = |i: usize| num(it, &args, i, "x");
    let both_int = matches!((args.pos.first(), args.pos.get(1)), (Some(Value::Int(_)), Some(Value::Int(_))));
    let pick = |d: f64| if both_int { Value::Int(d as i64) } else { Value::Double(d) };
    Ok(match name {
        "random" => Value::Double(random()),
        "min" => pick(a(0)?.min(a(1)?)),
        "max" => pick(a(0)?.max(a(1)?)),
        "clamp" => {
            let all_int = both_int && matches!(args.pos.get(2), Some(Value::Int(_)));
            let d = a(0)?.max(a(1)?).min(a(2)?);
            if all_int { Value::Int(d as i64) } else { Value::Double(d) }
        }
        "hypot" => Value::Double(a(0)?.hypot(a(1)?)),
        "atan2" => Value::Double(a(0)?.atan2(a(1)?)),
        _ => {
            let x = a(0)?;
            Value::Double(match name {
                "sqrt" => x.sqrt(),
                "cbrt" => x.cbrt(),
                "sin" => x.sin(),
                "cos" => x.cos(),
                "tan" => x.tan(),
                "asin" => x.asin(),
                "acos" => x.acos(),
                "atan" => x.atan(),
                "exp" => x.exp(),
                "log" => x.ln(),
                "log10" => x.log10(),
                "log2" => x.log2(),
                _ => return Err(it.error(format!("Math has no method {name}"))),
            })
        }
    })
}
