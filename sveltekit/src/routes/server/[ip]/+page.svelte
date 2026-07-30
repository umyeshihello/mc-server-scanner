<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/stores';

	let detail = $state<any>(null);
	let loading = $state(true);
	let fetchError = $state(false);
	let historyPlayers = $state<{scanned_at: string; players: any[]} | null>(null);

	const ip = () => $page.params.ip;

	onMount(async () => {
		try {
			const r = await fetch('/api/servers/' + ip());
			if (r.ok) detail = await r.json();
			else fetchError = true;
		} catch {
			fetchError = true;
		}
		loading = false;
	});

	async function refresh() {
		loading = true;
		try {
			const r = await fetch('/api/servers/' + ip());
			if (r.ok) detail = await r.json();
			else fetchError = true;
		} catch {
			fetchError = true;
		}
		loading = false;
	}

	const ipStore = () => $page.params.ip;

	async function showHistoryPlayers(scanned_at: string) {
		const r = await fetch(`/api/servers/${ipStore()}/history/${encodeURIComponent(scanned_at)}/players`);
		if (r.ok) historyPlayers = await r.json();
		else historyPlayers = { scanned_at, players: [] };
	}

	async function copyIp() {
		await navigator.clipboard.writeText(ipStore());
	}

	function fmtMotd(m: string | null): string {
		if (!m) return '-';
		return m.replace(/[§&][0-9a-fk-or]/gi, '');
	}

	async function rescan() {
		await fetch('/api/rescan', {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: JSON.stringify({ ip: ipStore() })
		});
		setTimeout(refresh, 3000);
	}

	async function del() {
		if (!confirm('Delete this server?')) return;
		await fetch('/api/servers/' + ipStore(), { method: 'DELETE' });
		window.location.href = '/';
	}
</script>

<svelte:head><title>Server {ip()} | MC Scanner</title></svelte:head>

