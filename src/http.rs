//! HTTP/1.1 interne (std uniquement) — remplace axum (serveur) et reqwest (client).
//!
//! Serveur : un thread par connexion, `Connection: close`.
//! Client : `http://` via `TcpStream` ; `https://` via l'outil OS `curl` s'il est présent,
//! sinon erreur explicite (pas de TLS auto-implémenté en 0 dépendance).

use std::fmt;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.headers
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn query_param(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub content_type: String,
    pub body: Vec<u8>,
}

pub fn status_reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Status",
    }
}

impl Response {
    pub fn json(status: u16, value: &crate::json::Value) -> Response {
        Response {
            status,
            content_type: "application/json; charset=utf-8".to_string(),
            body: value.to_string().into_bytes(),
        }
    }

    pub fn text(status: u16, content_type: &str, body: &str) -> Response {
        Response {
            status,
            content_type: content_type.to_string(),
            body: body.as_bytes().to_vec(),
        }
    }

    pub fn bytes(status: u16, content_type: &str, body: Vec<u8>) -> Response {
        Response {
            status,
            content_type: content_type.to_string(),
            body,
        }
    }
}

/// Lit une requête HTTP/1.1 (jusqu'à Content-Length octets de body). `Ok(None)` = EOF propre.
pub fn read_request(stream: &mut TcpStream) -> std::io::Result<Option<Request>> {
    let mut reader = std::io::BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    read_line(&mut reader, &mut line)?;
    if line.is_empty() {
        return Ok(None);
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("").to_string();
    let mut headers = Vec::new();
    let mut content_length = 0usize;
    loop {
        let mut h = String::new();
        read_line(&mut reader, &mut h)?;
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let value = v.trim().to_string();
            if key == "content-length" {
                content_length = value.parse().unwrap_or(0);
            }
            headers.push((key, value));
        }
    }
    let mut body = vec![0u8; content_length.min(10 * 1024 * 1024)];
    if !body.is_empty() {
        reader.read_exact(&mut body)?;
    }
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), parse_query(q)),
        None => (target, Vec::new()),
    };
    Ok(Some(Request {
        method,
        path,
        query,
        headers,
        body,
    }))
}

fn read_line(reader: &mut impl Read, buf: &mut String) -> std::io::Result<()> {
    buf.clear();
    let mut byte = [0u8; 1];
    loop {
        match reader.read(&mut byte) {
            Ok(0) => return Ok(()),
            Ok(_) => {
                if byte[0] == b'\n' {
                    if buf.ends_with('\r') {
                        buf.pop();
                    }
                    return Ok(());
                }
                buf.push(byte[0] as char);
            }
            Err(e) => return Err(e),
        }
    }
}

fn parse_query(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (k.to_string(), url_decode(v)),
            None => (p.to_string(), String::new()),
        })
        .collect()
}

pub fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) =
                u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""), 16)
            {
                out.push(hex);
                i += 3;
                continue;
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn write_response(stream: &mut TcpStream, response: &Response) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        response.status,
        status_reason(response.status),
        response.content_type,
        response.body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(&response.body)?;
    stream.flush()
}

/// Boucle serveur : accepte les connexions jusqu'à `shutdown`, une thread par connexion.
pub fn serve(
    listener: TcpListener,
    handler: Arc<dyn Fn(&Request) -> Response + Send + Sync>,
    shutdown: Arc<AtomicBool>,
) {
    listener.set_nonblocking(true).expect("set_nonblocking");
    while !shutdown.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let handler = handler.clone();
                std::thread::spawn(move || {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
                    if let Ok(Some(request)) = read_request(&mut stream) {
                        let response = handler(&request);
                        let _ = write_response(&mut stream, &response);
                    }
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

#[derive(Debug)]
pub struct HttpError(pub String);

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HTTP: {}", self.0)
    }
}

impl std::error::Error for HttpError {}

/// Client HTTP interne. `http://` en direct ; `https://` via `curl` (outil OS) si disponible.
pub fn http_request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
    timeout: Duration,
) -> Result<String, HttpError> {
    if let Some(rest) = url.strip_prefix("https://") {
        return https_via_curl(method, rest, url, headers, body, timeout);
    }
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| HttpError(format!("URL non supportée (http/https attendu): {url}")))?;
    let (authority, path) = match rest.split_once('/') {
        Some((a, p)) => (a, format!("/{p}")),
        None => (rest, "/".to_string()),
    };
    let host = authority.split(':').next().unwrap_or(authority);
    let port = authority
        .split(':')
        .nth(1)
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(80);
    let addr = (host, port)
        .to_socket_addrs()
        .map_err(|e| HttpError(format!("résolution {host}:{port}: {e}")))?
        .next()
        .ok_or_else(|| HttpError(format!("adresse vide pour {host}:{port}")))?;
    let mut stream = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|e| HttpError(format!("connexion {addr}: {e}")))?;
    stream
        .set_read_timeout(Some(timeout))
        .and_then(|_| stream.set_write_timeout(Some(timeout)))
        .map_err(|e| HttpError(e.to_string()))?;
    let body_bytes = body.unwrap_or("").as_bytes();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body_bytes.len()
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    stream
        .write_all(req.as_bytes())
        .and_then(|_| stream.write_all(body_bytes))
        .map_err(|e| HttpError(format!("envoi: {e}")))?;
    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|e| HttpError(format!("lecture: {e}")))?;
    let text = String::from_utf8_lossy(&raw).to_string();
    let body_start = text
        .find("\r\n\r\n")
        .map(|i| i + 4)
        .ok_or_else(|| HttpError("réponse sans en-tête".into()))?;
    Ok(text[body_start..].to_string())
}

