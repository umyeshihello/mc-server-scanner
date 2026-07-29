"""
mc_whitelist.py — Detect if a Minecraft server enforces whitelist via login handshake.
Supports full encryption handshake for 26.x+ servers where whitelist check is post-auth.
"""

import os
import re
import socket
import struct

from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes
from cryptography.hazmat.backends import default_backend

# Protocol version map from PrismarineJS/minecraft-data
VERSION_MAP = [
    ((26, 2, 0), 776),
    ((26, 1, 2), 775),
    ((26, 1, 1), 775),
    ((26, 1, 0), 775),
    ((1, 21, 11), 774),
    ((1, 21, 10), 773),
    ((1, 21, 9), 773),
    ((1, 21, 8), 772),
    ((1, 21, 7), 772),
    ((1, 21, 6), 771),
    ((1, 21, 5), 770),
    ((1, 21, 4), 769),
    ((1, 21, 3), 768),
    ((1, 21, 2), 768),
    ((1, 21, 1), 767),
    ((1, 21, 0), 767),
    ((1, 20, 6), 766),
    ((1, 20, 5), 766),
    ((1, 20, 4), 765),
    ((1, 20, 3), 765),
    ((1, 20, 2), 764),
    ((1, 20, 1), 763),
    ((1, 20, 0), 763),
    ((1, 19, 4), 762),
    ((1, 19, 3), 761),
    ((1, 19, 2), 760),
    ((1, 19, 1), 760),
    ((1, 19, 0), 759),
    ((1, 18, 2), 758),
    ((1, 18, 1), 757),
    ((1, 18, 0), 757),
    ((1, 17, 1), 756),
    ((1, 17, 0), 755),
    ((1, 16, 5), 754),
    ((1, 16, 4), 754),
    ((1, 16, 3), 753),
    ((1, 16, 2), 751),
    ((1, 16, 1), 736),
    ((1, 16, 0), 735),
    ((1, 15, 2), 578),
    ((1, 15, 1), 575),
    ((1, 15, 0), 573),
    ((1, 14, 4), 498),
    ((1, 14, 3), 490),
    ((1, 14, 2), 485),
    ((1, 14, 1), 480),
    ((1, 14, 0), 477),
    ((1, 13, 2), 404),
    ((1, 13, 1), 401),
    ((1, 13, 0), 393),
    ((1, 12, 2), 340),
    ((1, 12, 1), 338),
    ((1, 12, 0), 335),
    ((1, 11, 2), 316),
    ((1, 11, 1), 316),
    ((1, 11, 0), 315),
    ((1, 10, 2), 210),
    ((1, 10, 1), 210),
    ((1, 10, 0), 210),
    ((1, 9, 4), 110),
    ((1, 9, 3), 110),
    ((1, 9, 2), 109),
    ((1, 9, 1), 108),
    ((1, 9, 0), 107),
    ((1, 8, 9), 47),
    ((1, 8, 8), 47),
    ((1, 8, 7), 47),
    ((1, 8, 6), 47),
    ((1, 8, 5), 47),
    ((1, 8, 4), 47),
    ((1, 8, 3), 47),
    ((1, 8, 2), 47),
    ((1, 8, 1), 47),
    ((1, 8, 0), 47),
]

# Login Start format thresholds
LOGIN_START_UUID = 769       # 1.21.4+ (protocol ≥ 769): username + UUID (16 bytes)
LOGIN_START_HAS_SIG = 759    # 1.19-1.21.3 (protocol 759-768): username + hasSig(false)
# Pre-1.19: just username (protocol < 759)

ENCRYPTION_THRESHOLD = 774   # 1.21.11+ needs encryption handshake for post-login detection


def _protocol_from_version(parsed):
    if not parsed: return None
    m, n, p = parsed

    for (vm, vn, vp), proto in VERSION_MAP:
        if (vm, vn, vp) == (m, n, p): return proto

    best, best_p = None, -1
    for (vm, vn, vp), proto in VERSION_MAP:
        if (vm, vn) == (m, n) and vp <= p and vp > best_p:
            best, best_p = proto, vp
    if best: return best

    for (vm, vn, vp), proto in VERSION_MAP:
        if (vm, vn) == (m, n) and vp == 0: return proto
    return None


