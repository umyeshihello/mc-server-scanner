<script lang="ts">
	import { onMount } from 'svelte';
	import { fade } from 'svelte/transition';
	import { page } from '$app/stores';
	import { goto, invalidateAll } from '$app/navigation';
	import Pagination from '$lib/components/Pagination.svelte';

	let { data }: { data: import('./$types.js').PageData } = $props();

	// Local copy of the current page's rows — this is what the table renders.
	// It re-syncs whenever the load function returns new data, so optimistic
	// deletes stay gone without fighting the server state.
	let rows = $state(data.servers);
	$effect(() => {
		rows = data.servers;
	});

	// URL is the source of truth for view state
	let currentPage = $derived(Number($page.url.searchParams.get('page') || '1'));
	let currentSort = $derived($page.url.searchParams.get('sort') || 'last_seen');
	let currentDir = $derived($page.url.searchParams.get('dir') || 'desc');
	let statusFilter = $derived($page.url.searchParams.get('status') || '');

	// Editable inputs, committed to URL on submit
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

	const total = $derived(data.total);
	const totalPages = $derived(data.total_pages);

	// Scanner status (polled)
	let is_running = $state(data.status.is_running);
	let scan_rate = $state(data.status.scan_rate);
	let servers_scanned = $state(data.status.servers_scanned);
	let discovered = $state(data.status.discovered);
	let hosts_found = $state(data.status.hosts_found ?? 0);
	let rate_input = $state(String(scan_rate));

	function urlWith(overrides: Record<string, string | number | null>): string {
		const p = new URLSearchParams($page.url.searchParams);
		for (const [k, v] of Object.entries(overrides)) {
			if (v === null || v === '') p.delete(k);
			else p.set(k, String(v));
		}
		return '?' + p.toString();
	}

	const go = (url: string) => goto(url, { replaceState: true, keepFocus: true });

	function sortBy(col: string) {
		const newDir = currentSort === col && currentDir === 'desc' ? 'asc' : 'desc';
		go(urlWith({ sort: col, dir: newDir, page: 1 }));
	}

	function sortArrow(col: string): string {
		if (currentSort !== col) return '';
		return currentDir === 'asc' ? ' ↑' : ' ↓';
	}

	function applyFilters() {
		go(urlWith({
			q: searchInput || null,
			within: withinInput || null,
			version: versionInput || null,
			pmin: pminInput || null,
			pmax: pmaxInput || null,
			page: 1
		}));
	}

	function clearFilters() {
		searchInput = ''; withinInput = ''; versionInput = ''; pminInput = ''; pmaxInput = '';
		go(urlWith({ q: null, within: null, version: null, pmin: null, pmax: null, status: null, page: 1 }));
	}

	function setStatus(v: string) {
		go(urlWith({ status: v || null, page: 1 }));
	}

	function goToPage(p: number) {
		go(urlWith({ page: p }));
	}

	let copied = $state(false);
	async function copyServers() {
		const lines = rows.map((s: any) => `${s.ip}:${s.port ?? 25565}`);
		try {
			await navigator.clipboard.writeText(lines.join('\n'));
			copied = true;
			setTimeout(() => copied = false, 1500);
		} catch {}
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
		if (!rows.some((r) => r.ip === ip)) return;
		rows = rows.filter((r) => r.ip !== ip); // optimistic remove → fade-out
		try {
			const r = await fetch(`/api/servers/${ip}`, { method: 'DELETE' });
			if (!r.ok) throw new Error('delete failed');
			await invalidateAll(); // refresh totals + stay in sync with server
		} catch {
			rows = data.servers; // restore the real list on failure
		}
	}

	async function rescanServer(ip: string) {
		await fetch('/api/rescan', {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: JSON.stringify({ ip })
		});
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

	const columns = [
		{ key: 'ip', label: 'Server' },
		{ key: 'port', label: 'Port' },
		{ key: 'version_name', label: 'Version' },
		{ key: 'protocol', label: 'Protocol' },
		{ key: 'players_online', label: 'Players' },
		{ key: 'latency_ms', label: 'Latency' },
		{ key: 'first_seen', label: 'First Seen' },
		{ key: 'last_seen', label: 'Last Seen' }
	];
</script>

<svelte:head><title>Servers | MC Scanner</title></svelte:head>

<div class="container">

	<!-- Scan controls -->
	<section class="card control-bar">
		<div class="control-group">
			<button class="btn" class:btn-solid={!is_running} class:btn-danger-solid={is_running} onclick={toggleScan}>
				<span class="material-symbols-outlined">{is_running ? 'stop' : 'play_arrow'}</span>
				{is_running ? 'Stop' : 'Start'}
			</button>
			<div class="rate-group">
				<input type="number" bind:value={rate_input} min="100" max="1000000" step="1000"
					onkeydown={(e) => e.key === 'Enter' && setRate()} />
				<button class="btn btn-outline" onclick={setRate}>Set rate</button>
			</div>
		</div>
		<div class="status-chips">
			<span class="chip"><span class="dot" class:on={is_running}></span>{is_running ? 'Scanning' : 'Idle'}</span>
			<span class="chip" title="Configured packet rate"><b>{scan_rate.toLocaleString()}</b> pkts/s</span>
			<span class="chip" title="IPs that received a Minecraft protocol probe"><b>{servers_scanned.toLocaleString()}</b> probed</span>
			<span class="chip" title="IPs that responded to the handshake"><b>{discovered.toLocaleString()}</b> found</span>
			<span class="chip" title="IPs that sent a SYN-ACK (port open)"><b>{hosts_found.toLocaleString()}</b> hits</span>
			<span class="chip" title="Total in database"><b>{total.toLocaleString()}</b> in DB</span>
		</div>
	</section>

	<!-- Filters -->
	<section class="card filter-bar">
		<div class="filter-row">
			<input type="text" placeholder="Search IP, version, or MOTD…" bind:value={searchInput}
				onkeydown={(e) => e.key === 'Enter' && applyFilters()} />
			<button class="btn btn-solid" onclick={applyFilters}>Search</button>
		</div>
		<div class="filter-row">
			<div class="field">
				<label for="f-within">Last seen ≤</label>
				<input id="f-within" type="number" placeholder="min" bind:value={withinInput} min="1"
					onkeydown={(e) => e.key === 'Enter' && applyFilters()} />
			</div>
			<div class="field">
				<label for="f-version">Version</label>
				<input id="f-version" type="text" placeholder="contains…" bind:value={versionInput}
					onkeydown={(e) => e.key === 'Enter' && applyFilters()} />
			</div>
			<div class="field">
				<label for="f-pmin">Players ≥</label>
				<input id="f-pmin" type="number" placeholder="min" bind:value={pminInput} min="0"
					onkeydown={(e) => e.key === 'Enter' && applyFilters()} />
			</div>
			<div class="field">
				<label for="f-pmax">Players ≤</label>
				<input id="f-pmax" type="number" placeholder="max" bind:value={pmaxInput} min="0"
					onkeydown={(e) => e.key === 'Enter' && applyFilters()} />
			</div>
			<div class="field">
				<label>Status</label>
				<div class="segmented" title="Filter by alive/dead">
					<button class:active={!statusFilter} onclick={() => setStatus('')} title="Alive or dead">
						<span class="material-symbols-outlined">square</span>
					</button>
					<button class:active={statusFilter === 'alive'} onclick={() => setStatus('alive')} title="Alive only">
						<span class="material-symbols-outlined">check</span>
					</button>
					<button class:active={statusFilter === 'dead'} onclick={() => setStatus('dead')} title="Dead only">
						<span class="material-symbols-outlined">close</span>
					</button>
				</div>
			</div>
			<button class="btn btn-outline" onclick={applyFilters}>Apply</button>
			<button class="btn btn-ghost" onclick={clearFilters} title="Clear all filters">
				<span class="material-symbols-outlined">filter_alt_off</span>
			</button>
		</div>
		<div class="filter-row actions">
			<button class="btn btn-outline" onclick={copyServers} title="Copy this page's servers">
				<span class="material-symbols-outlined">{copied ? 'check' : 'content_copy'}</span>
				{copied ? 'Copied' : 'Copy page'}
			</button>
		</div>
	</section>

	<!-- Server table -->
	<section class="card table-card">
		<div class="table-wrap">
			<table>
				<thead>
					<tr>
						{#each columns as c}
							<th onclick={() => sortBy(c.key)}>
								{c.label}{sortArrow(c.key)}
							</th>
						{/each}
						<th class="actions-col">Actions</th>
					</tr>
				</thead>
				<tbody>
					{#each rows as s (s.ip)}
						<tr transition:fade={{ duration: 220 }} class:dead-row={s.dead}>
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
							<td>{s.version_name || '—'}</td>
							<td class="center">{s.protocol ?? '—'}</td>
							<td class="center">{s.players_online ?? '?'}/{s.players_max ?? '?'}</td>
							<td class="right">{s.latency_ms ? `${s.latency_ms.toFixed(0)}ms` : '—'}</td>
							<td class="right muted small">{new Date(s.first_seen).toLocaleString()}</td>
							<td class="right muted small">{new Date(s.last_seen).toLocaleString()}</td>
							<td class="actions">
								<button class="icon-btn" onclick={() => rescanServer(s.ip)} title="Rescan">
									<span class="material-symbols-outlined">refresh</span>
								</button>
								<button class="icon-btn danger" onclick={() => deleteServer(s.ip)} title="Delete">
									<span class="material-symbols-outlined">delete</span>
								</button>
							</td>
						</tr>
					{/each}
					{#if rows.length === 0}
						<tr><td colspan={columns.length + 1} class="empty">No servers match.</td></tr>
					{/if}
				</tbody>
			</table>
		</div>
	</section>

	<Pagination page={currentPage} {totalPages} {total} go={goToPage} />
</div>

<style>
	.container { max-width:1400px; margin:0 auto; padding:24px; display:flex; flex-direction:column; gap:16px; }

	.card {
		background:#101010; border:1px solid #2a2a2a; border-radius:10px;
		padding:16px; display:flex; flex-direction:column; gap:12px;
	}

	/* Buttons */
	.btn {
		display:inline-flex; align-items:center; gap:6px;
		padding:8px 16px; border-radius:8px; border:1px solid transparent;
		font-size:13.5px; font-weight:500; cursor:pointer;
		transition:background .12s, color .12s, border-color .12s; white-space:nowrap;
	}
	.btn .material-symbols-outlined { font-size:18px; }
	.btn-solid { background:#fff; color:#0a0a0a; }
	.btn-solid:hover { background:#e8e8e8; }
	.btn-danger-solid { background:#0a0a0a; color:#fff; border-color:#555; }
	.btn-danger-solid:hover { background:#1c1c1c; }
	.btn-outline { background:transparent; border-color:#3a3a3a; color:#d4d4d4; }
	.btn-outline:hover { border-color:#888; background:#161616; }
	.btn-ghost { background:transparent; border-color:transparent; color:#9a9a9a; }
	.btn-ghost:hover { background:#1c1c1c; color:#fff; }

	.control-bar { flex-direction:row; justify-content:space-between; align-items:center; flex-wrap:wrap; }
	.control-group { display:flex; gap:12px; align-items:center; }
	.rate-group { display:flex; gap:6px; align-items:center; }
	.rate-group input {
		width:110px; padding:7px 10px; background:#0a0a0a; border:1px solid #2a2a2a;
		border-radius:8px; color:#f5f5f5; font-size:13.5px;
	}
	.rate-group input:focus { border-color:#888; outline:none; }

	.status-chips { display:flex; gap:8px; flex-wrap:wrap; }
	.chip {
		display:inline-flex; align-items:center; gap:6px;
		padding:5px 11px; background:#161616; border:1px solid #2a2a2a; border-radius:999px;
		font-size:12.5px; color:#9a9a9a;
	}
	.chip b { color:#f5f5f5; font-weight:600; }
	.dot { width:7px; height:7px; border-radius:50%; background:#555; }
	.dot.on { background:#fff; box-shadow:0 0 6px rgba(255,255,255,0.6); }

	.filter-bar { gap:10px; }
	.filter-row { display:flex; gap:10px; align-items:center; flex-wrap:wrap; }
	.filter-row input[type="text"] { flex:1; min-width:220px; }
	.filter-row input, .field input {
		padding:8px 12px; background:#0a0a0a; border:1px solid #2a2a2a;
		border-radius:8px; color:#f5f5f5; font-size:13.5px;
	}
	.filter-row input:focus, .field input:focus { border-color:#888; outline:none; }
	.field { display:flex; align-items:center; gap:8px; }
	.field label { font-size:12.5px; color:#9a9a9a; white-space:nowrap; }
	.field input { width:90px; }
	.segmented { display:flex; border:1px solid #2a2a2a; border-radius:8px; overflow:hidden; }
	.segmented button {
		display:flex; align-items:center; justify-content:center;
		width:32px; height:30px; background:transparent; border:none; color:#9a9a9a;
		cursor:pointer; transition:background .12s, color .12s;
	}
	.segmented button + button { border-left:1px solid #2a2a2a; }
	.segmented button:hover { background:#1c1c1c; color:#fff; }
	.segmented button.active { background:#fff; color:#0a0a0a; }
	.segmented button .material-symbols-outlined { font-size:15px; }
	.actions { justify-content:flex-end; }

	.table-card { padding:0; overflow:hidden; }
	.table-wrap { overflow-x:auto; }
	table { width:100%; border-collapse:collapse; font-size:13px; }
	thead th {
		padding:11px 12px; text-align:left; cursor:pointer; white-space:nowrap;
		background:#161616; border-bottom:1px solid #2a2a2a;
		font-weight:500; font-size:11.5px; text-transform:uppercase; letter-spacing:0.5px;
		color:#9a9a9a; user-select:none; transition:color .12s;
	}
	thead th:hover { color:#fff; }
	tbody td { padding:10px 12px; border-bottom:1px solid #1c1c1c; vertical-align:middle; }
	tbody tr:last-child td { border-bottom:none; }
	tbody tr:hover { background:#151515; }
	tr.dead-row { background:#250000; }
	tr.dead-row:hover { background:#2e0505; }
	tr.dead-row .mono { color:#e8b0b0; }
	.center { text-align:center; }
	.right { text-align:right; }
	.small { font-size:11.5px; }
	.muted { color:#7a7a7a; }
	.mono { font-family:'SF Mono','Fira Code','Cascadia Code',monospace; font-size:12.5px; }
	.empty { padding:48px; text-align:center; color:#7a7a7a; }
	.server-link { display:flex; align-items:center; gap:8px; }
	.server-icon { width:22px; height:22px; border-radius:4px; image-rendering:pixelated; flex-shrink:0; }
	.motd-line { font-size:11px; color:#7a7a7a; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; max-width:320px; margin-top:2px; }

	.actions { white-space:nowrap; text-align:center; }
	.icon-btn {
		display:inline-flex; align-items:center; justify-content:center;
		width:28px; height:28px; border-radius:6px; border:none;
		background:transparent; color:#9a9a9a; cursor:pointer; transition:background .12s, color .12s;
	}
	.icon-btn:hover { background:#2a2a2a; color:#fff; }
	.icon-btn.danger:hover { color:#f66; }
	.icon-btn .material-symbols-outlined { font-size:16px; }
</style>
