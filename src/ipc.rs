//! Communication between `ibis <command>` and the running daemon over a Unix socket.
//!
//! Protocol: one request line `<command> <argument>\n`, one response text.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

pub fn socket_path() -> PathBuf {
    if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
        return PathBuf::from(dir).join("ibis.sock");
    }
    let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
    PathBuf::from(format!("/tmp/ibis-{user}.sock"))
}

/// Sends a request to the daemon and returns its answer.
pub fn request(command: &str, arg: Option<&str>) -> io::Result<String> {
    let mut stream = UnixStream::connect(socket_path())?;
    let mut line = command.to_string();
    if let Some(a) = arg {
        line.push(' ');
        line.push_str(&a.replace(['\n', '\r'], " "));
    }
    line.push('\n');
    stream.write_all(line.as_bytes())?;
    stream.shutdown(std::net::Shutdown::Write)?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    Ok(answer)
}

/// Splits a request line into command and optional argument.
pub fn parse(line: &str) -> (String, Option<String>) {
    let line = line.trim_end_matches(['\n', '\r']);
    match line.split_once(' ') {
        Some((c, a)) if !a.is_empty() => (c.to_string(), Some(a.to_string())),
        Some((c, _)) => (c.to_string(), None),
        None => (line.to_string(), None),
    }
}
