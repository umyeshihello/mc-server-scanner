<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/stores';
	import { goto } from '$app/navigation';

	let { data }: { data: import('./$types.js').PageData } = $props();

	// Read current state from URL params (reactive via $page)
	let currentPage = $derived(Number($page.url.searchParams.get('page') || '1'));
	let currentSort = $derived($page.url.searchParams.get('sort') || 'last_seen');
	let currentDir = $derived($page.url.searchParams.get('dir') || 'desc');

	// Filter inputs: local editable state, committed to URL on submit
	let searchInput = $state($page.url.searchParams.get('q') || '');
	let withinInput = $state($page.url.searchParams.get('within') || '');
	let versionInput = $state($page.url.searchParams.get('version') || '');
	let pminInput = $state($page.url.searchParams.get('pmin') || '');
	let pmaxInput = $state($page.url.searchParams.get('pmax') || '');
	$effect(() => {
		searchInput = $page.url.searchParams.get('q') || '';
		withinInput = $page.url.searchParams.get('within') || '';
		versionInput = $page.url.searchParams.get('version') || '';
		pminInput = $page.url.searchParams.get('pmin') || '';
		pmaxInput = $page.url.searchParams.get('pmax') || '';
	});

	// Data from load function
	let servers = $derived(data.servers);
	let total = $derived(data.total);
	let totalPages = $derived(data.total_pages);

	// Status (polled)
	let is_running = $state(data.status.is_running);
	let scan_rate = $state(data.status.scan_rate);
	let servers_scanned = $state(data.status.servers_scanned);
	let discovered = $state(data.status.discovered);
	let hosts_found = $state(data.status.hosts_found ?? 0);
	let rate_input = $state(String(scan_rate));

	// Page-jump input
	let jumpInput = $state('');

	function urlWith(overrides: Record<string, string | number | null>): string {
		const p = new URLSearchParams($page.url.searchParams);
		for (const [k, v] of Object.entries(overrides)) {
			if (v === null || v === '') p.delete(k);
			else p.set(k, String(v));
		}
		return '?' + p.toString();
	}

	function sortBy(col: string) {
		const newDir = currentSort === col && currentDir === 'desc' ? 'asc' : 'desc';
		goto(urlWith({ sort: col, dir: newDir, page: 1 }), { replaceState: true, keepFocus: true });
	}

	function sortArrow(col: string): string {
		if (currentSort !== col) return '';
		return currentDir === 'asc' ? ' ▲' : ' ▼';
	}

	function handleSearch() {
		goto(urlWith({
			q: searchInput || null,
			within: withinInput || null,
			version: versionInput || null,
			pmin: pminInput || null,
			pmax: pmaxInput || null,
			page: 1
		}), { replaceState: true, keepFocus: true });
	}

	function clearFilters() {
		searchInput = ''; withinInput = ''; versionInput = ''; pminInput = ''; pmaxInput = '';
		goto(urlWith({ q: null, within: null, version: null, pmin: null, pmax: null, page: 1 }), { replaceState: true, keepFocus: true });
	}

	let copied = $state(false);
	async function copyServers() {
		const lines = servers.map((s: any) => `${s.ip}:${s.port ?? 25565}`);
		try {
			await navigator.clipboard.writeText(lines.join('\n'));
			copied = true;
			setTimeout(() => copied = false, 1500);
		} catch {}
	}

	function goToPage(p: number) {
		if (p < 1) p = 1;
		if (p > totalPages) p = totalPages;
		goto(urlWith({ page: p }), { replaceState: true, keepFocus: true });
	}

	function jumpToPage() {
		const p = parseInt(jumpInput);
		if (!isNaN(p)) goToPage(p);
		jumpInput = '';
	}

	async function sendCommand(cmd: string) {
		await fetch('/api/control', {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: JSON.stringify({ command: cmd })
		});
	}

	async function toggleScan() {
		await sendCommand(is_running ? 'stop' : 'start');
		is_running = !is_running;
		setTimeout(async () => {
			const r = await fetch('/api/status');
			if (r.ok) {
				const s = await r.json();
				is_running = s.is_running;
				scan_rate = s.scan_rate;
				servers_scanned = s.servers_scanned;
				discovered = s.discovered;
				hosts_found = s.hosts_found ?? 0;
				rate_input = String(s.scan_rate);
			}
		}, 500);
	}

	async function setRate() {
		const v = parseInt(rate_input);
		if (v > 0 && v <= 1_000_000) {
			await sendCommand('rate:' + v);
			scan_rate = v;
		}
	}

	async function deleteServer(ip: string) {
		await fetch(`/api/servers/${ip}`, { method: 'DELETE' });
		goToPage(currentPage);
	}

	async function rescanServer(ip: string) {
		await fetch('/api/rescan', {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: JSON.stringify({ ip })
		});
	}

	async function clearAll() {
		if (!confirm('Delete ALL servers?')) return;
		await fetch('/api/servers/clear', { method: 'POST' });
		goToPage(1);
	}

	onMount(() => {
		const iv = setInterval(async () => {
			try {
				const r = await fetch('/api/status');
				if (r.ok) {
					const s = await r.json();
					is_running = s.is_running;
					servers_scanned = s.servers_scanned;
					discovered = s.discovered;
					hosts_found = s.hosts_found ?? 0;
				}
			} catch {}
		}, 3000);
		return () => clearInterval(iv);
	});

	function fmtMotd(m: string | null): string {
		if (!m) return '-';
		return m.replace(/[§&][0-9a-fk-or]/gi, '').replace(/<[^>]+>/g, '').slice(0, 80);
	}
