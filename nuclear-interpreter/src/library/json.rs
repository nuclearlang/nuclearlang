//! `Json` (library.md §7): the text of a value and the value of a text.

use crate::interp::Interp;
use crate::value::*;
use indexmap::IndexMap;

fn quote(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn encode(v: &Value, out: &mut String) {
    match v {
        Value::Null | Value::Bool(_) | Value::Int(_) => out.push_str(&v.display()),
        Value::Double(d) if !d.is_finite() => out.push_str("null"),
        // a whole decimal is written as every target writes it: with no decimals
        Value::Double(d) if d.fract() == 0.0 && d.abs() < 1e21 => out.push_str(&format!("{d:.0}")),
        Value::Double(d) => out.push_str(&d.to_string()),
        Value::List(_) | Value::Set(_) => {
            let items = match v {
                Value::List(l) => l.read().unwrap().clone(),
                Value::Set(s) => s.read().unwrap().values().cloned().collect(),
                _ => Vec::new(),
            };
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode(item, out);
            }
            out.push(']');
        }
        Value::Map(m) => {
            out.push('{');
            for (i, (k, v)) in m.read().unwrap().values().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                quote(&k.display(), out);
                out.push(':');
                encode(v, out);
            }
            out.push('}');
        }
        Value::Object(o) => {
            out.push('{');
            for (i, (k, v)) in o.fields.read().unwrap().iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                // a field's name in JSON is its own, or the one `@key` gives it
                let key = o.class.keys.iter().find(|(field, _)| field == k).map_or(&**k, |(_, key)| key);
                quote(key, out);
                out.push(':');
                encode(v, out);
            }
            out.push('}');
        }
        Value::Result(r) => encode(&r.1, out),
        other => quote(&other.display(), out),
    }
}

struct Parser<'a> {
    src: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn space(&mut self) {
        while self.src.get(self.at).is_some_and(|c| c.is_ascii_whitespace()) {
            self.at += 1;
        }
    }

    fn eat(&mut self, word: &str) -> bool {
        let hit = self.src[self.at..].starts_with(word.as_bytes());
        if hit {
            self.at += word.len();
        }
        hit
    }

    fn string(&mut self) -> Option<String> {
        self.at += 1;
        let mut units: Vec<u16> = Vec::new();
        let mut buf = [0u16; 2];
        loop {
            let rest = std::str::from_utf8(&self.src[self.at..]).ok()?;
            let c = rest.chars().next()?;
            self.at += c.len_utf8();
            match c {
                '"' => return String::from_utf16(&units).ok(),
                '\\' => {
                    let e = *self.src.get(self.at)?;
                    self.at += 1;
                    let c = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let hex = std::str::from_utf8(self.src.get(self.at..self.at + 4)?).ok()?;
                            self.at += 4;
                            units.push(u16::from_str_radix(hex, 16).ok()?);
                            continue;
                        }
                        other => other as char,
                    };
                    units.extend_from_slice(c.encode_utf16(&mut buf));
                }
                c => units.extend_from_slice(c.encode_utf16(&mut buf)),
            }
        }
    }

    fn value(&mut self) -> Option<Value> {
        self.space();
        let v = match *self.src.get(self.at)? {
            b'{' => {
                self.at += 1;
                let mut map = IndexMap::new();
                loop {
                    self.space();
                    if self.eat("}") {
                        break;
                    }
                    let key = Value::str(self.string()?);
                    self.space();
                    if !self.eat(":") {
                        return None;
                    }
                    let value = self.value()?;
                    map.insert(key.key(), (key, value));
                    self.space();
                    if !self.eat(",") && self.src.get(self.at) != Some(&b'}') {
                        return None;
                    }
                }
                Value::map(map)
            }
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                loop {
                    self.space();
                    if self.eat("]") {
                        break;
                    }
                    items.push(self.value()?);
                    self.space();
                    if !self.eat(",") && self.src.get(self.at) != Some(&b']') {
                        return None;
                    }
                }
                Value::list(items)
            }
            b'"' => Value::str(self.string()?),
            _ if self.eat("true") => Value::Bool(true),
            _ if self.eat("false") => Value::Bool(false),
            _ if self.eat("null") => Value::Null,
            _ => {
                let start = self.at;
                while self.src.get(self.at).is_some_and(|c| matches!(c, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'))
                {
                    self.at += 1;
                }
                let text = std::str::from_utf8(&self.src[start..self.at]).ok()?;
                match text.parse::<i64>() {
                    Ok(i) => Value::Int(i),
                    Err(_) => Value::Double(text.parse().ok()?),
                }
            }
        };
        Some(v)
    }
}

pub fn decode(it: &Interp, text: &str) -> R {
    let mut p = Parser { src: text.as_bytes(), at: 0 };
    let value = p.value();
    p.space();
    match value {
        Some(v) if p.at == text.len() => Ok(v),
        _ => Err(it.error(format!("the text is not JSON (position {})", p.at))),
    }
}
