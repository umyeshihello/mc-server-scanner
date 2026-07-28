"""
mc-server-scanner — async Minecraft server scanner with masscan + postgres.

Scans 0.0.0.0/0 for port 25565, checks server info + whitelist,
stores results in PostgreSQL.
"""

import asyncio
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
SCAN_RATE = os.environ.get('SCAN_RATE', '1000')
PORT = 25565
CONCURRENCY = 50  # max simultaneous mcstatus probes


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
        # Index for search/sort
        await conn.execute('''
            CREATE INDEX IF NOT EXISTS idx_servers_version ON servers(version_name)
        ''')
        await conn.execute('''
            CREATE INDEX IF NOT EXISTS idx_servers_whitelisted ON servers(whitelisted)
        ''')
        await conn.execute('''
            CREATE INDEX IF NOT EXISTS idx_servers_players ON servers(players_online DESC)
        ''')
        await conn.execute('''
            CREATE INDEX IF NOT EXISTS idx_servers_last_seen ON servers(last_seen DESC)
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


async def check_one(ip, pool, sem):
    """Probe a single IP and write result to postgres."""
    async with sem:
        from mcstatus import JavaServer
        try:
            server = JavaServer(ip, PORT, timeout=10)
            status = await server.async_status()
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
            # Most IPs with port 25565 open aren't Minecraft servers
            data = {'ip': ip, 'port': PORT}
            reason = str(e).split('\n')[0][:60]
            print(f'  ✗ {ip}  {reason}')

        await upsert_server(pool, data)


async def masscan_reader(pool):
    """Read masscan output and dispatch probes."""
    cmd = f'masscan 0.0.0.0/0 -p{PORT} --exclude 255.255.255.255 --max-rate {SCAN_RATE}'
    print(f'Starting: {cmd}')
    print(f'Concurrency: {CONCURRENCY} workers')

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
            line = await proc.stdout.readline()
            if not line:
                break

            m = ip_re.search(line)
            if not m:
                continue

            ip = m.group().decode()
            print(f'→ {ip}')
            task = asyncio.create_task(check_one(ip, pool, sem))
            pending.append(task)

            # Flush in batches of 50 to avoid unbounded memory
            if len(pending) >= 50:
                await flush_pending()

        # Flush remaining
        await flush_pending()

    except asyncio.CancelledError:
        print('\nShutting down...')
        for t in pending:
            t.cancel()
        proc.terminate()
        raise


async def main():
    pool = await asyncpg.create_pool(
        host=PG_HOST,
        database=PG_DB,
        user=PG_USER,
        password=PG_PASSWORD,
        min_size=2,
        max_size=10,
    )

    await ensure_schema(pool)
    await masscan_reader(pool)


if __name__ == '__main__':
    try:
        asyncio.run(main())
    except KeyboardInterrupt:
        print('\nStopped.')