def _parse_version(version_name):
    if not version_name: return None
    cleaned = re.sub(
        r'^(Paper|Purpur|Spigot|CraftBukkit|Fabric|Quilt|Forge|NeoForge|Mohist|Magma|Arclight|CatServer|Crucible|Velocity|BungeeCord|Waterfall|Travertine)\s+',
        '', version_name, flags=re.IGNORECASE
    )
    cleaned = re.sub(r'\s+\(.*?\)$', '', cleaned)
    cleaned = re.sub(r'\s+-.*$', '', cleaned)
    cleaned = cleaned.strip()
    m = re.match(r'(\d+)\.(\d+)(?:\.(\d+))?', cleaned)
    if not m: return None
    return (int(m.group(1)), int(m.group(2)), int(m.group(3)) if m.group(3) else 0)


# ---- Protocol primitives ----

def _varint(v):
    b = b''
    while True:
        x = v & 0x7F
        v >>= 7
        if v: x |= 0x80
        b += bytes([x])
        if not v: break
    return b


def _read_varint(sock):
    r, s = 0, 0
    while True:
        c = sock.recv(1)
        if not c: raise ConnectionError()
        b = c[0]
        r |= (b & 0x7F) << s
        if not (b & 0x80): break
        s += 7
    return r


def _write_str(s):
    e = s.encode()
    return _varint(len(e)) + e


def _read_str(sock):
    n = _read_varint(sock)
    d = b''
    while len(d) < n:
        c = sock.recv(n - len(d))
        if not c: raise ConnectionError()
        d += c
    return d.decode('utf-8', errors='replace')


def _read_byte_array(sock):
    n = _read_varint(sock)
    d = b''
    while len(d) < n:
        c = sock.recv(n - len(d))
        if not c: raise ConnectionError()
        d += c
    return d


def _send(sock, pid, data=b''):
    buf = _varint(pid) + data
    sock.send(_varint(len(buf)) + buf)


def _recv_raw(sock):
    """Read raw packet bytes without decryption."""
    l = _read_varint(sock)
    pid = _read_varint(sock)
    dlen = l - len(_varint(pid))
    d = b''
    while len(d) < dlen:
        c = sock.recv(dlen - len(d))
        if not c: raise ConnectionError()
        d += c
    return pid, d


# ---- AES/CFB8 encryption for post-26.x handshake ----

class _EncryptedStream:
    """Wraps a socket with AES/CFB8 encryption maintaining decryptor state."""

    def __init__(self, sock, shared_secret):
        self.sock = sock
        cipher = Cipher(algorithms.AES(shared_secret), modes.CFB8(shared_secret), backend=default_backend())
        self.decryptor = cipher.decryptor()
        self.encryptor = cipher.encryptor()

    def read_varint(self):
        r, s = 0, 0
        while True:
            c = self.sock.recv(1)
            if not c:
                raise ConnectionError()
            b = self.decryptor.update(c)[0]
            r |= (b & 0x7F) << s
            if not (b & 0x80):
                break
            s += 7
        return r

    def read_packet(self):
        l = self.read_varint()
        pid = self.read_varint()
        dlen = l - len(_varint(pid))
        data = b''
        while len(data) < dlen:
            c = self.sock.recv(dlen - len(data))
            if not c:
                raise ConnectionError()
            data += self.decryptor.update(c)
        return pid, data


# ---- Login probe with optional encryption handshake ----

