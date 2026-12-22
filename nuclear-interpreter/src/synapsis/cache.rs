//! The Redis cache of an app: `cacheGet(key)` and `cacheSet(key, value, seconds = 60)` over its `Redis(url)`
//! connection. The client is this file: Redis's protocol for the four commands it needs.
#![cfg(not(target_family = "wasm"))]

use super::db::{Target, Tls};
use crate::interp::Interp;
use crate::library::json;
use crate::value::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

trait Stream: Read + Write + Send {}
impl<T: Read + Write + Send> Stream for T {}

/// One connection to a Redis server.
pub struct Redis {
    stream: BufReader<Box<dyn Stream>>,
}

/// What a server answers.
enum Reply {
    Text(Option<String>),
    Refused(String),
}

impl Redis {
    /// `redis://[user:password@]host[:port][/db]`, or `rediss://` over TLS (`sslmode`, `sslrootcert` as a database's).
    fn open(url: &str) -> Result<Redis, String> {
        let failed = |why: String| format!("the Redis connection failed: {why}");
        let (secure, rest) = match (url.strip_prefix("rediss://"), url.strip_prefix("redis://")) {
            (Some(rest), _) => (true, rest),
            (_, Some(rest)) => (false, rest),
            _ => return Err(failed("its address is not redis:// or rediss://".to_string())),
        };
        let mut target = Target::parse(rest).map_err(failed)?;
        if !rest.contains("sslmode=") {
            target.tls = Tls::VerifyFull;
        }
        let rest = rest.split('?').next().unwrap_or("");
        let (login, at) = rest.rsplit_once('@').map_or((None, rest), |(login, at)| (Some(login), at));
        let (address, base) = at.split_once('/').unwrap_or((at, ""));
        let (host, port) = match address.rsplit_once(':') {
            Some((host, port)) => (host, port.parse::<u16>().map_err(|_| failed(format!("{port} is not a port")))?),
            None => (address, 6379),
        };
        let host = host.trim_start_matches('[').trim_end_matches(']');
        let tcp = TcpStream::connect((host, port)).map_err(|e| failed(e.to_string()))?;
        let wait = Some(Duration::from_secs(10));
        tcp.set_read_timeout(wait).and_then(|_| tcp.set_write_timeout(wait)).map_err(|e| failed(e.to_string()))?;
        let stream: Box<dyn Stream> = match secure {
            false => Box::new(tcp),
            true => {
                let config = super::db::tls_config(&target).map_err(failed)?;
                let name =
                    rustls::pki_types::ServerName::try_from(host.to_string()).map_err(|e| failed(e.to_string()))?;
                let session = rustls::ClientConnection::new(std::sync::Arc::new(config), name)
                    .map_err(|e| failed(e.to_string()))?;
                Box::new(rustls::StreamOwned::new(session, tcp))
            }
        };
        let mut redis = Redis { stream: BufReader::new(stream) };
        let decoded = |text: &str| crate::library::decode(text);
        let mut first = Vec::new();
        match login.map(|l| l.split_once(':').unwrap_or(("", l))) {
            Some(("", password)) => first.push(vec!["AUTH".to_string(), decoded(password)]),
            Some((user, password)) => first.push(vec!["AUTH".to_string(), decoded(user), decoded(password)]),
            None => {}
        }
        if !base.is_empty() {
            first.push(vec!["SELECT".to_string(), base.to_string()]);
        }
        for command in first {
            let words: Vec<&str> = command.iter().map(String::as_str).collect();
            if let Reply::Refused(why) = redis.ask(&words).map_err(failed)? {
                return Err(failed(why));
            }
        }
        Ok(redis)
    }

    /// Sends one command and reads its answer.
    fn ask(&mut self, words: &[&str]) -> Result<Reply, String> {
        let mut out = format!("*{}\r\n", words.len()).into_bytes();
        for word in words {
            out.extend(format!("${}\r\n", word.len()).bytes());
            out.extend(word.bytes());
            out.extend(b"\r\n");
        }
        let stream = self.stream.get_mut();
        stream.write_all(&out).and_then(|_| stream.flush()).map_err(|e| e.to_string())?;
        let mut line = String::new();
        self.stream.read_line(&mut line).map_err(|e| e.to_string())?;
        let rest = line.get(1..).unwrap_or("").trim_end().to_string();
        match line.chars().next() {
            Some('+' | ':') => Ok(Reply::Text(Some(rest))),
            Some('-') => Ok(Reply::Refused(rest)),
            Some('$') => {
                let Ok(length) = rest.parse::<i64>() else { return Err(format!("not an answer of Redis: {line}")) };
                if length < 0 {
                    return Ok(Reply::Text(None));
                }
                let mut bytes = vec![0; length as usize + 2];
                self.stream.read_exact(&mut bytes).map_err(|e| e.to_string())?;
                bytes.truncate(length as usize);
                String::from_utf8(bytes).map(|text| Reply::Text(Some(text))).map_err(|e| e.to_string())
            }
            _ => Err(format!("not an answer of Redis: {line}")),
        }
    }
}

/// Asks the app's Redis, on its one connection; a connection that broke is opened again once.
fn ask(it: &Interp, connection: &str, words: &[&str]) -> R<Option<String>> {
    let connections = match super::config(it)?.and_then(|c| c.get("connections")) {
        Some(list) => it.items(&list)?,
        None => Vec::new(),
    };
    let url = connections.iter().find_map(|c| match c {
        Value::Object(o) if o.class.is_a("Redis") && o.get("name").is_some_and(|n| n.display() == connection) => {
            o.get("url").map(|u| u.display())
        }
        _ => None,
    });
    let Some(url) = url else {
        return Err(it.error(format!("the Redis connection '{connection}' is not in the app's connections")));
    };
    let mut caches = it.app.caches.lock().unwrap();
    for attempt in 0..2 {
        if !caches.contains_key(connection) {
            caches.insert(connection.to_string(), Redis::open(&url).map_err(|e| it.error(e))?);
        }
        let Some(redis) = caches.get_mut(connection) else { continue };
        match redis.ask(words) {
            Ok(Reply::Text(text)) => return Ok(text),
            Ok(Reply::Refused(why)) => return Err(it.error(format!("Redis refused it: {why}"))),
            Err(why) => {
                caches.remove(connection);
                if attempt == 1 {
                    return Err(it.error(format!("the Redis connection failed: {why}")));
                }
            }
        }
    }
    Ok(None)
}

/// `cacheGet(key)`: the value kept under the key, or null.
pub fn get(it: &Interp, args: &Args) -> R {
    let key = args.get(0, "key").map(|k| k.display()).unwrap_or_default();
    let connection = args.get(usize::MAX, "connectionName").map_or("default".to_string(), |c| c.display());
    match ask(it, &connection, &["GET", &key])? {
        Some(text) => json::decode(it, &text),
        None => Ok(Value::Null),
    }
}

/// `cacheSet(key, value, seconds = 60)`: keeps the value as JSON for that long.
pub fn set(it: &Interp, args: &Args) -> R {
    let key = args.get(0, "key").map(|k| k.display()).unwrap_or_default();
    let mut text = String::new();
    json::encode(args.get(1, "value").unwrap_or(&Value::Null), &mut text);
    let seconds = match args.get(2, "seconds") {
        Some(Value::Int(seconds)) => (*seconds).max(1),
        _ => 60,
    };
    let connection = args.get(usize::MAX, "connectionName").map_or("default".to_string(), |c| c.display());
    ask(it, &connection, &["SET", &key, &text, "EX", &seconds.to_string()])?;
    Ok(Value::Null)
}