</script>

<svelte:head><title>MC Scanner</title></svelte:head>

<div class="container">
	<h1>🌍 MC Server Scanner</h1>

	<!-- Scanner Controls -->
	<div class="controls">
		<div class="control-group">
			<button class="btn-toggle" class:btn-stop={is_running} class:btn-start={!is_running} onclick={toggleScan}>
				{is_running ? '⏹ Stop' : '▶ Start'}
			</button>
			<div class="rate-group">
				<input type="number" bind:value={rate_input} min="100" max="1000000" step="1000"
					onkeydown={e => e.key === 'Enter' && setRate()} />
				<button class="btn-blue" onclick={setRate}>Rate</button>
			</div>
		</div>
		<div class="stats">
			<span class="stat">
				<span class="dot" class:dot-green={is_running} class:dot-red={!is_running}></span>
				{is_running ? 'Scanning' : 'Idle'}
			</span>
			<span class="stat"><b>{scan_rate.toLocaleString()}</b> pkts/s</span>
			<span class="stat"><b>{servers_scanned.toLocaleString()}</b> probed</span>
			<span class="stat"><b>{discovered.toLocaleString()}</b> found</span>
			<span class="stat"><b>{hosts_found.toLocaleString()}</b> hits</span>
			<span class="stat"><b>{total.toLocaleString()}</b> in DB</span>
		</div>
	</div>

	<!-- Search & Actions -->
	<div class="toolbar">
		<input type="text" placeholder="Search IP, version, or MOTD..." bind:value={searchInput}
			onkeydown={e => e.key === 'Enter' && handleSearch()} />
		<button class="btn-blue" onclick={handleSearch}>Search</button>
	</div>
	<div class="toolbar filters">
		<input type="number" placeholder="Last seen ≤ min" bind:value={withinInput} min="1"
			onkeydown={e => e.key === 'Enter' && handleSearch()} title="Only servers scanned within this many minutes" />
		<input type="text" placeholder="Version contains" bind:value={versionInput}
			onkeydown={e => e.key === 'Enter' && handleSearch()} />
		<input type="number" placeholder="Players ≥" bind:value={pminInput} min="0"
			onkeydown={e => e.key === 'Enter' && handleSearch()} />
		<input type="number" placeholder="Players ≤" bind:value={pmaxInput} min="0"
			onkeydown={e => e.key === 'Enter' && handleSearch()} />
		<button class="btn-blue" onclick={handleSearch}>Apply</button>
		<button class="btn-danger" onclick={clearFilters}>✕ Clear</button>
		<button class="btn-blue" onclick={copyServers} title="Copy current page of servers to clipboard">
			{copied ? '✓ Copied!' : '📋 Copy'}
		</button>
		<button class="btn-danger" onclick={clearAll}>🗑 Clear All</button>
		<a href="/stats" class="btn-blue thin">📊 Stats</a>
		<a href="/players" class="btn-blue thin">🎮 Players</a>
	</div>

	<!-- Server Table -->
	<div class="table-wrap">
		<table>
			<thead>
				<tr>
					<th onclick={() => sortBy('ip')}>Server{sortArrow('ip')}</th>
					<th onclick={() => sortBy('port')}>Port{sortArrow('port')}</th>
					<th onclick={() => sortBy('version_name')}>Version{sortArrow('version_name')}</th>
					<th onclick={() => sortBy('protocol')}>Protocol{sortArrow('protocol')}</th>
					<th onclick={() => sortBy('players_online')}>Players{sortArrow('players_online')}</th>
					<th onclick={() => sortBy('latency_ms')}>Latency{sortArrow('latency_ms')}</th>
					<th onclick={() => sortBy('first_seen')}>First Seen{sortArrow('first_seen')}</th>
					<th onclick={() => sortBy('last_seen')}>Last Seen{sortArrow('last_seen')}</th>
					<th>Actions</th>
				</tr>
			</thead>
			<tbody>
				{#each servers as s}
					<tr>
						<td>
							<a href="/server/{s.ip}" class="server-link">
								{#if s.icon}
									<img src={s.icon} alt="" class="server-icon" />
								{/if}
								<span class="mono">{s.ip}</span>
							</a>
							{#if s.motd}
								<div class="motd-line">{fmtMotd(s.motd)}</div>
							{/if}
						</td>
						<td class="center">{s.port ?? 25565}</td>
						<td>{s.version_name || '-'}</td>
						<td class="center">{s.protocol ?? '-'}</td>
						<td class="center">{s.players_online ?? '?'}/{s.players_max ?? '?'}</td>
						<td class="right">{s.latency_ms ? `${s.latency_ms.toFixed(0)}ms` : '-'}</td>
						<td class="right small muted">{new Date(s.first_seen).toLocaleString()}</td>
						<td class="right small muted">{new Date(s.last_seen).toLocaleString()}</td>
						<td class="actions">
							<button class="btn-sm btn-blue" onclick={() => rescanServer(s.ip)} title="Rescan">↻</button>
							<button class="btn-sm btn-danger" onclick={() => deleteServer(s.ip)} title="Delete">✕</button>
						</td>
					</tr>
				{/each}
				{#if servers.length === 0}
					<tr><td colspan="9" class="empty">No servers found.</td></tr>
				{/if}
			</tbody>
		</table>
	</div>

	<!-- Pagination -->
	{#if totalPages > 1}
		<div class="pagination">
			<button class="page-link" onclick={() => goToPage(1)} disabled={currentPage <= 1}>««</button>
			<button class="page-link" onclick={() => goToPage(currentPage - 1)} disabled={currentPage <= 1}>«</button>

			<span class="page-info">
				Page
				<input type="number" class="page-jump" bind:value={jumpInput}
					onkeydown={e => e.key === 'Enter' && jumpToPage()}
					placeholder="{currentPage}" min="1" max={totalPages} />
				of {totalPages}
				<span class="page-total">({total} servers)</span>
			</span>

			<button class="page-link" onclick={() => goToPage(currentPage + 1)} disabled={currentPage >= totalPages}>»</button>
			<button class="page-link" onclick={() => goToPage(totalPages)} disabled={currentPage >= totalPages}>»»</button>
		</div>
	{/if}
</div>

<style>
	.mono { font-family:'SF Mono','Fira Code','Cascadia Code',monospace; }
	.container { max-width:1400px; margin:0 auto; padding:20px; height:100vh; overflow-y:auto; }
	h1 { font-size:24px; margin-bottom:12px; }

	.controls {
		display:flex; align-items:center; gap:16px; flex-wrap:wrap;
		padding:12px 16px; background:#161b22; border:1px solid #30363d;
		border-radius:8px; margin-bottom:16px;
	}
	.control-group { display:flex; gap:8px; align-items:center; }
	.rate-group { display:flex; gap:4px; align-items:center; }
	.rate-group input { width:100px; padding:5px 8px; border:1px solid #30363d; border-radius:4px; background:#0d1117; color:#c9d1d9; font-size:13px; }
	.stats { display:flex; gap:16px; flex-wrap:wrap; font-size:13px; }
	.stat { display:flex; align-items:center; gap:4px; }
	.dot { width:8px; height:8px; border-radius:50%; }
	.dot-green { background:#2ecc71; }
	.dot-red { background:#e74c3c; }

	.btn-blue { padding:5px 12px; background:#238636; color:#fff; border:none; border-radius:4px; cursor:pointer; font-size:13px; }
	.btn-blue:hover { background:#2ea043; }
	.btn-danger { padding:5px 12px; background:#da3633; color:#fff; border:none; border-radius:4px; cursor:pointer; font-size:13px; }
	.btn-danger:hover { background:#f85149; }
	.btn-sm { padding:3px 8px; font-size:13px; border-radius:3px; cursor:pointer; border:none; color:#fff; }
	.btn-sm.btn-blue { background:#1f6feb; }
	.btn-sm.btn-blue:hover { background:#388bfd; }
	.btn-sm.btn-danger { background:#da3633; }
	.btn-sm.btn-danger:hover { background:#f85149; }
	.btn-sm:disabled { opacity:0.4; cursor:default; }

	.btn-toggle { padding:6px 20px; border:none; border-radius:4px; cursor:pointer; font-weight:600; font-size:13px; color:#fff; }
	.btn-stop { background:#da3633; }
	.btn-stop:hover { background:#f85149; }
	.btn-start { background:#238636; }
	.btn-start:hover { background:#2ea043; }

	.toolbar { display:flex; gap:8px; margin-bottom:12px; flex-wrap:wrap; align-items:center; }
	.toolbar input { flex:1; min-width:200px; padding:8px 12px; border:1px solid #30363d; border-radius:6px; background:#0d1117; color:#c9d1d9; font-size:14px; }
	.toolbar.filters { margin-top:-4px; }
	.toolbar.filters input { flex:0 1 150px; min-width:120px; padding:6px 10px; font-size:13px; }

	.table-wrap { overflow-x:auto; overflow-y:hidden; border:1px solid #30363d; border-radius:8px; }
	table { width:100%; border-collapse:collapse; font-size:13px; }
	thead th { padding:8px 10px; text-align:left; cursor:pointer; white-space:nowrap; background:#161b22; border-bottom:1px solid #30363d; font-weight:600; user-select:none; }
	thead th:hover { color:#58a6ff; }
	tbody td { padding:8px 10px; border-top:1px solid #21262d; vertical-align:middle; }
	tbody tr:hover { background:#1c2333; }
	.center { text-align:center; }
	.right { text-align:right; }
	.small { font-size:12px; }
	.muted { color:#8b949e; }
	.empty { padding:40px; text-align:center; color:#8b949e; }
	.server-link { display:flex; align-items:center; gap:6px; }
	.server-icon { width:24px; height:24px; border-radius:3px; image-rendering:pixelated; flex-shrink:0; }
	.motd-line { font-size:11px; color:#8b949e; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; max-width:300px; }
	.actions { white-space:nowrap; display:flex; gap:4px; justify-content:center; }
	.actions .btn-sm { width:26px; height:26px; display:inline-flex; align-items:center; justify-content:center; }

	.pagination { display:flex; justify-content:center; gap:6px; margin-top:12px; flex-wrap:wrap; align-items:center; }
	.page-link { padding:5px 10px; border:1px solid #30363d; border-radius:4px; color:#c9d1d9; font-size:13px; background:transparent; cursor:pointer; }
	.page-link:hover { background:#21262d; }
	.page-link:disabled { opacity:0.3; cursor:default; }
	.page-link:disabled:hover { background:transparent; }
	.page-info { padding:5px 10px; color:#8b949e; font-size:13px; display:flex; align-items:center; gap:4px; }
	.page-jump {
		width:50px; padding:3px 6px; border:1px solid #30363d; border-radius:4px;
		background:#0d1117; color:#c9d1d9; font-size:13px; text-align:center;
	}
	.page-jump::-webkit-outer-spin-button,
	.page-jump::-webkit-inner-spin-button { -webkit-appearance:none; margin:0; }
	.page-jump[type=number] { -moz-appearance:textfield; }
	.page-jump:focus { border-color:#58a6ff; outline:none; }
	.page-total { color:#8b949e; }
</style>
