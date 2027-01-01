//! A tiny web server for trying the web app on this computer.
//! Browsers won't load WebAssembly from a file, so a server is needed.
//!
//! Run it with: cargo run --release --example serve_web

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};

/// Only this computer can connect to this address.
const ADDRESS: &str = "127.0.0.1:8321";

fn main() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../build/web");
    let folder = match folder.canonicalize() {
        Ok(folder) => folder,
        Err(_) => {
            eprintln!("The web app is not built yet. Run the build script first.");
            std::process::exit(1);
        }
    };
    let listener = match TcpListener::bind(ADDRESS) {
        Ok(listener) => listener,
        Err(problem) => {
            eprintln!("Could not start on {ADDRESS}: {problem}. Is it already running?");
            std::process::exit(1);
        }
    };
    println!("Ember Model is running at http://{ADDRESS}");
    println!("Press Control and C to stop.");

    for connection in listener.incoming().flatten() {
        // Browsers often close a connection early. That is harmless here.
        if let Err(problem) = answer(connection, &folder) {
            eprintln!("A request was not finished: {problem}");
        }
    }
}

fn answer(mut connection: TcpStream, folder: &Path) -> std::io::Result<()> {
    let mut reader = BufReader::new(&connection);
    // A request starts like this: GET /index.html HTTP/1.1
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    // Read the rest too, up to the empty line that ends it. Windows drops the
    // connection if some of the request is still unread when we answer.
    let mut other_line = String::new();
    while reader.read_line(&mut other_line)? > 0 && !other_line.trim().is_empty() {
        other_line.clear();
    }
    let requested = request_line.split_whitespace().nth(1).unwrap_or("/");

    let Some(path) = find_file(folder, requested) else {
        return connection.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot found");
    };
    let contents = fs::read(&path)?;
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        content_type(&path),
        contents.len()
    );
    connection.write_all(header.as_bytes())?;
    connection.write_all(&contents)
}

/// Finds the requested file, but never anything outside the web folder.
fn find_file(folder: &Path, requested: &str) -> Option<PathBuf> {
    let without_question = requested.split('?').next()?;
    let mut name = without_question.trim_start_matches('/');
    if name.is_empty() {
        name = "index.html";
    }
    // Added one name at a time, because Windows separates folders differently.
    let mut path = folder.to_path_buf();
    for part in name.split('/') {
        path.push(part);
    }
    let path = path.canonicalize().ok()?;
    if path.starts_with(folder) && path.is_file() {
        return Some(path);
    }
    None
}

fn content_type(path: &Path) -> &'static str {
    let ending = path.extension().and_then(|ending| ending.to_str()).unwrap_or("");
    match ending {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "text/plain; charset=utf-8",
    }
}
