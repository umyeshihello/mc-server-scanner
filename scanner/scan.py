"""
mc-server-scanner — async Minecraft server scanner with masscan + postgres.
Supports remote start/stop/rate control via database.
"""

import asyncio
import os
import re
import signal
import sys
from datetime import datetime, timezone

import asyncpg

from mc_whitelist import check_whitelist

PG_HOST = os.environ.get('PG_HOST', 'localhost')
PG_DB = os.environ.get('PG_DB', 'mcscanner')
PG_USER = os.environ.get('PG_USER', 'mcscanner')
PG_PASSWORD = os.environ.get('PG_PASSWORD', 'mcscanner_pass')
PORT = 25565
CONCURRENCY = 50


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

        await conn.execute('''
            CREATE TABLE IF NOT EXISTS scanner_status (
                id INTEGER PRIMARY KEY DEFAULT 1,
                is_running BOOLEAN NOT NULL DEFAULT FALSE,
                scan_rate INTEGER NOT NULL DEFAULT 10000,
                servers_scanned INTEGER NOT NULL DEFAULT 0,
                last_updated TIMESTAMPTZ DEFAULT NOW(),
                CONSTRAINT one_row CHECK (id = 1)
            )
        ''')
        await conn.execute('''
            INSERT INTO scanner_status (id, is_running, scan_rate)
            VALUES (1, FALSE, 10000)
            ON CONFLICT (id) DO NOTHING
        ''')

        await conn.execute('''
            CREATE TABLE IF NOT EXISTS scanner_control (
                id SERIAL PRIMARY KEY,
                command TEXT NOT NULL,
                issued_at TIMESTAMPTZ DEFAULT NOW(),
                acknowledged BOOLEAN DEFAULT FALSE
            )
        ''')


async def upsert_server(pool, data):
    sql = '''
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
    '''
    async with pool.acquire() as conn:
        await conn.execute(sql,
            data['ip'], data.get('port', PORT),
            data.get('version_name'),
            data.get('players_online', 0),
            data.get('players_max', 0),
            data.get('latency_ms'),
            data.get('whitelisted'),
        )


async def write_status(pool, is_running, scan_rate, servers_scanned):
    async with pool.acquire() as conn:
        await conn.execute('''
            UPDATE scanner_status SET
                is_running = $1, scan_rate = $2,
                servers_scanned = $3, last_updated = NOW()
            WHERE id = 1
        ''', is_running, scan_rate, servers_scanned)


async def poll_control(pool):
    """Check for unacknowledged control commands and return the latest one."""
    async with pool.acquire() as conn:
        row = await conn.fetchrow('''
            SELECT id, command FROM scanner_control
            WHERE acknowledged = FALSE
            ORDER BY id ASC LIMIT 1
        ''')
        if row:
            await conn.execute('UPDATE scanner_control SET acknowledged = TRUE WHERE id = $1', row['id'])
            return row['command']
    return None


async def check_one(ip, pool, sem):
    """Probe a single IP and write result to postgres."""
    async with sem:
        from mcstatus import JavaServer
        try:
            server = JavaServer(ip, PORT, timeout=10)
            status = await server.async_status()
            if not status.version or not status.version.name:
                return  # No version reported — not a real MC server

            wl = check_whitelist(ip, PORT, version_name=status.version.name)
            data = {
                'ip': ip,
                'port': PORT,
                'version_name': status.version.name,
                'players_online': status.players.online,
                'players_max': status.players.max,
                'latency_ms': round(status.latency, 2),
                'whitelisted': wl,
            }
            print(f'  ✓ {ip}  {status.version.name}  {status.players.online}/{status.players.max}  wl={wl}')
        except Exception as e:
            data = {'ip': ip, 'port': PORT}
            reason = str(e).split('\n')[0][:60]
            print(f'  ✗ {ip}  {reason}')

        await upsert_server(pool, data)


