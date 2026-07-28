"""
mc-server-scanner — async Minecraft server scanner with masscan + postgres.
Runs a tiny HTTP server on port 9123 for live status + commands.
"""

import asyncio
import json
import os
import re
import signal
import sys

import asyncpg

from mc_whitelist import check_whitelist

PG_HOST = os.environ.get('PG_HOST', 'localhost')
PG_DB = os.environ.get('PG_DB', 'mcscanner')
PG_USER = os.environ.get('PG_USER', 'mcscanner')
PG_PASSWORD = os.environ.get('PG_PASSWORD', 'mcscanner_pass')
PORT = 25565
CONCURRENCY = 50
HTTP_PORT = 9123


# ─── State ────────────────────────────────────────────────────────

class State:
    def __init__(self):
        self.is_running = False
        self.scan_rate = int(os.environ.get('SCAN_RATE', '10000'))
        self.servers_scanned = 0

state = State()
cmd_queue: asyncio.Queue = asyncio.Queue()


# ─── DB ───────────────────────────────────────────────────────────

async def ensure_schema(pool):
    async with pool.acquire() as conn:
        await conn.execute('''
            CREATE TABLE IF NOT EXISTS servers (
                id SERIAL PRIMARY KEY,
                ip INET NOT NULL,
                port INTEGER NOT NULL DEFAULT 25565,
                version_name TEXT,
                players_online INTEGER DEFAULT 0,
                players_max INTEGER DEFAULT 0,
                latency_ms DOUBLE PRECISION,
                whitelisted BOOLEAN,
                last_seen TIMESTAMPTZ DEFAULT NOW(),
                UNIQUE(ip, port)
            )
        ''')
        for col in ['version_name', 'whitelisted', 'players_online', 'last_seen']:
            await conn.execute(f'CREATE INDEX IF NOT EXISTS idx_servers_{col} ON servers({col} DESC)')
        # Clean up old control tables if they exist
        await conn.execute('DROP TABLE IF EXISTS scanner_control')
        await conn.execute('DROP TABLE IF EXISTS scanner_status')


async def upsert_server(pool, data):
    async with pool.acquire() as conn:
        await conn.execute('''
            INSERT INTO servers (ip, port, version_name, players_online, players_max, latency_ms, whitelisted, last_seen)
            VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
            ON CONFLICT (ip, port)
            DO UPDATE SET
                version_name = EXCLUDED.version_name,
                players_online = EXCLUDED.players_online,
                players_max = EXCLUDED.players_max,
                latency_ms = EXCLUDED.latency_ms,
                whitelisted = EXCLUDED.whitelisted,
                last_seen = NOW()
        ''', data['ip'], data.get('port', PORT),
            data.get('version_name'),
            data.get('players_online', 0),
            data.get('players_max', 0),
            data.get('latency_ms'),
            data.get('whitelisted'),
        )


# ─── Scanner ──────────────────────────────────────────────────────

async def check_one(ip, pool, sem):
    """Probe a single IP. Only saves to DB on success with a version."""
    async with sem:
        from mcstatus import JavaServer
        try:
            server = JavaServer(ip, PORT, timeout=10)
            status = await server.async_status()
            if not status.version or not status.version.name:
                print(f'  ✗ {ip}  no version')
                return
            wl = check_whitelist(ip, PORT, version_name=status.version.name)
            data = {
                'ip': ip, 'port': PORT,
                'version_name': status.version.name,
                'players_online': status.players.online,
                'players_max': status.players.max,
                'latency_ms': round(status.latency, 2),
                'whitelisted': wl,
            }
            print(f'  ✓ {ip}  {status.version.name}  {status.players.online}/{status.players.max}  wl={wl}')
            await upsert_server(pool, data)
        except Exception as e:
            reason = str(e).split('\n')[0][:60]
            print(f'  ✗ {ip}  {reason}')