<div class="container">
	<a href="/" class="back-link">← Back to scan</a>

	{#if loading}
		<div class="not-found">
			<p class="muted">Loading...</p>
		</div>
	{:else if detail}
		{@const s = detail.server}
		{@const history = detail.history ?? []}
		{@const players = detail.players ?? []}

		<div class="server-header">
			<div class="ip-section">
				{#if s.icon}
					<img src={s.icon} alt="" class="server-icon-large" />
				{/if}
				<div>
					<h1 class="mono"><button class="link-btn ip-copy" onclick={copyIp} title="Click to copy">{s.ip}</button><span class="port">:{s.port ?? 25565}</span></h1>
					<p class="subtitle">{s.version_name || 'Unknown version'}</p>
					<div class="external-links">
						<a href="https://ipinfo.io/{s.ip}" target="_blank" class="ext-link">ipinfo.io</a>
						<a href="https://shodan.io/host/{s.ip}" target="_blank" class="ext-link">Shodan</a>
					</div>
				</div>
			</div>
			<div class="header-actions">
				<button class="btn-blue" onclick={rescan}>↻ Refresh</button>
				<button class="btn-danger" onclick={del}>✕ Delete</button>
			</div>
		</div>

		<div class="info-grid">
			<div class="info-card">
				<div class="card-label">Players</div>
				<div class="card-value">{s.players_online ?? '?'} / {s.players_max ?? '?'}</div>
			</div>
			<div class="info-card">
				<div class="card-label">Latency</div>
				<div class="card-value">{s.latency_ms ? `${s.latency_ms.toFixed(0)}ms` : '-'}</div>
			</div>
			<div class="info-card">
				<div class="card-label">Protocol</div>
				<div class="card-value">{s.protocol ?? '-'}</div>
			</div>
			<div class="info-card">
				<div class="card-label">First Seen</div>
				<div class="card-value small">{new Date(s.first_seen).toLocaleString()}</div>
			</div>
			<div class="info-card">
				<div class="card-label">Last Seen</div>
				<div class="card-value small">{new Date(s.last_seen).toLocaleString()}</div>
			</div>
		</div>

		{#if s.motd}
			<div class="motd-box">
				<div class="section-label">MOTD</div>
				<div class="motd-text">{fmtMotd(s.motd)}</div>
			</div>
		{/if}

		{#if players.length > 0}
			<div class="section">
				<div class="section-label">Online Players ({players.length} sample{players.length !== 1 ? 's' : ''})</div>
				<div class="players-grid">
					{#each players as p}
						<a href="https://namemc.com/profile/{p.player_uuid}" target="_blank" class="player-badge">
							<img src="https://api.mineatar.io/face/{p.player_uuid}" alt="" class="player-avatar" />
							{p.player_name}
						</a>
					{/each}
				</div>
			</div>
		{/if}

		{#if history.length > 0}
			<div class="section">
				<div class="section-label">Scan History ({history.length} scans)</div>
				<div class="table-wrap">
					<table>
						<thead>
							<tr>
								<th>Time</th>
								<th>Version</th>
								<th>Players</th>
								<th>Latency</th>
								<th>MOTD (preview)</th>
							</tr>
						</thead>
						<tbody>
							{#each history as h}
								<tr>
									<td class="small">{new Date(h.scanned_at).toLocaleString()}</td>
									<td>{h.version_name || '-'}</td>
									<td class="center"><button class="link-btn" onclick={() => showHistoryPlayers(h.scanned_at)}>{h.players_online ?? '?'}/{h.players_max ?? '?'}</button></td>
									<td class="right">{h.latency_ms ? `${h.latency_ms.toFixed(0)}ms` : '-'}</td>
									<td class="small muted">{fmtMotd(h.motd).slice(0, 60)}</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			</div>
		{/if}

		{#if historyPlayers}
			<div class="history-players-popup">
				<div class="section-label">
					Players at {new Date(historyPlayers.scanned_at).toLocaleString()}
					<button class="link-btn" onclick={() => historyPlayers = null}>✕</button>
				</div>
				<div class="players-grid">
					{#each historyPlayers.players as p}
						<a href="https://namemc.com/profile/{p.player_uuid}" target="_blank" class="player-badge">
							<img src="https://api.mineatar.io/face/{p.player_uuid}" alt="" class="player-avatar" />
							{p.player_name}
						</a>
					{:else}
						<span class="muted">No players online at that time.</span>
					{/each}
				</div>
			</div>
		{/if}
	{:else}
		<div class="not-found">
			<h2>Server not found</h2>
			<p>No data for IP <code>{ip()}</code> in the database.</p>
			<button class="btn-blue" onclick={rescan}>↻ Try scanning it</button>
		</div>
	{/if}
</div>

<style>
	:global(*) { box-sizing:border-box; margin:0; padding:0; }
	:global(body) { font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',system-ui,sans-serif; background:#0d1117; color:#c9d1d9; }
	:global(html), :global(body) { overflow:hidden; }
	a { color:#58a6ff; text-decoration:none; }
	a:hover { text-decoration:underline; }

	.container { max-width:1000px; margin:0 auto; padding:20px; height:100vh; overflow-y:auto; }
	.back-link { display:inline-block; margin-bottom:16px; font-size:14px; color:#8b949e; }
	.back-link:hover { color:#58a6ff; }
	.mono { font-family:'SF Mono','Fira Code','Cascadia Code',monospace; }
	.small { font-size:12px !important; }

	.server-header {
		display:flex; justify-content:space-between; align-items:center;
		padding:16px; background:#161b22; border:1px solid #30363d;
		border-radius:8px; margin-bottom:16px;
	}
	.ip-section { display:flex; align-items:center; gap:12px; }
	.server-icon-large { width:48px; height:48px; border-radius:6px; image-rendering:pixelated; }
	h1 { font-size:22px; }
	.subtitle { font-size:13px; color:#8b949e; margin-top:2px; }
	.header-actions { display:flex; gap:6px; }

	.btn-blue { padding:6px 14px; background:#238636; color:#fff; border:none; border-radius:4px; cursor:pointer; font-size:13px; }
	.btn-blue:hover { background:#2ea043; }
	.btn-danger { padding:6px 14px; background:#da3633; color:#fff; border:none; border-radius:4px; cursor:pointer; font-size:13px; }
	.btn-danger:hover { background:#f85149; }

	.info-grid { display:grid; grid-template-columns:repeat(auto-fill,minmax(140px,1fr)); gap:8px; margin-bottom:16px; }
	.info-card {
		padding:12px; background:#0d1117; border:1px solid #21262d;
		border-radius:6px; text-align:center;
	}
	.card-label { font-size:11px; color:#8b949e; text-transform:uppercase; margin-bottom:4px; }
	.card-value { font-size:18px; font-weight:600; }

	.motd-box { padding:12px 16px; background:#0d1117; border:1px solid #21262d; border-radius:6px; margin-bottom:16px; }
	.motd-text { font-size:15px; line-height:1.5; }
	.section-label { font-size:13px; font-weight:600; color:#8b949e; margin-bottom:8px; }
	.section { margin-bottom:16px; }

	.players-grid { display:flex; flex-wrap:wrap; gap:6px; }
	.player-badge {
		display:flex; align-items:center; gap:4px;
		padding:4px 10px; background:#0d1117; border:1px solid #21262d;
		border-radius:20px; font-size:12px; color:#c9d1d9;
	}
	.player-badge:hover { border-color:#58a6ff; text-decoration:none; }
	.player-avatar { width:20px; height:20px; border-radius:3px; }

	.table-wrap { overflow-x:auto; border:1px solid #30363d; border-radius:6px; }
	table { width:100%; border-collapse:collapse; font-size:13px; }
	thead th { padding:8px 10px; text-align:left; background:#161b22; border-bottom:1px solid #30363d; font-weight:600; }
	tbody td { padding:8px 10px; border-top:1px solid #21262d; vertical-align:middle; }
	tbody tr:hover { background:#1c2333; }
	.center { text-align:center; }
	.right { text-align:right; }
	.muted { color:#8b949e; }

	.not-found { text-align:center; padding:60px 20px; }
	.not-found h2 { margin-bottom:8px; }
	.not-found code { font-family:monospace; background:#21262d; padding:2px 6px; border-radius:3px; }
	.not-found .btn-blue { margin-top:16px; }
.link-btn { background:none; border:none; color:#58a6ff; cursor:pointer; padding:0; font:inherit; text-decoration:underline; }
.link-btn:hover { color:#79c0ff; }
.history-players-popup { margin-top:12px; padding:12px; background:#0d1117; border:1px solid #30363d; border-radius:6px; }
.history-players-popup .section-label { display:flex; justify-content:space-between; align-items:center; }
.ip-copy { font-size:inherit; font-family:inherit; color:#e6edf3; text-decoration:none; padding:2px 6px; border-radius:4px; }
.ip-copy:hover { background:#21262d; color:#58a6ff; text-decoration:none; }
.ip-copy:active { background:#30363d; }
.port { color:#8b949e; font-weight:400; font-size:14px; }
.external-links { display:flex; gap:8px; margin-top:6px; }
.ext-link { font-size:12px; padding:2px 8px; background:#0d1117; border:1px solid #21262d; border-radius:4px; color:#8b949e; }
.ext-link:hover { border-color:#58a6ff; color:#58a6ff; text-decoration:none; }
</style>
