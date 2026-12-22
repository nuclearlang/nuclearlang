//! The exact numbers: `bigint` and `bigdouble` (nuclear-base.md §5.1, library.md §5.1).

use super::int;
use crate::interp::Interp;
use crate::value::*;
use nuclear_syntax::ast::BinaryOp;
use num_bigint::{BigInt, Sign};
use std::cmp::Ordering;
use std::sync::Arc;

/// An exact decimal: `digits / 10^scale`, kept without trailing zeros.
#[derive(Clone, PartialEq, Eq)]
pub struct Dec {
    pub digits: BigInt,
    pub scale: u32,
}

fn ten(n: u32) -> BigInt {
    BigInt::from(10).pow(n)
}

fn sign_of(n: &BigInt) -> i64 {
    match n.sign() {
        Sign::Minus => -1,
        Sign::NoSign => 0,
        Sign::Plus => 1,
    }
}

/// `a / b` rounded half away from zero.
fn div_round(a: &BigInt, b: &BigInt) -> BigInt {
    let (q, r) = (a / b, a % b);
    if r.magnitude() * 2u32 >= *b.magnitude() {
        if (a.sign() == Sign::Minus) != (b.sign() == Sign::Minus) { q - 1 } else { q + 1 }
    } else {
        q
    }
}

impl Dec {
    fn new(digits: BigInt, scale: u32) -> Dec {
        let mut d = Dec { digits, scale };
        while d.scale > 0 && (&d.digits % 10u32).sign() == Sign::NoSign {
            d.digits /= 10;
            d.scale -= 1;
        }
        d
    }

    fn whole(n: BigInt) -> Dec {
        Dec { digits: n, scale: 0 }
    }

    /// An optional sign, digits, a decimal part and an exponent; `None` for any other text.
    pub fn parse(text: &str) -> Option<Dec> {
        let (mantissa, exponent) = match text.find(['e', 'E']) {
            Some(i) => (&text[..i], text[i + 1..].parse::<i32>().ok()?),
            None => (text, 0),
        };
        let (whole, decimals) = match mantissa.split_once('.') {
            Some((w, d)) if !d.is_empty() => (w, d),
            Some(_) => return None,
            None => (mantissa, ""),
        };
        let unsigned = whole.strip_prefix(['-', '+']).unwrap_or(whole);
        if unsigned.is_empty() || !unsigned.bytes().chain(decimals.bytes()).all(|c| c.is_ascii_digit()) {
            return None;
        }
        let digits: BigInt = format!("{whole}{decimals}").parse().ok()?;
        let scale = decimals.len() as i32 - exponent;
        Some(if scale >= 0 { Dec::new(digits, scale as u32) } else { Dec::new(digits * ten(-scale as u32), 0) })
    }

    /// The shortest exact text with at least one decimal and no exponent.
    pub fn text(&self) -> String {
        let digits = self.digits.magnitude().to_string();
        let sign = if self.digits.sign() == Sign::Minus { "-" } else { "" };
        let scale = self.scale as usize;
        if scale == 0 {
            return format!("{sign}{digits}.0");
        }
        let padded = format!("{digits:0>width$}", width = scale + 1);
        format!("{sign}{}.{}", &padded[..padded.len() - scale], &padded[padded.len() - scale..])
    }

    /// Both numbers over the same power of ten.
    fn aligned(&self, other: &Dec) -> (BigInt, BigInt, u32) {
        let scale = self.scale.max(other.scale);
        (&self.digits * ten(scale - self.scale), &other.digits * ten(scale - other.scale), scale)
    }

    fn truncated(&self) -> BigInt {
        &self.digits / ten(self.scale)
    }

    /// Rounded half away from zero to `places` decimals.
    fn rounded(&self, places: u32) -> Dec {
        if places >= self.scale {
            return self.clone();
        }
        Dec::new(div_round(&self.digits, &ten(self.scale - places)), places)
    }

    fn fixed(&self, places: u32) -> String {
        let r = self.rounded(places);
        let digits = (&r.digits * ten(places - r.scale)).magnitude().to_string();
        let sign = if r.digits.sign() == Sign::Minus { "-" } else { "" };
        if places == 0 {
            return format!("{sign}{digits}");
        }
        let padded = format!("{digits:0>width$}", width = places as usize + 1);
        let cut = padded.len() - places as usize;
        format!("{sign}{}.{}", &padded[..cut], &padded[cut..])
    }
}

pub fn big(n: BigInt) -> Value {
    Value::BigInt(Arc::new(n))
}

