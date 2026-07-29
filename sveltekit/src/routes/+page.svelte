<script lang="ts">
	import { page } from '$app/stores';
	import { onMount } from 'svelte';

	let { data }: { data: import('./$types.js').PageData } = $props();

	let search = $state(data.search ?? '');
	let wl_filter = $state(data.wl_filter ?? '');

	let is_running = $state(data.status.is_running);
	let scan_rate = $state(data.status.scan_rate);
	let total_servers = $state(data.status.total_servers);
	let rate_input = $state(String(data.status.scan_rate));
	let live_scans = $state<Array<Record<string, unknown>>>([]);

	function wl_label(val: boolean | null): string {
		if (val === true) return '⚠️ Whitelisted';
		if (val === false) return '✅ Open';
		return '❓ Unknown';
	}

	function wl_color(val: boolean | null): string {
		if (val === true) return '#e74c3c';
		if (val === false) return '#2ecc71';
		return '#95a5a6';
	}

	function cleanMotd(m: string | null): string {
		if (!m) return '';
		let t = m;
		if (t.startsWith('{') || t.startsWith('[')) {
			try {
				const o = JSON.parse(t);
				const extract = (x: any): string => {
					if (typeof x === 'string') return x;
					if (x?.text) return x.text + (x.extra ? x.extra.map((e: any) => typeof e === 'string' ? e : extract(e)).join('') : '');
					return '';
				};
				if (Array.isArray(o)) return o.map(extract).join('');
				return extract(o);
			} catch {}
		}
		t = t.replace(/§[0-9a-fk-or]/gi, '');
		t = t.replace(/<[^>]+>/g, '');
		return t.slice(0, 120);
	}

	function sortUrl(col: string): string {
		const params = new URLSearchParams($page.url.searchParams);
		const currentDir = params.get('dir') === 'asc' ? 'desc' : 'asc';
		const newDir = params.get('sort') === col ? currentDir : 'desc';
		params.set('sort', col); params.set('dir', newDir);
		params.set('page', '1');
		return `?${params.toString()}`;
	}

	function sortArrow(col: string): string {
		if (data.sort !== col) return '';
		return data.dir === 'asc' ? ' ▲' : ' ▼';
	}

	function handleSearch() {
		const p = new URLSearchParams($page.url.searchParams);
		if (search) p.set('q', search); else p.delete('q');
		p.set('page', '1');
		window.location.href = `?${p.toString()}`;
	}

	function handleWlFilter() {
		const p = new URLSearchParams($page.url.searchParams);
		if (wl_filter) p.set('whitelisted', wl_filter); else p.delete('whitelisted');
		p.set('page', '1');
		window.location.href = `?${p.toString()}`;
	}

	function pageUrl(p: number): string {
		const p2 = new URLSearchParams($page.url.searchParams);
		p2.set('page', String(p));
		return `?${p2.toString()}`;
	}

	async function sendCommand(cmd: string) {
		await fetch('/api/control', {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: JSON.stringify({ command: cmd })
		});
	}

	async function setRate() {
		const v = parseInt(rate_input);
		if (v > 0 && v <= 1000000) await sendCommand('rate:' + v);
	}

	async function deleteServer(ip: string) {
		await fetch(`/api/servers/${ip}`, { method: 'DELETE' });
		window.location.reload();
	}

	async function rescanServer(ip: string) {
		await fetch('/api/rescan', {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: JSON.stringify({ ip })
		});
	}

	async function clearAll() {
		if (!confirm('Delete ALL server records?')) return;
		await fetch('/api/servers/clear', { method: 'POST' });
		window.location.reload();
	}

	async function copyIp(ip: string) {
		try {
			await navigator.clipboard.writeText(ip);
		} catch {
			const el = document.createElement('textarea');
			el.value = ip;
			document.body.appendChild(el);
			el.select();
			document.execCommand('copy');
			document.body.removeChild(el);
		}
	}

	onMount(() => {
		const poll = async () => {
			try {
				const r = await fetch('/api/status');
				if (!r.ok) return;
				const s = await r.json();
				is_running = s.is_running;
				scan_rate = s.scan_rate;
				total_servers = s.total_servers ?? s.servers_scanned ?? 0;
				rate_input = String(s.scan_rate);
			} catch {}
		};
		poll();
		const iv = setInterval(poll, 2000);
		let lastId = 0;
		const pollNew = async () => {
			try {
				const r = await fetch('/api/servers/since?id=' + lastId);
				const rows = await r.json();
				if (rows.length > 0) {
					lastId = rows[rows.length - 1].id;
					for (const row of rows) live_scans = [row, ...live_scans].slice(0, 50);
				}
			} catch {}
		};
		const iv2 = setInterval(pollNew, 3000);
		return () => { clearInterval(iv); clearInterval(iv2); };
	});