async def run_masscan(pool, rate, sem):
    """Run masscan and dispatch probes until a stop command is received."""
    cmd = f'masscan 0.0.0.0/0 -p{PORT} --exclude 255.255.255.255 --exclude 6.0.0.0/8 --exclude 7.0.0.0/8 --exclude 11.0.0.0/8 --exclude 21.0.0.0/8 --exclude 22.0.0.0/8 --exclude 26.0.0.0/8 --exclude 30.0.0.0/8 --exclude 40.0.0.0/8 --exclude 44.0.0.0/8 --exclude 50.0.0.0/8 --exclude 55.0.0.0/8 --exclude 56.0.0.0/8 --exclude 214.0.0.0/8 --exclude 215.0.0.0/8 --max-rate {rate}'
    print(f'Starting: {cmd}')

    proc = await asyncio.create_subprocess_shell(
        cmd, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.STDOUT,
        preexec_fn=lambda: signal.signal(signal.SIGINT, signal.SIG_IGN),
    )
    ip_re = re.compile(rb'\b(?:[0-9]{1,3}\.){3}[0-9]{1,3}\b')
    pending = []

    async def flush():
        nonlocal pending
        if not pending:
            return
        batch = pending[:]
        pending = []
        await asyncio.gather(*batch, return_exceptions=True)

    try:
        while True:
            # Drain command queue
            while not cmd_queue.empty():
                cmd_text = await cmd_queue.get()
                if cmd_text == 'stop':
                    print('\nStop command received.')
                    await flush()
                    proc.terminate()
                    try:
                        await asyncio.wait_for(proc.wait(), timeout=5)
                    except asyncio.TimeoutError:
                        proc.kill()
                    return
                elif cmd_text.startswith('rate:'):
                    state.scan_rate = int(cmd_text.split(':')[1])
                    print(f'Rate updated to {state.scan_rate}')
                elif cmd_text.startswith('force_rescan:'):
                    target = cmd_text.split(':', 1)[1]
                    print(f'Force rescan: {target}')
                    asyncio.create_task(check_one(target, pool, sem))

            try:
                line = await asyncio.wait_for(proc.stdout.readline(), timeout=0.5)
            except asyncio.TimeoutError:
                continue

            if not line:
                break
            m = ip_re.search(line)
            if m:
                ip = m.group().decode()
                print(f'→ {ip}')
                task = asyncio.create_task(check_one(ip, pool, sem))
                pending.append(task)
                state.servers_scanned += 1
                if len(pending) >= 50:
                    await flush()
    except asyncio.CancelledError:
        for t in pending:
            t.cancel()
        proc.terminate()
        raise

    await flush()
    await proc.wait()


async def scanner_loop(pool):
    """Main loop: idle → start → run → stop → idle."""
    sem = asyncio.Semaphore(CONCURRENCY)
    while True:
        # Idle
        state.is_running = False
        print('Scanner idle. Waiting for start command...')
        while True:
            cmd = await cmd_queue.get()
            if cmd == 'start':
                break
            if cmd.startswith('rate:'):
                state.scan_rate = int(cmd.split(':')[1])
                print(f'Rate updated to {state.scan_rate}')

        # Running
        state.is_running = True
        print(f'Starting scan at {state.scan_rate} pkts/s')
        await run_masscan(pool, state.scan_rate, sem)
        state.is_running = False
        print('Scan finished.')


# ─── Tiny HTTP server ─────────────────────────────────────────────

async def http_handler(reader, writer):
    try:
        raw = await asyncio.wait_for(reader.readuntil(b'\r\n\r\n'), timeout=5)
    except (asyncio.TimeoutError, asyncio.IncompleteReadError):
        writer.close()
        return

    try:
        request_line = raw.split(b'\r\n')[0].decode()
        method, path, _ = request_line.split(' ')
    except Exception:
        writer.close()
        return

    # Read body for POST
    body = b''
    if method == 'POST':
        for line in raw.split(b'\r\n'):
            if line.lower().startswith(b'content-length:'):
                cl = int(line.split(b':')[1].strip())
                body = await asyncio.wait_for(reader.readexactly(cl), timeout=3)
                break

    status_code = 200
    resp_body = b''

    try:
        if method == 'GET' and path == '/status':
            resp_body = json.dumps({
                'is_running': state.is_running,
                'scan_rate': state.scan_rate,
                'servers_scanned': state.servers_scanned,
            }).encode()

        elif method == 'POST' and path == '/command':
            data = json.loads(body.decode())
            cmd = data.get('command', '')
            await cmd_queue.put(cmd)
            resp_body = b'{"ok":true}'

        else:
            status_code = 404
            resp_body = b'{"error":"not found"}'
    except Exception as e:
        status_code = 400
        resp_body = json.dumps({'error': str(e)}).encode()

    header = (
        f'HTTP/1.1 {status_code} {"OK" if status_code == 200 else "Error"}\r\n'
        f'Content-Type: application/json\r\n'
        f'Content-Length: {len(resp_body)}\r\n'
        f'Access-Control-Allow-Origin: *\r\n'
        f'\r\n'
    ).encode()
    writer.write(header + resp_body)
    await writer.drain()
    writer.close()


async def http_server():
    server = await asyncio.start_server(http_handler, '0.0.0.0', HTTP_PORT)
    print(f'HTTP status server on :{HTTP_PORT}')
    async with server:
        await server.serve_forever()


# ─── Main ─────────────────────────────────────────────────────────

async def main():
    pool = await asyncpg.create_pool(
        host=PG_HOST, database=PG_DB,
        user=PG_USER, password=PG_PASSWORD,
        min_size=2, max_size=10,
    )
    await ensure_schema(pool)

    # Run HTTP server and scanner loop concurrently
    await asyncio.gather(
        http_server(),
        scanner_loop(pool),
    )


if __name__ == '__main__':
    try:
        asyncio.run(main())
    except KeyboardInterrupt:
        print('\nStopped.')
