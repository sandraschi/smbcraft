//! Backup to a restic REST server. The server here is a small stand-in that
//! speaks the protocol, asks for a password and refuses to delete, as
//! `rest-server --append-only` does.

use crate::key::{self, Login};
use crate::repo::Access;
use crate::{BackupError, Result};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

/// `backup:p@ss/word` in Basic authentication.
const SIGN_IN: &str = "Basic YmFja3VwOnBAc3Mvd29yZA==";

#[derive(Default)]
struct Store {
    files: BTreeMap<String, Vec<u8>>,
    deletes: usize,
}

fn answer(
    out: &mut TcpStream,
    status: &str,
    kind: &str,
    body: &[u8],
    head_only: bool,
) -> std::io::Result<()> {
    write!(
        out,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    if !head_only {
        out.write_all(body)?;
    }
    out.flush()
}

fn handle(stream: TcpStream, store: &Mutex<Store>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut words = line.split_whitespace();
    let method = words.next().unwrap_or("").to_string();
    let target = words.next().unwrap_or("").to_string();
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let (mut length, mut chunked, mut range, mut signed_in) = (0, false, None, false);
    loop {
        let mut header = String::new();
        reader.read_line(&mut header)?;
        let Some((name, value)) = header.trim().split_once(": ") else {
            break;
        };
        match name.to_ascii_lowercase().as_str() {
            "transfer-encoding" => chunked = value == "chunked",
            "content-length" => length = value.parse().unwrap_or(0),
            "range" => {
                range = value
                    .strip_prefix("bytes=")
                    .and_then(|r| r.split_once('-'))
                    .and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)));
            }
            "authorization" => signed_in = value == SIGN_IN,
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    while chunked {
        let mut size = String::new();
        reader.read_line(&mut size)?;
        let size = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
        // Every chunk, also the empty last one, ends with a line break.
        let mut chunk = vec![0; size + 2];
        reader.read_exact(&mut chunk)?;
        body.extend_from_slice(&chunk[..size]);
        chunked = size > 0;
    }
    let mut out = reader.into_inner();
    let kind = "application/octet-stream";
    if !signed_in {
        return answer(&mut out, "401 Unauthorized", kind, b"", method == "HEAD");
    }
    let mut store = match store.lock() {
        Ok(store) => store,
        Err(broken) => broken.into_inner(),
    };
    if method == "DELETE" {
        store.deletes += 1;
        return answer(&mut out, "403 Forbidden", kind, b"", false);
    }
    if method == "POST" {
        if !query.contains("create=true") {
            store.files.insert(path.to_string(), body);
        }
        return answer(&mut out, "200 OK", kind, b"", false);
    }
    if path.ends_with('/') {
        let list: Vec<_> = store
            .files
            .iter()
            .filter_map(|(name, data)| {
                Some(serde_json::json!({"name": name.strip_prefix(path)?, "size": data.len()}))
            })
            .collect();
        let text = serde_json::Value::from(list).to_string();
        let kind = "application/vnd.x.restic.rest.v2";
        return answer(&mut out, "200 OK", kind, text.as_bytes(), false);
    }
    match (store.files.get(path), range) {
        (None, _) => answer(&mut out, "404 Not Found", kind, b"", method == "HEAD"),
        (Some(data), Some((a, b))) if a <= b && b < data.len() => {
            answer(&mut out, "206 Partial Content", kind, &data[a..=b], false)
        }
        (Some(data), _) => answer(&mut out, "200 OK", kind, data, method == "HEAD"),
    }
}

fn start() -> Result<(String, Arc<Mutex<Store>>)> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = format!("http://{}/office/", listener.local_addr()?);
    let store = Arc::new(Mutex::new(Store::default()));
    let shared = Arc::clone(&store);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let store = Arc::clone(&shared);
            std::thread::spawn(move || handle(stream, &store));
        }
    });
    Ok((address, store))
}

#[test]
fn a_server_that_refuses_to_delete_takes_backups_and_gives_them_back() -> Result<()> {
    let (location, store) = start()?;
    let access = Access {
        location,
        login: Some(Login {
            user: "backup".into(),
            password: "p@ss/word".into(),
        }),
        key: key::new_key(),
    };
    let root = std::env::temp_dir().join(format!("smb_srv_{}", uuid::Uuid::new_v4().simple()));
    let from = root.join("from");
    std::fs::create_dir_all(&from)?;

    assert!(matches!(
        access.open().err(),
        Some(BackupError::NoRepository(_))
    ));
    let repo = access.open_or_create()?;
    std::fs::write(from.join("books.txt"), "first")?;
    repo.backup(&from)?;
    std::fs::write(from.join("books.txt"), "second")?;
    repo.backup(&from)?;

    let repo = access.open()?;
    repo.check()?;
    let list = repo.list()?;
    assert_eq!(list.len(), 2);
    for (snapshot, text) in list.iter().zip(["second", "first"]) {
        let to = root.join(&snapshot.id);
        std::fs::create_dir_all(&to)?;
        repo.restore(&snapshot.id, &to)?;
        assert_eq!(std::fs::read_to_string(to.join("books.txt"))?, text);
    }
    assert_eq!(store.lock().map(|s| s.deletes).unwrap_or(1), 0);

    let mut wrong = access.clone();
    wrong.login = Some(Login {
        user: "backup".into(),
        password: "wr0ng-secret".into(),
    });
    let message = wrong.open().err().map(|e| e.to_string());
    assert!(
        message
            .as_ref()
            .is_some_and(|m| !m.contains("wr0ng-secret")),
        "{message:?}"
    );
    assert!(matches!(
        wrong.open_or_create().err(),
        Some(BackupError::SignIn)
    ));
    let _ = std::fs::remove_dir_all(&root);
    Ok(())
}
