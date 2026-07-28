# mc-server-scanner

Scans the public IPv4 internet for Minecraft Java Edition servers, checks their status, and detects whether whitelist is enabled. Results are posted to a Discord webhook.

## Features

- **Masscan integration** — scans `0.0.0.0/0` on port 25565 at high rate
- **Server info** — version, player count, latency for every server found
- **Whitelist detection** — detects if a server enforces whitelist via login handshake probes
- **Protocol-version aware** — uses PrismarineJS protocol map to pick the right protocol for each server version
- **Encryption handshake** — completes full AES/CFB8 handshake for 1.21.4+ and 26.x servers where login changed
- **Discord webhook output** — posts formatted server info to your webhook in real-time

## Files

| File | Purpose |
|---|---|
| `aa.py` | Main scanner — masscan → mcstatus → whitelist check → webhook |
| `mc_whitelist.py` | Whitelist detection library — Minecraft login probe with encryption support |

## Requirements

- Python 3.11+
- `masscan` (for the actual scan; the connect-scan fallback works without it)
- Root / `CAP_NET_RAW` for masscan SYN scans

### Python packages

```
requests
mcstatus
cryptography
```

## Setup

### 1. Install masscan

```bash
git clone https://github.com/robertdavidgraham/masscan
cd masscan && make -j$(nproc)
sudo make install
# Or pin capability to run without sudo:
sudo setcap cap_net_raw+ep $(which masscan)
```

### 2. Install Python deps

```bash
pip install requests mcstatus cryptography
```

### 3. Configure the webhook

Edit `WEBHOOK` in `aa.py` to point at your Discord channel webhook:

```python
WEBHOOK = 'https://discord.com/api/webhooks/your-webhook-id/your-token'
```

### 4. Run

```bash
python3 aa.py
```

The script runs indefinitely — masscan streams discovered IPs and each one is probed as it arrives.

## How whitelist detection works

The library (`mc_whitelist.py`) does a Minecraft login handshake with a fake username and inspects the server's response:

1. **Pre-1.19** (< protocol 759): Sends `username` → server responds with disconnect or login success
2. **1.19–1.21.3** (protocol 759–768): Sends `username + hasSig(false)` 
3. **1.21.4+** (protocol 769+): Sends `username + UUID(zeros)`  
4. **26.x+** (protocol 774+): Sends `username + UUID(zeros)`, completes AES/CFB8 encryption handshake

If the server sends a disconnect containing "whitelist", the server is flagged as **WHITELISTED**.  
If the login start is accepted (encryption request / login success), the server is **OPEN**.  
If the protocol version doesn't match, the result is **UNKNOWN**.

### Server software prefixes handled

Paper, Purpur, Spigot, CraftBukkit, Fabric, Quilt, Forge, NeoForge, Mohist, Magma, Velocity, BungeeCord, Waterfall — stripped before version parsing.

## Limitations

- **Online-mode 26.x servers**: Auth check happens before whitelist check in Paper — we can't determine whitelist status without a real Minecraft account. These show as UNKNOWN.
- **Rate limiting**: Paper servers throttle rapid connections. The scanner sends 1–2 probes per server, so this rarely triggers in production.

## Protocol version map

Version-to-protocol mapping sourced from [PrismarineJS/minecraft-data](https://github.com/PrismarineJS/minecraft-data). Covers all releases from 1.8 to 26.x (protocols 47–776).
