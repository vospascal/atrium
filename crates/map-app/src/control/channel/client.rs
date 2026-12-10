//! A connection to a window's control channel: a request line out, a reply line back. The bridged MCP
//! server and `atrium-map call --connect` both speak it.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::{json, Value};

/// How long a reply is waited for: the longest a request is allowed, and a little over.
const REPLY_WITHIN: Duration = Duration::from_secs(90);

pub struct Connection {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    asked: u64,
}

impl Connection {
    /// Connect to the window listening on `127.0.0.1:port`.
    pub fn open(port: u16) -> Result<Connection, String> {
        let stream = TcpStream::connect(("127.0.0.1", port))
            .map_err(|why| format!("no window is listening on 127.0.0.1:{port}: {why}"))?;
        stream
            .set_read_timeout(Some(REPLY_WITHIN))
            .map_err(|why| why.to_string())?;
        let writer = stream.try_clone().map_err(|why| why.to_string())?;
        Ok(Connection {
            reader: BufReader::new(stream),
            writer,
            asked: 0,
        })
    }

    /// Ask the window for `method` with `params`: its result, or the reason it gave.
    pub fn ask(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.asked += 1;
        let request = json!({"id": self.asked, "method": method, "params": params});
        writeln!(self.writer, "{request}").map_err(|why| format!("the window closed: {why}"))?;
        let mut line = String::new();
        let read = self
            .reader
            .read_line(&mut line)
            .map_err(|why| format!("no reply: {why}"))?;
        if read == 0 {
            return Err("the window closed the connection".into());
        }
        let mut reply: Value =
            serde_json::from_str(&line).map_err(|why| format!("the reply is not JSON: {why}"))?;
        if reply["ok"] == json!(true) {
            Ok(reply["result"].take())
        } else {
            Err(reply["error"]
                .as_str()
                .unwrap_or("the window did not say why")
                .to_owned())
        }
    }
}