pub fn dec(d: Dec) -> Value {
    Value::BigDouble(Arc::new(d))
}

/// The value of a number as an exact decimal: a double through its shortest text.
fn to_dec(v: &Value) -> Option<Dec> {
    match v {
        Value::BigDouble(d) => Some((**d).clone()),
        Value::BigInt(n) => Some(Dec::whole((**n).clone())),
        Value::Int(i) => Some(Dec::whole(BigInt::from(*i))),
        Value::Double(d) if d.is_finite() => Dec::parse(&format!("{d}")),
        _ => None,
    }
}

fn to_big(v: &Value) -> Option<BigInt> {
    match v {
        Value::BigInt(n) => Some((**n).clone()),
        Value::Int(i) => Some(BigInt::from(*i)),
        _ => None,
    }
}

/// A value where the declared type is exact: a literal takes the exact type of its place.
pub fn coerce(v: Value, type_name: &str) -> Value {
    match (type_name, &v) {
        ("bigint", Value::Int(i)) => big(BigInt::from(*i)),
        ("bigdouble", Value::Int(_) | Value::Double(_) | Value::BigInt(_)) => to_dec(&v).map(dec).unwrap_or(v),
        _ => v,
    }
}

/// A literal written where an exact number goes: the exact value of its text.
pub fn literal(text: &str, negative: bool, type_name: &str) -> Option<Value> {
    let text = text.replace('_', "");
    let text = if negative { format!("-{text}") } else { text };
    match type_name {
        "bigint" => text.parse::<BigInt>().ok().map(big),
        "bigdouble" => Dec::parse(&text).map(dec),
        _ => None,
    }
}

pub fn is_exact(v: &Value) -> bool {
    matches!(v, Value::BigInt(_) | Value::BigDouble(_))
}

enum Pair {
    Whole(BigInt, BigInt),
    Decimal(Dec, Dec),
}

fn pair(l: &Value, r: &Value) -> Option<Pair> {
    if !is_exact(l) && !is_exact(r) {
        return None;
    }
    if matches!(l, Value::BigDouble(_)) || matches!(r, Value::BigDouble(_)) {
        return Some(Pair::Decimal(to_dec(l)?, to_dec(r)?));
    }
    Some(Pair::Whole(to_big(l)?, to_big(r)?))
}

pub fn compare(l: &Value, r: &Value) -> Option<Ordering> {
    Some(match pair(l, r)? {
        Pair::Whole(a, b) => a.cmp(&b),
        Pair::Decimal(a, b) => {
            let (x, y, _) = a.aligned(&b);
            x.cmp(&y)
        }
    })
}

pub fn equals(l: &Value, r: &Value) -> bool {
    compare(l, r) == Some(Ordering::Equal)
}

pub fn operator(it: &Interp, op: BinaryOp, l: &Value, r: &Value) -> Option<R> {
    if op == BinaryOp::Pow && is_exact(l) {
        return Some(match r {
            Value::Int(n) if *n >= 0 => Ok(match l {
                Value::BigInt(a) => big(a.pow(*n as u32)),
                Value::BigDouble(a) => dec(Dec::new(a.digits.pow(*n as u32), a.scale * *n as u32)),
                _ => Value::Null,
            }),
            _ => Err(it.error("the exponent of an exact number is an int that is not negative")),
        });
    }
    let zero = |n: &BigInt| n.sign() == Sign::NoSign;
    Some(Ok(match (op, pair(l, r)?) {
        (BinaryOp::Add, Pair::Whole(a, b)) => big(a + b),
        (BinaryOp::Sub, Pair::Whole(a, b)) => big(a - b),
        (BinaryOp::Mul, Pair::Whole(a, b)) => big(a * b),
        (BinaryOp::IntDiv | BinaryOp::Rem, Pair::Whole(_, b)) if zero(&b) => {
            return Some(Err(it.error("division by zero")));
        }
        (BinaryOp::IntDiv, Pair::Whole(a, b)) => big(a / b),
        (BinaryOp::Rem, Pair::Whole(a, b)) => big(a % b),
        (BinaryOp::Add | BinaryOp::Sub, Pair::Decimal(a, b)) => {
            let (x, y, scale) = a.aligned(&b);
            dec(Dec::new(if op == BinaryOp::Add { x + y } else { x - y }, scale))
        }
        (BinaryOp::Mul, Pair::Decimal(a, b)) => dec(Dec::new(a.digits * b.digits, a.scale + b.scale)),
        (BinaryOp::Div | BinaryOp::IntDiv | BinaryOp::Rem, Pair::Decimal(_, b)) if zero(&b.digits) => {
            return Some(Err(it.error("division by zero")));
        }
        (BinaryOp::Div, Pair::Decimal(a, b)) => {
            // rounded to the larger of 20 and the decimals of each side
            let scale = 20.max(a.scale).max(b.scale);
            dec(Dec::new(div_round(&(a.digits * ten(scale + b.scale - a.scale)), &b.digits), scale))
        }
        (BinaryOp::IntDiv, Pair::Decimal(a, b)) => {
            let (x, y, _) = a.aligned(&b);
            big(x / y)
        }
        (BinaryOp::Rem, Pair::Decimal(a, b)) => {
            let (x, y, scale) = a.aligned(&b);
            dec(Dec::new(x % y, scale))
        }
        _ => return None,
    }))
}