def _login_probe_full(ip, port, proto, timeout=6):
    """
    Complete login handshake, including encryption if needed (26.x+).

    Returns (whitelisted, server_heard) — same semantics as _probe_handshake.
    """
    try:
        sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        sock.settimeout(timeout)
        sock.connect((ip, port))

        # Handshake -> login
        h = _varint(proto) + _write_str(ip) + struct.pack('>H', port) + _varint(2)
        _send(sock, 0x00, h)

        # Login Start
        login = _write_str('MayaBot')
        if proto >= LOGIN_START_UUID:
            login += b'\x00' * 16  # fake UUID
        elif proto >= LOGIN_START_HAS_SIG:
            login += bytes([0x00])
        _send(sock, 0x00, login)

        # Read response
        pid, data = _recv_raw(sock)

        if pid == 0x00:  # Disconnect before encryption
            raw = data.lower()
            sock.close()
            if b'whitelist' in raw or b'not allow' in raw or b'not_whitelisted' in raw:
                return True, True
            if b'decoder' in raw or b'failed to decode' in raw or b'decoderexception' in raw:
                return None, False
            return None, True

        if pid == 0x03:  # Login Success — read PLAY state for whitelist kick
            try:
                pid2, data2 = _recv_raw(sock)
                if pid2 == 0x00:
                    raw = data2.lower()
                    if b'whitelist' in raw or b'not allow' in raw or b'not_whitelisted' in raw:
                        sock.close()
                        return True, True
            except (socket.timeout, ConnectionError):
                pass
            sock.close()
            return False, True

        if pid == 0x01:  # Encryption Request
            # Parse from the raw data we already received
            # Encryption Request = Server ID (String) + Public Key (byte[]) + Verify Token (byte[])
            off = 0
            # Read Server ID
            sid_len = 0; shift = 0
            while True:
                b = data[off]; off += 1
                sid_len |= (b & 0x7F) << shift
                if not (b & 0x80): break
                shift += 7
            server_id = data[off:off+sid_len].decode('utf-8', errors='replace')
            off += sid_len

            # Read Public Key
            pk_len = 0; shift = 0
            while True:
                b = data[off]; off += 1
                pk_len |= (b & 0x7F) << shift
                if not (b & 0x80): break
                shift += 7
            pub_key = data[off:off+pk_len]
            off += pk_len

            # Read Verify Token
            vt_len = 0; shift = 0
            while True:
                b = data[off]; off += 1
                vt_len |= (b & 0x7F) << shift
                if not (b & 0x80): break
                shift += 7
            verify_token = data[off:off+vt_len]

            # Generate shared secret and encrypt
            shared_secret = os.urandom(16)
            pub_key_obj = serialization.load_der_public_key(pub_key, backend=default_backend())

            encrypted_secret = pub_key_obj.encrypt(
                shared_secret,
                padding.PKCS1v15()
            )
            encrypted_token = pub_key_obj.encrypt(
                verify_token,
                padding.PKCS1v15()
            )

            # Send Encryption Response
            resp = _varint(len(encrypted_secret)) + encrypted_secret
            resp += _varint(len(encrypted_token)) + encrypted_token
            _send(sock, 0x01, resp)

            # Enable encryption
            estream = _EncryptedStream(sock, shared_secret)

            # Read response (now encrypted)
            pid3, data3 = estream.read_packet()
            sock.close()

            if pid3 == 0x00:  # Disconnect after auth
                msg3 = data3.lower()
                if b'whitelist' in msg3 or b'not allow' in msg3 or b'not_whitelisted' in msg3:
                    return True, True
                # Post-encryption disconnect — can't determine whitelist
                return None, True

            if pid3 == 0x02:  # Login Success (26.x format)
                return None, True

            if pid3 == 0x03:  # Login Success (pre-26.x format)
                return None, True

            return None, True

        sock.close()
        return None, False

    except (socket.timeout, ConnectionRefusedError, ConnectionResetError, ConnectionAbortedError):
        return None, False
    except Exception:
        return None, False


def _read_str_from_bytes(data):
    """Read a Minecraft string from bytes. Returns (string, offset_after)."""
    off = 0
    slen = 0; shift = 0
    while True:
        b = data[off]; off += 1
        slen |= (b & 0x7F) << shift
        if not (b & 0x80): break
        shift += 7
    return data[off:off+slen].decode('utf-8', errors='replace')


