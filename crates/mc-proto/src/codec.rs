use crate::error::{Error, Result};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Write a Minecraft VarInt.
pub fn write_varint(buf: &mut Vec<u8>, val: i32) {
    // Use unsigned to avoid infinite loop on negative values (arithmetic right shift)
    let mut uval = val as u32;
    loop {
        let mut byte = (uval & 0x7F) as u8;
        uval >>= 7;
        if uval != 0 {
            byte |= 0x80;
        }
        buf.push(byte);
        if uval == 0 {
            break;
        }
    }
}

/// Read a VarInt from an async reader.
pub async fn read_varint<R: AsyncRead + Unpin>(r: &mut R) -> Result<i32> {
    let mut val = 0i32;
    let mut shift = 0;
    loop {
        let byte = read_exact(r).await?;
        val |= ((byte & 0x7F) as i32) << shift;
        if byte & 0x80 == 0 {
            return Ok(val);
        }
        shift += 7;
        if shift >= 35 {
            return Err(Error::InvalidVarInt);
        }
    }
}

async fn read_exact<R: AsyncRead + Unpin>(r: &mut R) -> Result<u8> {
    let mut buf = [0u8; 1];
    r.read_exact(&mut buf).await?;
    Ok(buf[0])
}

/// Read exactly `len` bytes.
pub async fn read_bytes<R: AsyncRead + Unpin>(r: &mut R, len: usize) -> Result<Vec<u8>> {
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).await?;
    Ok(buf)
}

/// Write a length-prefixed UTF-8 string.
pub fn write_string(buf: &mut Vec<u8>, s: &str) {
    let encoded = s.as_bytes();
    write_varint(buf, encoded.len() as i32);
    buf.extend_from_slice(encoded);
}

/// Read a length-prefixed string.
pub async fn read_string<R: AsyncRead + Unpin>(r: &mut R) -> Result<String> {
    let len = read_varint(r).await?;
    if !(0..=65535).contains(&len) {
        return Err(Error::Protocol(format!("invalid string length {len}")));
    }
    let bytes = read_bytes(r, len as usize).await?;
    String::from_utf8(bytes).map_err(|_| Error::Protocol("invalid UTF-8".into()))
}

/// Send a Minecraft packet (length prefix + packet ID + payload).
pub async fn send_packet<W: AsyncWrite + Unpin>(
    w: &mut W,
    pid: u8,
    data: &[u8],
) -> Result<()> {
    let mut frame = Vec::new();
    write_varint(&mut frame, pid as i32);
    frame.extend_from_slice(data);
    let mut header = Vec::new();
    write_varint(&mut header, frame.len() as i32);
    w.write_all(&header).await?;
    w.write_all(&frame).await?;
    w.flush().await?;
    Ok(())
}

/// Receive a Minecraft packet. Returns (packet_id, payload).
pub async fn recv_packet<R: AsyncRead + Unpin>(
    r: &mut R,
) -> Result<(u8, Vec<u8>)> {
    let packet_len = read_varint(r).await?;
    if !(1..=2_000_000).contains(&packet_len) {
        return Err(Error::Protocol(format!(
            "invalid packet length {packet_len}"
        )));
    }
    let buf = read_bytes(r, packet_len as usize).await?;
    let mut cursor = &buf[..];
    let pid = read_varint(&mut cursor).await? as u8;
    let consumed = buf.len() - cursor.len();
    let data = buf[consumed..].to_vec();
    Ok((pid, data))
}

/// Number of bytes a VarInt encoding takes.
pub fn varint_len(mut val: i32) -> usize {
    let mut len = 0;
    loop {
        len += 1;
        val >>= 7;
        if val == 0 {
            return len;
        }
    }
}