</script>

<svelte:head><title>MC Server Scanner</title></svelte:head>

<div class="container">
	<h1>🌍 MC Server Scanner</h1>

	<div class="status-bar">
		<span class="status-dot">
			<span class="dot" class:dot-green={is_running} class:dot-red={!is_running}></span>
			{is_running ? 'Scanning' : 'Stopped'}
		</span>
		<span class="sep">|</span>
		<span>Rate: <b>{scan_rate.toLocaleString()}</b> pkts/s</span>
		<span class="sep">|</span>
		<span>Servers found: <b>{total_servers.toLocaleString()}</b></span>
		<span class="spacer"></span>
		<div class="rate-group">
			<input type="number" bind:value={rate_input} min="100" max="1000000" step="1000"
				onkeydown={e => e.key === 'Enter' && setRate()} />
			<button class="btn-blue" onclick={setRate}>Set Rate</button>
		</div>
		<button class="btn-toggle" class:btn-stop={is_running} class:btn-start={!is_running}
			onclick={() => sendCommand(is_running ? 'stop' : 'start')}>
			{is_running ? '⏹ Stop' : '▶ Start'}
		</button>
	</div>

	<div class="search-row">
		<input type="text" placeholder="Search IP or version..." bind:value={search}
			onkeydown={e => e.key === 'Enter' && handleSearch()} />
		<button class="btn-blue" onclick={handleSearch}>Search</button>
		<select bind:value={wl_filter} onchange={handleWlFilter}>
			<option value="">All statuses</option>
			<option value="open">✅ Open</option>
			<option value="whitelisted">⚠️ Whitelisted</option>
			<option value="unknown">❓ Unknown</option>
		</select>
		<button class="btn-danger" onclick={clearAll}>🗑 Clear All</button>
	</div>

	{#if live_scans.length > 0}
		<div class="live-box">
			<h3>📡 Live New Scans</h3>
			{#each live_scans.slice(0, 10) as s}
				<div class="live-row">
					<span class="mono">{s.ip}:{s.port}</span>
					<span>{s.version_name as string || '-'}</span>
					<span class="muted">{s.players_online}/{s.players_max} players</span>
					<span style="color:{wl_color(s.whitelisted as boolean|null)};font-weight:600">{wl_label(s.whitelisted as boolean|null)}</span>
				</div>
			{/each}
		</div>
	{/if}

	<div class="table-wrap">
		<table>
			<thead>
				<tr>
					<th onclick={() => window.location.href = sortUrl('ip')}>Server{sortArrow('ip')}</th>
					<th onclick={() => window.location.href = sortUrl('version_name')}>Version{sortArrow('version_name')}</th>
					<th onclick={() => window.location.href = sortUrl('players_online')}>Players{sortArrow('players_online')}</th>
					<th onclick={() => window.location.href = sortUrl('latency_ms')}>Latency{sortArrow('latency_ms')}</th>
					<th onclick={() => window.location.href = sortUrl('whitelisted')}>Status{sortArrow('whitelisted')}</th>
					<th onclick={() => window.location.href = sortUrl('last_seen')}>Last Seen{sortArrow('last_seen')}</th>
					<th>Actions</th>
					<th>Links</th>
				</tr>
			</thead>
			<tbody>
				{#each data.servers as s, i}
					<tr class:row-even={i % 2 === 0} class:row-odd={i % 2 !== 0}>
						<td class="server-cell">
							{#if s.icon}
								<img src={s.icon as string} alt="" class="server-icon" />
							{/if}
							<div class="server-info">
								<span class="mono copy-ip" onclick={() => copyIp(s.ip)} title="Click to copy">{s.ip}:{s.port}</span>
								{#if s.motd}
									<span class="motd-preview" title={cleanMotd(s.motd as string)}>{cleanMotd(s.motd as string)}</span>
								{/if}
							</div>
						</td>
						<td>{s.version_name || '-'}</td>
						<td class="center">{s.players_online}/{s.players_max}</td>
						<td class="right">{s.latency_ms ? `${s.latency_ms}ms` : '-'}</td>
						<td class="center" style="color:{wl_color(s.whitelisted as boolean|null)};font-weight:600">{wl_label(s.whitelisted as boolean|null)}</td>
						<td class="right small muted">{new Date(s.last_seen).toLocaleString()}</td>
						<td class="center actions">
							<button class="btn-sm btn-blue" onclick={() => rescanServer(s.ip)} title="Rescan">↻</button>
							<button class="btn-sm btn-danger" onclick={() => deleteServer(s.ip)} title="Delete">✕</button>
						</td>
						<td class="center links">
							<a href="https://ipinfo.io/{s.ip}" target="_blank">ipinfo</a>
							<span class="sep"> · </span>
							<a href="https://www.shodan.io/host/{s.ip}" target="_blank">shodan</a>
						</td>
					</tr>
				{/each}
				{#if data.servers.length === 0}
					<tr><td colspan="8" class="empty">No servers found.</td></tr>
				{/if}
			</tbody>
		</table>
	</div>

	{#if data.total_pages > 1}
		<div class="pagination">
			{#if data.page > 1}
				<a href={pageUrl(1)} class="page-link">««</a>
				<a href={pageUrl(data.page - 1)} class="page-link">«</a>
			{/if}
			<span class="page-info">Page {data.page} of {data.total_pages}</span>
			{#if data.page < data.total_pages}
				<a href={pageUrl(data.page + 1)} class="page-link">»</a>
				<a href={pageUrl(data.total_pages)} class="page-link">»»</a>
			{/if}
		</div>
	{/if}
</div>

<style>
	:global(*) { box-sizing:border-box; margin:0; padding:0; }
	:global(body) { font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',system-ui,sans-serif; background:#0d1117; color:#c9d1d9; overflow:hidden; }
	:global(html) { overflow:hidden; }
	a { color:#58a6ff; text-decoration:none; }
	a:hover { text-decoration:underline; }

	.container { max-width:1400px; margin:0 auto; padding:20px; height:100vh; overflow-y:auto; }
	h1 { margin:0 0 4px 0; font-size:24px; }

	.status-bar {
		display:flex; gap:12px; align-items:center; flex-wrap:wrap;
		padding:12px 16px; background:#161b22; border:1px solid #30363d;
		border-radius:8px; margin:12px 0 20px 0; font-size:14px;
	}
	.dot { display:inline-block; width:10px; height:10px; border-radius:50%; margin-right:6px; }
	.dot-green { background:#2ecc71; }
	.dot-red { background:#e74c3c; }
	.status-dot { display:flex; align-items:center; gap:4px; }
	.sep { color:#30363d; }
	.spacer { flex:1; }

	.rate-group { display:flex; gap:6px; align-items:center; }
	.rate-group input { width:100px; padding:5px 8px; border:1px solid #30363d; border-radius:4px; background:#0d1117; color:#c9d1d9; font-size:13px; }

	.btn-blue { padding:5px 12px; background:#238636; color:#fff; border:none; border-radius:4px; cursor:pointer; font-size:13px; }
	.btn-blue:hover { background:#2ea043; }
	.btn-danger { padding:5px 12px; background:#da3633; color:#fff; border:none; border-radius:4px; cursor:pointer; font-size:13px; }
	.btn-danger:hover { background:#f85149; }
	.btn-sm { padding:3px 8px; font-size:13px; border-radius:3px; cursor:pointer; border:none; color:#fff; }
	.btn-sm.btn-blue { background:#1f6feb; }
	.btn-sm.btn-blue:hover { background:#388bfd; }
	.btn-sm.btn-danger { background:#da3633; }
	.btn-sm.btn-danger:hover { background:#f85149; }

	.btn-toggle { padding:6px 20px; border:none; border-radius:4px; cursor:pointer; font-weight:600; font-size:13px; color:#fff; }
	.btn-stop { background:#da3633; }
	.btn-stop:hover { background:#f85149; }
	.btn-start { background:#238636; }
	.btn-start:hover { background:#2ea043; }

	.search-row { display:flex; gap:12px; margin-bottom:16px; flex-wrap:wrap; align-items:center; }
	.search-row input { padding:8px 12px; border:1px solid #30363d; border-radius:6px; background:#0d1117; color:#c9d1d9; font-size:14px; flex:1; min-width:200px; }
	.search-row select { padding:8px 12px; border:1px solid #30363d; border-radius:6px; background:#0d1117; color:#c9d1d9; font-size:14px; }

	.live-box { border:1px solid #238636; border-radius:8px; padding:12px 16px; margin-bottom:16px; background:#0d1117; }
	.live-box h3 { font-size:14px; margin-bottom:8px; color:#2ea043; }
	.live-row { display:flex; gap:16px; font-size:13px; padding:4px 0; border-bottom:1px solid #21262d; }
	.live-row:last-child { border-bottom:none; }

	.table-wrap { overflow-x:auto; overflow-y:hidden; border:1px solid #30363d; border-radius:8px; }
	table { width:100%; border-collapse:collapse; font-size:13px; }
	thead th { padding:10px 12px; text-align:left; cursor:pointer; white-space:nowrap; background:#161b22; border-bottom:1px solid #30363d; font-weight:600; }
	thead th:hover { color:#58a6ff; }
	tbody td { padding:8px 12px; border-top:1px solid #21262d; vertical-align:middle; }
	.row-even { background:#0d1117; }
	.row-odd { background:#161b22; }

	.server-cell { display:flex; align-items:center; gap:8px; }
	.server-icon { width:32px; height:32px; border-radius:4px; image-rendering:pixelated; flex-shrink:0; }
	.server-info { display:flex; flex-direction:column; gap:2px; min-width:0; }
	.copy-ip { cursor:pointer; }
	.copy-ip:hover { color:#58a6ff; }
	.motd-preview { font-size:11px; color:#8b949e; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; max-width:240px; cursor:help; }

	.mono { font-family:'SF Mono','Fira Code','Cascadia Code',monospace; }
	.center { text-align:center; }
	.right { text-align:right; }
	.small { font-size:12px; }
	.muted { color:#8b949e; }
	.actions { white-space:nowrap; display:flex; gap:4px; justify-content:center; }
	.actions .btn-sm { display:inline-flex; align-items:center; justify-content:center; width:26px; height:26px; }
	.links a { font-size:12px; }
	.empty { padding:40px; text-align:center; color:#8b949e; }

	.pagination { display:flex; justify-content:center; gap:8px; margin-top:16px; flex-wrap:wrap; }
	.page-link { padding:6px 12px; border:1px solid #30363d; border-radius:4px; color:#c9d1d9; font-size:13px; }
	.page-link:hover { background:#21262d; text-decoration:none; }
	.page-info { padding:6px 12px; color:#8b949e; font-size:13px; }
</style>
