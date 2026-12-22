//! `Bytes` (library.md §11).

use super::{int, opt_int, string};
use crate::interp::Interp;
use crate::value::*;
use std::sync::Arc;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn to_base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut n, mut bits) = (0u32, 0);
    for c in text.bytes().filter(|c| *c != b'=' && !c.is_ascii_whitespace()) {
        n = n << 6 | ALPHABET.iter().position(|a| *a == c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
        }
    }
    Some(out)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn of(bytes: Vec<u8>) -> Value {
    Value::Bytes(Arc::new(bytes))
}

pub fn static_call(it: &Interp, name: &str, args: Args) -> R {
    match name {
        "of" => Ok(of(it
            .items(args.pos.first().unwrap_or(&Value::Null))?
            .iter()
            .map(|v| if let Value::Int(i) = v { *i as u8 } else { 0 })
            .collect())),
        "fromBase64" => {
            from_base64(&string(it, &args, 0, "text")?).map(of).ok_or_else(|| it.error("the text is not base64"))
        }
        "fromHex" => {
            let text = string(it, &args, 0, "text")?;
            let digits: Option<Vec<u8>> =
                (0..text.len() / 2).map(|i| u8::from_str_radix(text.get(2 * i..2 * i + 2)?, 16).ok()).collect();
            match digits {
                Some(d) if text.len() % 2 == 0 => Ok(of(d)),
                _ => Err(it.error("the text is not hexadecimal")),
            }
        }
        _ => Err(it.error(format!("Bytes has no method {name}"))),
    }
}

pub fn property(b: &[u8], name: &str) -> Option<R> {
    (name == "length").then(|| Ok(Value::Int(b.len() as i64)))
}

pub fn method(it: &Interp, b: &[u8], name: &str, args: &Args) -> Option<R> {
    Some(Ok(match name {
        "toText" => Value::str(String::from_utf8_lossy(b)),
        "toList" => Value::list(b.iter().map(|x| Value::Int(*x as i64)).collect()),
        "toBase64" => Value::str(to_base64(b)),
        "toHex" => Value::str(hex(b)),
        "slice" => {
            let start = match int(it, args, 0, "start") {
                Ok(s) => s.clamp(0, b.len() as i64) as usize,
                Err(e) => return Some(Err(e)),
            };
            let end = opt_int(args, 1, "end").unwrap_or(i64::MAX).clamp(start as i64, b.len() as i64) as usize;
            of(b[start..end].to_vec())
        }
        _ => return None,
    }))
}