/// `null` outside the integers every target holds.
fn to_int(n: &BigInt) -> Value {
    match i64::try_from(n) {
        Ok(i) if i.abs() <= 9_007_199_254_740_991 => Value::Int(i),
        _ => Value::Null,
    }
}

/// `toBigInt()` and `toBigDouble()` of an `int` or a `double`.
pub fn from_number(it: &Interp, v: &Value, name: &str) -> Option<R> {
    Some(match (name, v) {
        ("toBigInt", Value::Int(i)) => Ok(big(BigInt::from(*i))),
        ("toBigInt" | "toBigDouble", Value::Double(d)) if !d.is_finite() => {
            Err(it.error("a number that is not finite has no exact value"))
        }
        ("toBigInt", Value::Double(_)) => Ok(big(to_dec(v)?.truncated())),
        ("toBigDouble", Value::Int(_) | Value::Double(_)) => Ok(dec(to_dec(v)?)),
        _ => return None,
    })
}

/// `text.toBigInt()` and `text.toBigDouble()`: `null` when the text is not one.
pub fn from_text(text: &str, name: &str) -> Option<Value> {
    let text = text.trim();
    Some(match name {
        "toBigInt" => {
            let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
            let valid = !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit());
            valid.then(|| text.parse::<BigInt>().ok().map(big)).flatten().unwrap_or(Value::Null)
        }
        "toBigDouble" => Dec::parse(text).map(dec).unwrap_or(Value::Null),
        _ => return None,
    })
}

pub fn method(it: &Interp, v: &Value, name: &str, args: &Args) -> Option<R> {
    let other = || match args.pos.first().and_then(|o| compare(v, o)) {
        Some(order) => Ok(Value::Int(order as i64)),
        None => Err(it.error("compareTo takes a number of the same type")),
    };
    let places = || int(it, args, 0, "digits").map(|n| n.max(0) as u32);
    Some(match v {
        Value::BigInt(n) => Ok(match name {
            "abs" => big(BigInt::from(n.magnitude().clone())),
            "sign" => Value::Int(sign_of(n)),
            "toInt" => to_int(n),
            "toDouble" => Value::Double(n.to_string().parse().unwrap_or(f64::NAN)),
            "toBigDouble" => dec(Dec::whole((**n).clone())),
            "toBigInt" => v.clone(),
            "compareTo" => return Some(other()),
            "toString" => Value::str(n.to_string()),
            _ => return None,
        }),
        Value::BigDouble(d) => Ok(match name {
            "abs" => dec(Dec { digits: BigInt::from(d.digits.magnitude().clone()), scale: d.scale }),
            "sign" => Value::Int(sign_of(&d.digits)),
            "round" => big(d.rounded(0).digits),
            "truncate" | "toBigInt" => big(d.truncated()),
            "floor" | "ceil" => {
                let whole = d.truncated();
                let exact = Dec::whole(whole.clone()) == **d;
                let negative = d.digits.sign() == Sign::Minus;
                big(match (name, exact, negative) {
                    ("floor", false, true) => whole - 1,
                    ("ceil", false, false) => whole + 1,
                    _ => whole,
                })
            }
            "roundTo" => match places() {
                Ok(p) => dec(d.rounded(p)),
                Err(e) => return Some(Err(e)),
            },
            "toFixed" => match places() {
                Ok(p) => Value::str(d.fixed(p)),
                Err(e) => return Some(Err(e)),
            },
            "toInt" => to_int(&d.truncated()),
            "toDouble" => Value::Double(d.text().parse().unwrap_or(f64::NAN)),
            "toBigDouble" => v.clone(),
            "compareTo" => return Some(other()),
            "toString" => Value::str(d.text()),
            _ => return None,
        }),
        _ => return None,
    })
}