def _build_login_start(username, proto):
    data = _write_str(username)
    if proto >= LOGIN_START_UUID:
        data += b'\x00' * 16
    elif proto >= LOGIN_START_HAS_SIG:
        # 1.19-1.21.x (759-774): username + hasSig=false
        data += bytes([0x00])
    return data


def _probe_handshake(ip, port, proto, timeout=4):
    """Simple handshake probe (pre-26.x or non-encrypted)."""
    try:
        sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        sock.settimeout(timeout)
        sock.connect((ip, port))

        h = _varint(proto) + _write_str(ip) + struct.pack('>H', port) + _varint(2)
        _send(sock, 0x00, h)
        _send(sock, 0x00, _build_login_start('MayaBot', proto))

        pid, data = _recv_raw(sock)

        if pid == 0x00:  # Disconnect
            # Scan raw bytes for keywords (handles new 1.20.5+ text component format)
            msg = data.lower()
            if b'whitelist' in msg or b'not allow' in msg or b'not_whitelisted' in msg:
                return True, True
            if b'decoder' in msg or b'failed to decode' in msg or b'decoderexception' in msg:
                return None, False
            return None, True

        if pid == 0x03:  # Login Success — read PLAY state for whitelist kick
            try:
                pid2, data2 = _recv_raw(sock)
                if pid2 == 0x00:
                    raw = data2.lower()
                    if b'whitelist' in raw or b'not allow' in raw or b'not_whitelisted' in raw:
                        sock.close()
                        return True, True
            except (socket.timeout, ConnectionError):
                pass
            sock.close()
            return False, True

        if pid == 0x01:  # Encryption Request — can't determine whitelist
            return None, True

        return None, False

    except (socket.timeout, ConnectionRefusedError, ConnectionResetError, ConnectionAbortedError):
        return None, False
    except Exception:
        return None, False


def check_whitelist(ip, port, version_name=None, timeout=4):
    protocols_to_try = []

    if version_name:
        parsed = _parse_version(version_name)
        if parsed:
            proto = _protocol_from_version(parsed)
            if proto:
                for offset in range(5):
                    if offset == 0:
                        protocols_to_try.append(proto)
                    else:
                        for sign in (-1, 1):
                            p = proto + sign * offset
                            if p > 0 and p not in protocols_to_try:
                                protocols_to_try.append(p)

    if 47 not in protocols_to_try:
        protocols_to_try.append(47)
    if 767 not in protocols_to_try:
        protocols_to_try.append(767)
        protocols_to_try.append(766)

    for proto in protocols_to_try:
        if proto >= ENCRYPTION_THRESHOLD:
            # Full handshake with encryption for 26.x+
            wl, heard = _login_probe_full(ip, port, proto, timeout)
        else:
            wl, heard = _probe_handshake(ip, port, proto, timeout)

        if wl is True: return True
        if wl is False: return False
        if heard: return None

    return None


if __name__ == '__main__':
    import sys
    target = sys.argv[1] if len(sys.argv) > 1 else '92.5.65.11'
    port = int(sys.argv[2]) if len(sys.argv) > 2 else 25565

    from mcstatus import JavaServer
    try:
        s = JavaServer(target, port, timeout=5)
        st = s.status()
        ver = st.version.name
        parsed = _parse_version(ver)
        proto = _protocol_from_version(parsed) if parsed else None
        print(f'{target}:{port}')
        print(f'  Version: {ver}')
        print(f'  Parsed:  {parsed} -> protocol {proto}')
        print(f'  Players: {st.players.online}/{st.players.max}')
    except Exception as e:
        print(f'{target}:{port} — status error: {e}')
        ver = None

    r = check_whitelist(target, port, version_name=ver)
    label = {True: '⚠️  WHITELISTED', False: '✅ OPEN', None: '❓ UNKNOWN'}[r]
    print(f'  Result:  {label}')
