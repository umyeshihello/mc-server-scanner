"""
mc-server-scanner — async scanner. Masscan on thread, dispatch on event loop.
Stop via asyncio.Event (event loop is now free to process it).
"""

import asyncio
import json
import os
import re
import signal
import subprocess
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

state = {
    'is_running': False,
    'scan_rate': int(os.environ.get('SCAN_RATE', '10000')),
    'servers_scanned': 0,
}
start_ev = asyncio.Event()
stop_ev = asyncio.Event()
_restart = asyncio.Event()


async def ensure_schema(pool):
    async with pool.acquire() as conn:
        await conn.execute('''
            CREATE TABLE IF NOT EXISTS servers (id SERIAL PRIMARY KEY, ip INET NOT NULL,
            port INTEGER NOT NULL DEFAULT 25565, version_name TEXT,
            players_online INTEGER DEFAULT 0, players_max INTEGER DEFAULT 0,
            latency_ms DOUBLE PRECISION, whitelisted BOOLEAN,
            motd TEXT, icon TEXT,
            last_seen TIMESTAMPTZ DEFAULT NOW(), UNIQUE(ip, port))
        ''')
        for col in ['version_name', 'whitelisted', 'players_online', 'last_seen']:
            await conn.execute(f'CREATE INDEX IF NOT EXISTS idx_servers_{col} ON servers({col} DESC)')
        # Add new columns if missing (existing DBs)
        for col, typ in [('motd', 'TEXT'), ('icon', 'TEXT')]:
            try:
                await conn.execute(f'ALTER TABLE servers ADD COLUMN IF NOT EXISTS {col} {typ}')
            except Exception:
                pass


async def upsert_server(pool, data):
    async with pool.acquire() as conn:
        await conn.execute('''
            INSERT INTO servers (ip,port,version_name,players_online,players_max,latency_ms,whitelisted,motd,icon,last_seen)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,NOW())
            ON CONFLICT (ip,port) DO UPDATE SET
            version_name=EXCLUDED.version_name, players_online=EXCLUDED.players_online,
            players_max=EXCLUDED.players_max, latency_ms=EXCLUDED.latency_ms,
            whitelisted=EXCLUDED.whitelisted, motd=EXCLUDED.motd, icon=EXCLUDED.icon, last_seen=NOW()
        ''', data['ip'], data.get('port', PORT), data.get('version_name'),
            data.get('players_online', 0), data.get('players_max', 0),
            data.get('latency_ms'), data.get('whitelisted'),
            data.get('motd'), data.get('icon'))


async def check_one(ip, pool, sem):
    async with sem:
        from mcstatus import JavaServer
        try:
            srv = JavaServer(ip, PORT, timeout=10)
            st = await srv.async_status()
            if not st.version or not st.version.name:
                print(f'  ✗ {ip}  no version', flush=True); return
            wl = check_whitelist(ip, PORT, version_name=st.version.name)
            # MOTD — serialize complex chat components as JSON, use raw string otherwise
            motd = None
            if st.description:
                if isinstance(st.description, str):
                    motd = st.description
                else:
                    try:
                        import json
                        motd = json.dumps(st.description)
                    except Exception:
                        motd = str(st.description)
            icon = getattr(st, 'icon', None)
            d = {'ip': ip, 'port': PORT, 'version_name': st.version.name,
                 'players_online': st.players.online, 'players_max': st.players.max,
                 'latency_ms': round(st.latency, 2), 'whitelisted': wl,
                 'motd': motd, 'icon': icon}
            print(f'  ✓ {ip}  {st.version.name}  {st.players.online}/{st.players.max}  wl={wl}', flush=True)
            await upsert_server(pool, d)
        except Exception as e:
            print(f'  ✗ {ip}  {str(e)[:60]}', flush=True)


def masscan_reader(rate: int, ip_queue: asyncio.Queue, loop: asyncio.AbstractEventLoop):
    """Thread: run masscan, push IPs to queue. Stops when stop_ev is set."""
    cmd = f'masscan 0.0.0.0/0 -p{PORT} --exclude 255.255.255.255 --exclude 6.0.0.0/8 '\
          f'--exclude 7.0.0.0/8 --exclude 11.0.0.0/8 --exclude 21.0.0.0/8 --exclude 22.0.0.0/8 '\
          f'--exclude 26.0.0.0/8 --exclude 28.0.0.0/8 --exclude 29.0.0.0/8 --exclude 30.0.0.0/8 '\
          f'--exclude 33.0.0.0/8 --exclude 40.0.0.0/8 --exclude 44.0.0.0/8 '\
          f'--exclude 50.0.0.0/8 --exclude 55.0.0.0/8 --exclude 56.0.0.0/8 --exclude 214.0.0.0/8 '\
          f'--exclude 215.0.0.0/8 --max-rate {rate}'
    print(f'[thr] {cmd}', flush=True)
    proc = subprocess.Popen(cmd, shell=True, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT,
                            preexec_fn=lambda: signal.signal(signal.SIGINT, signal.SIG_IGN))
    ip_re = re.compile(rb'\b(?:[0-9]{1,3}\.){3}[0-9]{1,3}\b')
    try:
        for raw in iter(proc.stdout.readline, b''):
            if stop_ev.is_set():
                print('[thr] stop_ev set, killing masscan', flush=True)
                break
            m = ip_re.search(raw)
            if m:
                fut = asyncio.run_coroutine_threadsafe(ip_queue.put(m.group().decode()), loop)
                fut.result(timeout=5)
    finally:
        proc.kill(); proc.wait()
        print('[thr] done', flush=True)


