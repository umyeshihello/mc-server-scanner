use crate::error::{Error, Result};
use std::net::SocketAddr;
use std::time::Instant;
use tokio::net::TcpStream;
use tokio::time::{timeout, Duration};

use crate::StatusResponse;

// 6s: the scanner now egresses through the WireGuard tunnel (gluetun), so
// connect + first-packet round trips are slower than on a direct NIC.
const STATUS_TIMEOUT: Duration = Duration::from_secs(6);

/// Query a Minecraft server's status.
pub async fn query_server(addr: &SocketAddr, protocol: i32) -> Result<StatusResponse> {
    let start = Instant::now();

    let stream = timeout(STATUS_TIMEOUT, TcpStream::connect(addr))
        .await
        .map_err(|_| Error::Timeout)?
        .map_err(Error::Io)?;

    let (mut r, mut w) = stream.into_split();

    // ── Handshake ──
    let mut hs = Vec::new();
    crate::codec::write_varint(&mut hs, protocol);
    crate::codec::write_string(&mut hs, &addr.ip().to_string());
    hs.extend_from_slice(&addr.port().to_be_bytes());
    crate::codec::write_varint(&mut hs, 1);
    crate::codec::send_packet(&mut w, 0x00, &hs).await?;

    // ── Status Request ──
    crate::codec::send_packet(&mut w, 0x00, &[]).await?;

    // ── Status Response ──
    let (pid, data) = timeout(STATUS_TIMEOUT, crate::codec::recv_packet(&mut r))
        .await
        .map_err(|_| Error::Timeout)??;

    if pid != 0x00 {
        return Err(Error::UnexpectedPacket(pid));
    }

    let json_str = read_status_string(&data)?;
    let mut response: StatusResponse =
        serde_json::from_str(&json_str).map_err(Error::Json)?;

    response.latency_ms = start.elapsed().as_secs_f64() * 1000.0;
    Ok(response)
}

fn read_status_string(data: &[u8]) -> Result<String> {
    let mut cursor = data;
    let mut len = 0i32;
    let mut shift = 0;
    loop {
        if cursor.is_empty() {
            return Err(Error::Protocol("empty status response".into()));
        }
        let byte = cursor[0];
        cursor = &cursor[1..];
        len |= ((byte & 0x7F) as i32) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
    }
    if len < 0 || len as usize > cursor.len() {
        return Err(Error::Protocol(format!(
            "status string length {len} exceeds buffer {}",
            cursor.len()
        )));
    }
    let bytes = &cursor[..len as usize];
    String::from_utf8(bytes.to_vec())
        .map_err(|_| Error::Protocol("invalid UTF-8 in status response".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};

    #[tokio::test]
    async fn test_localhost_refused() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 25565);
        assert!(query_server(&addr, 767).await.is_err());
    }
}
