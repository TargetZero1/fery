//! Bounded newline-delimited JSON-RPC 2.0 stdio transport.

use crate::protocol::{JsonRpcError, JsonRpcResponse};
use crate::server::McpServer;
use serde_json::Value;
use std::io;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};

/// Serve MCP requests from `reader` onto `writer` with bounded line allocation.
///
/// Each response is flushed as a single compact JSON line with no embedded newlines.
pub async fn serve_io<R, W>(server: &McpServer, mut reader: R, mut writer: W) -> io::Result<()>
where
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let max_bytes = server.config().clamped_max_line_bytes();
    let mut buf = Vec::new();

    loop {
        buf.clear();
        let outcome = read_bounded_line(&mut reader, &mut buf, max_bytes).await?;
        match outcome {
            LineRead::Eof => break,
            LineRead::Oversized => {
                let err_resp = JsonRpcResponse::err(
                    Value::Null,
                    JsonRpcError::invalid_request("request line exceeds max_line_bytes"),
                );
                let line = serde_json::to_string(&err_resp).unwrap_or_default();
                writer.write_all(line.as_bytes()).await?;
                writer.write_all(b"\n").await?;
                writer.flush().await?;
            }
            LineRead::Ok => {
                let line_str = match std::str::from_utf8(&buf) {
                    Ok(s) => s,
                    Err(_) => {
                        let err_resp = JsonRpcResponse::err(
                            Value::Null,
                            JsonRpcError::parse("request line is not valid UTF-8"),
                        );
                        let line = serde_json::to_string(&err_resp).unwrap_or_default();
                        writer.write_all(line.as_bytes()).await?;
                        writer.write_all(b"\n").await?;
                        writer.flush().await?;
                        continue;
                    }
                };
                if let Some(reply) = server.handle_line(line_str).await {
                    writer.write_all(reply.as_bytes()).await?;
                    writer.write_all(b"\n").await?;
                    writer.flush().await?;
                }
            }
        }
    }

    Ok(())
}

/// Serve MCP requests over process stdin/stdout.
///
/// Keep tracing/logging strictly directed to stderr before calling this function.
pub async fn serve_stdio(server: &McpServer) -> io::Result<()> {
    let stdin = BufReader::new(tokio::io::stdin());
    let stdout = tokio::io::stdout();
    serve_io(server, stdin, stdout).await
}

enum LineRead {
    Eof,
    Ok,
    Oversized,
}

async fn read_bounded_line<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    buf: &mut Vec<u8>,
    max_bytes: usize,
) -> io::Result<LineRead> {
    let mut oversized = false;
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            if oversized {
                return Ok(LineRead::Oversized);
            }
            return Ok(if buf.is_empty() {
                LineRead::Eof
            } else {
                LineRead::Ok
            });
        }

        if let Some(nl) = available.iter().position(|&b| b == b'\n') {
            if !oversized {
                let chunk = &available[..nl];
                if buf.len().saturating_add(chunk.len()) > max_bytes {
                    oversized = true;
                } else {
                    buf.extend_from_slice(chunk);
                }
            }
            reader.consume(nl + 1);
            return Ok(if oversized {
                LineRead::Oversized
            } else {
                LineRead::Ok
            });
        }

        let len = available.len();
        if !oversized {
            if buf.len().saturating_add(len) > max_bytes {
                oversized = true;
                buf.clear();
            } else {
                buf.extend_from_slice(available);
            }
        }
        reader.consume(len);
    }
}
