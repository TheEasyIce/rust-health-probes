use std::env;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process;
use std::time::{Duration, Instant};

const WARMUP_SECONDS: u64 = 5;
const LISTEN_ADDR: &str = "0.0.0.0:8080";

fn main() {
    // 1. Validate required environment variable before starting server
    let app_env = match env::var("APP_ENV") {
        Ok(val) if !val.trim().is_empty() => val,
        _ => {
            eprintln!("ERROR: Required environment variable APP_ENV is not set or is empty.");
            process::exit(1);
        }
    };

    let started_at = Instant::now();
    println!("Starting service in APP_ENV='{app_env}' on http://{LISTEN_ADDR}...");
    println!("Warmup period: {WARMUP_SECONDS} seconds before /ready returns 200.");

    // 2. Bind to a real TCP port
    let listener = TcpListener::bind(LISTEN_ADDR).unwrap_or_else(|err| {
        eprintln!("ERROR: Failed to bind to {LISTEN_ADDR}: {err}");
        process::exit(1);
    });

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => handle_client(stream, started_at),
            Err(err) => eprintln!("WARN: Failed to accept connection: {err}"),
        }
    }
}

fn handle_client(mut stream: TcpStream, started_at: Instant) {
    let mut reader = BufReader::new(&stream);
    let mut request_line = String::new();

    if reader.read_line(&mut request_line).is_err() {
        return;
    }

    // Example request line: "GET /healthz HTTP/1.1\r\n"
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let (status_line, content_type, body) = match (method, path) {
        ("GET", "/healthz") => (
            "HTTP/1.1 200 OK",
            "application/json",
            r#"{"status":"ok"}"#.to_string(),
        ),
        ("GET", "/ready") => {
            let elapsed = started_at.elapsed();
            let warmup = Duration::from_secs(WARMUP_SECONDS);
            if elapsed >= warmup {
                (
                    "HTTP/1.1 200 OK",
                    "application/json",
                    format!(r#"{{"ready":true,"elapsed_secs":{}}}"#, elapsed.as_secs()),
                )
            } else {
                let remaining = warmup.saturating_sub(elapsed).as_secs_f64();
                (
                    "HTTP/1.1 503 Service Unavailable",
                    "application/json",
                    format!(
                        r#"{{"ready":false,"warming_up":true,"remaining_secs":{remaining:.1}}}"#
                    ),
                )
            }
        }
        _ => (
            "HTTP/1.1 404 Not Found",
            "application/json",
            r#"{"error":"not_found"}"#.to_string(),
        ),
    };

    let response = format!(
        "{status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );

    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}
