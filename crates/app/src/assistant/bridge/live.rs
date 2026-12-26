//! Minimal HTTP/1.0 client for the companion server. Each connection goes
//! directly to loopback. The token stays in memory and never enters tool output.
use super::*;

pub(super) struct Session {
    port: u16,
    token: String,
}

impl Session {
    pub(super) fn open() -> Res<Self> {
        let raw = read(&crate::home().join("session.json"))
            .map_err(|_| "Start Mica Studio first or pass a project file to mica mcp.")?;
        let v: Value = serde_json::from_str(&raw).map_err(reason)?;
        let port = v["port"]
            .as_u64()
            .filter(|n| (1..=65535).contains(n))
            .ok_or("Check the session port.")? as u16;
        let token = v["token"]
            .as_str()
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic()))
            .ok_or("Check the session token.")?
            .to_owned();
        Ok(Session { port, token })
    }

    pub(super) fn json(&self, path: &str, body: Option<&Value>) -> Res<Value> {
        let (_, data) = self.request(path, body)?;
        serde_json::from_slice(&data).map_err(reason)
    }

    pub(super) fn frame(&self, t: f64, width: u32) -> Res<(Vec<u8>, u32, u32)> {
        let (head, data) = self.request(&format!("/api/frame?t={t}&w={width}"), None)?;
        let dimension = |name: &str| {
            head.lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .and_then(|(_, v)| v.trim().parse::<u32>().ok())
                .filter(|n| (1..=8192).contains(n))
                .ok_or("Missing or invalid frame dimensions.")
        };
        Ok((data, dimension("x-width")?, dimension("x-height")?))
    }

    fn request(&self, path: &str, body: Option<&Value>) -> Res<(String, Vec<u8>)> {
        let dest = std::net::SocketAddr::from(([127, 0, 0, 1], self.port));
        let mut stream =
            TcpStream::connect_timeout(&dest, Duration::from_secs(4)).map_err(|_| {
                "The studio is no longer running. Restart Mica and reconnect this tool."
            })?;
        let timeout = if path == "/api/export" {
            86400
        } else if path == "/api/transcribe" {
            7200
        } else {
            120
        };
        stream
            .set_read_timeout(Some(Duration::from_secs(timeout)))
            .map_err(reason)?;
        stream
            .set_write_timeout(Some(Duration::from_secs(15)))
            .map_err(reason)?;
        let method = if body.is_some() { "POST" } else { "GET" };
        let json = body.map(Value::to_string).unwrap_or_default();
        write!(stream,
            "{method} {path} HTTP/1.0\r\nHost: {dest}\r\nx-mica-token: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",
            self.token,json.len()).map_err(reason)?;
        let mut data = Vec::new();
        stream
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut data)
            .map_err(reason)?;
        if data.len() > LIMIT {
            return Err("Studio response exceeds the 16 MB MCP limit.".into());
        }
        let end = data
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or("The studio did not send an HTTP reply.")?;
        let head = String::from_utf8_lossy(&data[..end]).into_owned();
        data.drain(..end + 4);
        if head.split_whitespace().nth(1) != Some("200") {
            let err: Value = serde_json::from_slice(&data).unwrap_or_default();
            return Err(err["error"]
                .as_str()
                .unwrap_or("Studio request failed. Reconnect the tool.")
                .into());
        }
        Ok((head, data))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authenticated_loopback() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let s = Session {
            token: "sample".into(),
            port: listener.local_addr().unwrap().port(),
        };
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = io::BufReader::new(&mut stream);
            let mut header = String::new();
            while !header.ends_with("\r\n\r\n") {
                if reader.read_line(&mut header).unwrap() == 0 {
                    break;
                }
            }
            assert!(header.contains("x-mica-token: sample\r\n"));
            write!(
                stream,
                "HTTP/1.0 200 OK\r\nX-WIDTH: 1\r\nX-Height: 1\r\nContent-Length: 4\r\n\r\n1234"
            )
            .unwrap();
        });
        let (rgba, w, h) = s.frame(0.1, 1).unwrap();
        worker.join().unwrap();
        assert_eq!(rgba, b"1234");
        assert_eq!((w, h), (1, 1));
    }
}