fn https_via_curl(
    method: &str,
    _rest: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
    timeout: Duration,
) -> Result<String, HttpError> {
    let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
    let mut cmd = std::process::Command::new(curl);
    cmd.arg("-sS")
        .arg("--max-time")
        .arg(format!("{}", timeout.as_secs().max(1)))
        .arg("-X")
        .arg(method)
        .arg("-w")
        .arg("\n%{http_code}")
        .arg(url);
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{k}: {v}"));
    }
    if let Some(b) = body {
        cmd.arg("--data").arg(b);
    }
    let deadline = Instant::now() + timeout + Duration::from_secs(2);
    let output = cmd.output().map_err(|e| {
        HttpError(format!(
            "{curl} indisponible pour https (appelez en http sur le LAN, ou installez curl): {e}"
        ))
    })?;
    let _ = deadline;
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    if !output.status.success() {
        return Err(HttpError(format!(
            "curl a échoué: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    // sépare le code HTTP ajouté par -w
    match text.rfind("\n") {
        Some(i) => {
            let code: u16 = text[i + 1..].trim().parse().unwrap_or(0);
            if !(200..300).contains(&code) {
                return Err(HttpError(format!("HTTP {code} de {url}")));
            }
            Ok(text[..i].to_string())
        }
        None => Ok(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_decode_ok() {
        assert_eq!(url_decode("a%20b+c"), "a b c");
        assert_eq!(url_decode("plain"), "plain");
    }

    #[test]
    fn parse_query_ok() {
        let q = parse_query("token=abc&days=7&empty=");
        assert_eq!(q[0], ("token".to_string(), "abc".to_string()));
        assert_eq!(q[1], ("days".to_string(), "7".to_string()));
        assert_eq!(q[2], ("empty".to_string(), String::new()));
    }

    #[test]
    fn serveur_http_repond_sur_loopback() {
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let shutdown = Arc::new(AtomicBool::new(false));
        let handler = Arc::new(|req: &Request| {
            if req.path == "/api/x" && req.method == "GET" {
                Response::json(200, &crate::json::obj(vec![("ok", crate::json::b(true))]))
            } else if req.path == "/echo" && req.method == "POST" {
                Response::text(
                    200,
                    "text/plain",
                    std::str::from_utf8(&req.body).unwrap_or(""),
                )
            } else {
                Response::json(
                    404,
                    &crate::json::obj(vec![("error", crate::json::s("not found"))]),
                )
            }
        });
        let sh = shutdown.clone();
        std::thread::spawn(move || serve(listener, handler, sh));
        std::thread::sleep(Duration::from_millis(100));

        let body = http_request(
            "GET",
            &format!("http://127.0.0.1:{port}/api/x?token=t"),
            &[],
            None,
            Duration::from_secs(5),
        )
        .unwrap();
        let v = crate::json::parse(&body).unwrap();
        assert_eq!(v.get("ok").and_then(|x| x.as_bool()), Some(true));

        let body = http_request(
            "POST",
            &format!("http://127.0.0.1:{port}/echo"),
            &[("Content-Type", "text/plain")],
            Some("salut"),
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(body, "salut");

        let body = http_request(
            "GET",
            &format!("http://127.0.0.1:{port}/nope"),
            &[],
            None,
            Duration::from_secs(5),
        )
        .unwrap();
        // le client interne renvoie le body même en 404 (le -w http_code ne s'applique qu'à curl) ; on vérifie juste qu'on a une réponse
        assert!(body.contains("not found"));

        shutdown.store(true, Ordering::Relaxed);
    }
}