async def run_scanner(pool, scan_rate, counter):
    """Run masscan and process discovered IPs. Returns when stop command received."""
    cmd = f'masscan 0.0.0.0/0 -p{PORT} --exclude 255.255.255.255 --exclude 6.0.0.0/8 --exclude 7.0.0.0/8 --exclude 11.0.0.0/8 --exclude 21.0.0.0/8 --exclude 22.0.0.0/8 --exclude 26.0.0.0/8 --exclude 30.0.0.0/8 --exclude 40.0.0.0/8 --exclude 44.0.0.0/8 --exclude 50.0.0.0/8 --exclude 55.0.0.0/8 --exclude 56.0.0.0/8 --exclude 214.0.0.0/8 --exclude 215.0.0.0/8 --max-rate {scan_rate}'
    print(f'Starting: {cmd}')
    sem = asyncio.Semaphore(CONCURRENCY)

    proc = await asyncio.create_subprocess_shell(
        cmd,
        stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.STDOUT,
        preexec_fn=lambda: signal.signal(signal.SIGINT, signal.SIG_IGN),
    )

    ip_re = re.compile(rb'\b(?:[0-9]{1,3}\.){3}[0-9]{1,3}\b')
    pending = []

    async def flush_pending():
        nonlocal pending
        if not pending:
            return
        batch = pending[:]
        pending = []
        await asyncio.gather(*batch, return_exceptions=True)

    try:
        while True:
            # Check for commands between reads
            cmd = await poll_control(pool)
            if cmd == 'stop':
                print('\nStop command received.')
                await flush_pending()
                proc.terminate()
                try:
                    await asyncio.wait_for(proc.wait(), timeout=5)
                except asyncio.TimeoutError:
                    proc.kill()
                return
            if cmd and cmd.startswith('rate:'):
                scan_rate = int(cmd.split(':')[1])
                print(f'Rate updated to {scan_rate} (takes effect next scan)')

            if cmd and cmd.startswith('force_rescan:'):
                target_ip = cmd.split(':', 1)[1]
                print(f'Force rescan: {target_ip}')
                asyncio.create_task(check_one(target_ip, pool, sem))

            # Read next line with timeout so we can check for commands
            try:
                line = await asyncio.wait_for(proc.stdout.readline(), timeout=1.0)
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
                counter[0] += 1
                if len(pending) >= 50:
                    await flush_pending()

    except asyncio.CancelledError:
        for t in pending:
            t.cancel()
        proc.terminate()
        raise

    await flush_pending()
    await proc.wait()


async def main():
    pool = await asyncpg.create_pool(
        host=PG_HOST, database=PG_DB,
        user=PG_USER, password=PG_PASSWORD,
        min_size=2, max_size=10,
    )

    await ensure_schema(pool)

    # Read initial rate from DB or env
    async with pool.acquire() as conn:
        row = await conn.fetchrow('SELECT scan_rate FROM scanner_status WHERE id = 1')
    scan_rate = row['scan_rate'] if row else int(os.environ.get('SCAN_RATE', '10000'))
    counter = [0]

    print(f'Scanner starting. Default rate: {scan_rate} pkts/s')
    await write_status(pool, False, scan_rate, counter[0])

    while True:
        # Idle — waiting for start command
        await write_status(pool, False, scan_rate, counter[0])
        while True:
            cmd = await poll_control(pool)
            if cmd == 'start':
                break
            if cmd and cmd.startswith('rate:'):
                scan_rate = int(cmd.split(':')[1])
                print(f'Rate updated to {scan_rate} (idle)')
            await asyncio.sleep(0.5)

        # Running
        print('Start command received.')
        # Re-read the latest rate from status (user may have set it while idle)
        async with pool.acquire() as conn:
            row = await conn.fetchrow('SELECT scan_rate FROM scanner_status WHERE id = 1')
            if row:
                scan_rate = row['scan_rate']
        await write_status(pool, True, scan_rate, counter[0])
        await run_scanner(pool, scan_rate, counter)
        await write_status(pool, False, scan_rate, counter[0])
        print('Scanner stopped.')


if __name__ == '__main__':
    try:
        asyncio.run(main())
    except KeyboardInterrupt:
        print('\nStopped.')
