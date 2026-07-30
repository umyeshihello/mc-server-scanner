use std::io::{Cursor, Read};

use mc_proto::codec::*;
use mc_proto::error::Error;
use mc_proto::StatusResponse;
use tokio::io::{AsyncRead, AsyncWrite};

// ── Mock transport ──

#[derive(Debug)]
struct MockTransport {
    read_buf: Cursor<Vec<u8>>,
    write_buf: Vec<u8>,
}

impl MockTransport {
    fn new(data: Vec<u8>) -> Self {
        Self { read_buf: Cursor::new(data), write_buf: Vec::new() }
    }
}

impl AsyncRead for MockTransport {
    fn poll_read(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let this = self.get_mut();
        let pos = this.read_buf.position() as usize;
        let avail = this.read_buf.get_ref().len() - pos;
        let len = avail.min(buf.remaining());
        if len == 0 {
            return std::task::Poll::Ready(Ok(()));
        }
        let data = &this.read_buf.get_ref()[pos..pos + len];
        buf.put_slice(data);
        this.read_buf.set_position((pos + len) as u64);
        std::task::Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for MockTransport {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        self.get_mut().write_buf.extend_from_slice(buf);
        std::task::Poll::Ready(Ok(buf.len()))
    }
    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
}

// ── VarInt ──

#[tokio::test]
async fn test_varint_roundtrip() {
    let cases = [0i32, 1, 127, 128, 255, 65535, 2097151, 268435455, -1, -128];
    for &val in &cases {
        let mut buf = Vec::new();
        write_varint(&mut buf, val);
        let mut cursor = Cursor::new(buf);
        let decoded = read_varint(&mut cursor).await.unwrap();
        assert_eq!(val, decoded, "VarInt roundtrip for {val}");
    }
}

#[tokio::test]
async fn test_varint_overflow_returns_err() {
    let buf = vec![0x80, 0x80, 0x80, 0x80, 0x80, 0x00];
    let mut cursor = Cursor::new(buf);
    assert!(read_varint(&mut cursor).await.is_err());
}

// ── Packet roundtrip ──

#[tokio::test]
async fn test_packet_roundtrip() {
    let json = r#"{"version":{"name":"1.21","protocol":767},"players":{"max":100,"online":0},"description":{"text":"Hello"}}"#;
    let json_bytes = json.as_bytes();
    let mut payload = Vec::new();
    write_varint(&mut payload, 0x00);
    write_varint(&mut payload, json_bytes.len() as i32);
    payload.extend_from_slice(json_bytes);

    let mut frame = Vec::new();
    write_varint(&mut frame, payload.len() as i32);
    frame.extend_from_slice(&payload);

    let mut t = MockTransport::new(frame);
    let (pid, data) = recv_packet(&mut t).await.unwrap();
    assert_eq!(pid, 0x00);

    // Parse the string manually
    let s = parse_string(&data);
    let resp: StatusResponse = serde_json::from_str(&s).unwrap();
    assert_eq!(resp.version.name, "1.21");
}

fn parse_string(data: &[u8]) -> String {
    let mut c = Cursor::new(data);
    let mut val = 0i32;
    let mut shift = 0;
    loop {
        let mut byte = [0u8; 1];
        c.read_exact(&mut byte).unwrap();
        val |= ((byte[0] & 0x7F) as i32) << shift;
        if byte[0] & 0x80 == 0 { break; }
        shift += 7;
    }
    let mut bytes = vec![0u8; val as usize];
    c.read_exact(&mut bytes).unwrap();
    String::from_utf8(bytes).unwrap()
}

// ── Packet error cases ──

#[tokio::test]
async fn test_packet_zero_length_errs() {
    let mut buf = Vec::new();
    write_varint(&mut buf, 0i32);
    let mut t = MockTransport::new(buf);
    assert!(recv_packet(&mut t).await.is_err());
}

#[tokio::test]
async fn test_packet_too_large_errs() {
    let mut buf = Vec::new();
    write_varint(&mut buf, 3_000_000i32);
    let mut t = MockTransport::new(buf);
    assert!(recv_packet(&mut t).await.is_err());
}

// ── String ──

#[tokio::test]
async fn test_string_roundtrip() {
    let cases: Vec<&str> = vec!["", "hello", "§aMinecraft", "你好"];
    for &s in &cases {
        let mut encoded = Vec::new();
        write_string(&mut encoded, s);
        let mut cursor = Cursor::new(encoded);
        let decoded = read_string(&mut cursor).await.unwrap();
        assert_eq!(s, decoded);
    }
}

#[tokio::test]
async fn test_string_too_long_errs() {
    let mut buf = Vec::new();
    write_varint(&mut buf, 100_000i32);
    let mut t = MockTransport::new(buf);
    assert!(read_string(&mut t).await.is_err());
}

// ── Error display ──

#[test]
fn test_error_messages() {
    assert_eq!(Error::Timeout.to_string(), "Connection timeout");
    assert_eq!(Error::InvalidVarInt.to_string(), "Invalid VarInt");
}

// ── JSON parsing ──

#[test]
fn test_parse_status_response() {
    let json = r#"{
        "version": {"name": "Paper 1.21.1", "protocol": 767},
        "players": {"max": 20, "online": 3, "sample": [
            {"name": "P1", "id": "00000000-0000-0000-0000-000000000001"}
        ]},
        "description": {"text": "Hello"},
        "favicon": "data:image/png;base64,abc",
        "enforces_secure_chat": true
    }"#;
    let r: StatusResponse = serde_json::from_str(json).unwrap();
    assert_eq!(r.version.name, "Paper 1.21.1");
    assert_eq!(r.players.online, 3);
    assert!(r.favicon.is_some());
    assert_eq!(r.enforces_secure_chat, Some(true));
    assert_eq!(r.players.sample.unwrap().len(), 1);
}

#[test]
fn test_parse_minimal_response() {
    let json = r#"{"version":{"name":"1.21","protocol":767},"players":{"max":100,"online":0},"description":"A Minecraft Server"}"#;
    let r: StatusResponse = serde_json::from_str(json).unwrap();
    assert_eq!(r.description.as_str().unwrap(), "A Minecraft Server");
    assert!(r.favicon.is_none());
}