async def run_scan(pool):
    """Event loop: dispatch probe tasks from IP queue. Returns when stop_ev is set."""
    ip_queue = asyncio.Queue()
    sem = asyncio.Semaphore(CONCURRENCY)
    pending = []
    loop = asyncio.get_running_loop()

    # Start masscan reader thread
    th = loop.run_in_executor(None, masscan_reader, state['scan_rate'], ip_queue, loop)

    try:
        while True:
            if stop_ev.is_set():
                print('stop_ev detected, cleaning up...', flush=True)
                for t in pending: t.cancel()
                pending.clear()
                return

            try:
                ip = await asyncio.wait_for(ip_queue.get(), timeout=0.5)
            except asyncio.TimeoutError:
                # Clean up done tasks while idling
                pending = [t for t in pending if not t.done()]
                continue

            print(f'→ {ip}', flush=True)
            state['servers_scanned'] += 1
            t = asyncio.create_task(check_one(ip, pool, sem))
            pending.append(t)
            # Clean up completed tasks
            pending = [t for t in pending if not t.done()]
    finally:
        for t in pending:
            t.cancel()
        await th


async def scanner_loop(pool):
    while True:
        state['is_running'] = False
        _restart.clear()
        start_ev.clear()
        stop_ev.clear()
        print('Idle. Waiting for start...', flush=True)
        await start_ev.wait()

        while True:
            stop_ev.clear()
            state['servers_scanned'] = 0
            state['is_running'] = True
            print(f'Scanning at {state["scan_rate"]} pkts/s', flush=True)
            await run_scan(pool)
            state['is_running'] = False
            if not _restart.is_set():
                break
            _restart.clear()
            print(f'Restarting with rate {state["scan_rate"]}...', flush=True)


async def http_handler(reader, writer):
    try:
        raw = await asyncio.wait_for(reader.readuntil(b'\r\n\r\n'), timeout=5)
    except (asyncio.TimeoutError, asyncio.IncompleteReadError):
        writer.close(); return
    try:
        rl = raw.split(b'\r\n')[0].decode()
        method, path, _ = rl.split(' ')
    except Exception:
        writer.close(); return

    body = b''
    if method == 'POST':
        for ln in raw.split(b'\r\n'):
            if ln.lower().startswith(b'content-length:'):
                cl = int(ln.split(b':')[1].strip())
                body = await asyncio.wait_for(reader.readexactly(cl), timeout=3)
                break

    code = 200; resp = b''
    try:
        if method == 'GET' and path == '/status':
            resp = json.dumps(state).encode()
        elif method == 'POST' and path == '/command':
            data = json.loads(body.decode()); cmd = data.get('command', '')
            print(f'cmd: {cmd}', flush=True)
            if cmd == 'stop':
                stop_ev.set()
            elif cmd == 'start':
                start_ev.set()
            elif cmd.startswith('rate:'):
                state['scan_rate'] = int(cmd.split(':')[1])
                print(f'Rate set to {state["scan_rate"]}, scheduling restart', flush=True)
                if state['is_running']:
                    _restart.set()
                    stop_ev.set()
            elif cmd.startswith('force_rescan:'):
                ip = cmd.split(':', 1)[1]
                p = await asyncpg.create_pool(host=PG_HOST, database=PG_DB,
                    user=PG_USER, password=PG_PASSWORD, min_size=1, max_size=2)
                asyncio.create_task(check_one(ip, p, asyncio.Semaphore(1)))
            resp = b'{"ok":true}'
        else:
            code = 404; resp = b'{"error":"not found"}'
    except Exception as e:
        code = 400; resp = json.dumps({'error': str(e)}).encode()

    writer.write((f'HTTP/1.1 {code} {"OK" if code==200 else "Err"}\r\n'
                  f'Content-Type: application/json\r\n'
                  f'Content-Length: {len(resp)}\r\n'
                  f'Access-Control-Allow-Origin: *\r\n\r\n').encode() + resp)
    await writer.drain(); writer.close()


async def http_server():
    srv = await asyncio.start_server(http_handler, '0.0.0.0', HTTP_PORT)
    print(f'HTTP on :{HTTP_PORT}', flush=True)
    async with srv: await srv.serve_forever()


async def main():
    pool = await asyncpg.create_pool(host=PG_HOST, database=PG_DB,
        user=PG_USER, password=PG_PASSWORD, min_size=2, max_size=10)
    await ensure_schema(pool)
    print(f'Rate: {state["scan_rate"]}', flush=True)
    await asyncio.gather(http_server(), scanner_loop(pool))


if __name__ == '__main__':
    try:
        asyncio.run(main())
    except KeyboardInterrupt:
        print('\nBye.')
