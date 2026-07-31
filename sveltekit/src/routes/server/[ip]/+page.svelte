<script lang="ts">
	import { page } from '$app/stores';
	let { data }: { data: import('./$types.js').PageData } = $props();

	let detail = $state(data.detail);
	let historyPlayers = $state<{scanned_at: string; players: any[]} | null>(null);

	const ip = () => $page.params.ip;

	async function refresh() {
		const r = await fetch('/api/servers/' + ip());
		if (r.ok) detail = await r.json();
	}

	async function showHistoryPlayers(scanned_at: string) {
		const r = await fetch(`/api/servers/${ip()}/history/${encodeURIComponent(scanned_at)}/players`);
		if (r.ok) historyPlayers = await r.json();
		else historyPlayers = { scanned_at, players: [] };
	}

	async function copyIp() {
		await navigator.clipboard.writeText(ip());
	}

	function fmtMotd(m: string | null): string {
		if (!m) return '-';
		return m.replace(/[§&][0-9a-fk-or]/gi, '');
	}

	async function rescan() {
		await fetch('/api/rescan', {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: JSON.stringify({ ip: ip() })
		});
		setTimeout(refresh, 3000);
	}

	async function del() {
		if (!confirm('Delete this server?')) return;
		await fetch('/api/servers/' + ip(), { method: 'DELETE' });
		window.location.href = '/';
	}
</script>

<svelte:head><title>Server {ip()} | MC Scanner</title></svelte:head>

<div class="container">
	<a href="/" class="back-link"><span class="material-symbols-outlined">arrow_back</span> Servers</a>

	{#if detail}
		{@const s = detail.server}
		{@const history = detail.history ?? []}
		{@const players = detail.players ?? []}

		<!-- Header -->
		<div class="card header">
			<div class="header-left">
				{#if s.icon}
					<img src={s.icon} alt="" class="server-icon" />
				{/if}
				<div>
					<h1 class="mono">
						<button class="ip-btn" onclick={copyIp} title="Copy IP">{s.ip}</button>
						<span class="port">:{s.port ?? 25565}</span>
						{#if s.dead}
							<span class="dead-tag" title="Last 3 probes failed">DEAD</span>
						{/if}
					</h1>
					<p class="subtitle">{s.version_name || 'Unknown version'}</p>
					<div class="external-links">
						<a href="https://ipinfo.io/{s.ip}" target="_blank" class="ext-link">ipinfo.io</a>
						<a href="https://shodan.io/host/{s.ip}" target="_blank" class="ext-link">Shodan</a>
					</div>
				</div>
			</div>
			<div class="header-actions">
				<button class="btn btn-outline" onclick={rescan}><span class="material-symbols-outlined">refresh</span> Refresh</button>
				<button class="btn btn-outline danger" onclick={del}><span class="material-symbols-outlined">delete</span> Delete</button>
			</div>
		</div>

		<!-- Info cards -->
		<div class="info-grid">
			<div class="info-card">
				<div class="card-label">Players</div>
				<div class="card-value">{s.players_online ?? '?'} / {s.players_max ?? '?'}</div>
			</div>
			<div class="info-card">
				<div class="card-label">Latency</div>
				<div class="card-value">{s.latency_ms ? `${s.latency_ms.toFixed(0)}ms` : '—'}</div>
			</div>
			<div class="info-card">
				<div class="card-label">Protocol</div>
				<div class="card-value">{s.protocol ?? '—'}</div>
			</div>
			<div class="info-card">
				<div class="card-label">First seen</div>
				<div class="card-value small">{new Date(s.first_seen).toLocaleString()}</div>
			</div>
			<div class="info-card">
				<div class="card-label">Last seen</div>
				<div class="card-value small">{new Date(s.last_seen).toLocaleString()}</div>
			</div>
		</div>

		<!-- MOTD -->
		{#if s.motd}
			<div class="card motd">
				<div class="section-label">MOTD</div>
				<div class="motd-text">{fmtMotd(s.motd)}</div>
			</div>
		{/if}

		<!-- Online players -->
		{#if players.length > 0}
			<div class="section">
				<div class="section-label">
					Online players ({players.length} sample{players.length !== 1 ? 's' : ''})
				</div>
				<div class="players-grid">
					{#each players as p}
						<a href="/player/{p.player_uuid}" class="player-badge">
							<img src="https://api.mineatar.io/face/{p.player_uuid}" alt="" class="player-avatar" />
							{p.player_name}
						</a>
					{/each}
				</div>
			</div>
		{/if}

		<!-- Scan history -->
		{#if history.length > 0}
			<div class="section">
				<div class="section-label">Scan history ({history.length} scans)</div>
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
								<tr class:failed={!h.success}>
									<td class="small">
										{#if !h.success}<span class="fail-mark">✗</span>{/if}
										{new Date(h.scanned_at).toLocaleString()}
									</td>
									<td>{h.success ? (h.version_name || '—') : 'failed'}</td>
									<td class="center">
										{#if h.success}
											<button class="link-btn" onclick={() => showHistoryPlayers(h.scanned_at)}>
												{h.players_online ?? '?'}/{h.players_max ?? '?'}
											</button>
										{:else}
											—
										{/if}
									</td>
									<td class="right">{h.latency_ms ? `${h.latency_ms.toFixed(0)}ms` : '—'}</td>
									<td class="small muted">{fmtMotd(h.motd).slice(0, 60)}</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			</div>
		{/if}

		<!-- History players popup -->
		{#if historyPlayers}
			<div class="card popup">
				<div class="section-label popup-header">
					Players at {new Date(historyPlayers.scanned_at).toLocaleString()}
					<button class="icon-btn" onclick={() => historyPlayers = null} aria-label="Close">
						<span class="material-symbols-outlined">close</span>
					</button>
				</div>
				<div class="players-grid">
					{#each historyPlayers.players as p}
						<a href="/player/{p.player_uuid}" class="player-badge">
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
		<div class="card not-found">
			<span class="material-symbols-outlined">dns_off</span>
			<h2>Server not found</h2>
			<p class="muted">No data for IP <code>{ip()}</code> in the database.</p>
			<button class="btn btn-outline" onclick={rescan}>Try scanning it</button>
		</div>
	{/if}
</div>

<style>
	.container { max-width:1000px; margin:0 auto; padding:24px; height:100vh; overflow-y:auto; }
	.mono { font-family:'SF Mono','Fira Code','Cascadia Code',monospace; }
	.small { font-size:12px !important; }
	.muted { color:#7a7a7a; }

	.back-link {
		display:inline-flex; align-items:center; gap:4px;
		margin-bottom:16px; font-size:13.5px; color:#9a9a9a; transition:color .12s;
	}
	.back-link:hover { color:#fff; }
	.back-link .material-symbols-outlined { font-size:16px; }

	.card { background:#101010; border:1px solid #2a2a2a; border-radius:10px; padding:16px; margin-bottom:16px; }

	.btn {
		display:inline-flex; align-items:center; gap:6px;
		padding:8px 14px; border-radius:8px; font-size:13px; font-weight:500; cursor:pointer;
	}
	.btn .material-symbols-outlined { font-size:17px; }
	.btn-outline { background:transparent; border:1px solid #3a3a3a; color:#d4d4d4; }
	.btn-outline:hover { border-color:#888; background:#161616; }
	.btn-outline.danger:hover { border-color:#b55; color:#f66; }
	.btn-outline.danger:hover .material-symbols-outlined { color:#f66; }

	.header { display:flex; justify-content:space-between; align-items:center; gap:16px; flex-wrap:wrap; }
	.header-left { display:flex; align-items:center; gap:14px; }
	.server-icon { width:48px; height:48px; border-radius:8px; image-rendering:pixelated; flex-shrink:0; }
	h1 { font-size:20px; }
	.ip-btn {
		background:none; border:none; padding:2px 6px; border-radius:5px;
		font-family:inherit; font-size:inherit; font-weight:700; color:#f5f5f5; cursor:pointer;
	}
	.ip-btn:hover { background:#1c1c1c; }
	.port { color:#7a7a7a; font-weight:400; font-size:14px; }
	.dead-tag {
		display:inline-block; margin-left:10px; padding:2px 10px;
		background:#250000; border:1px solid #5a3030; border-radius:999px;
		color:#e88; font-size:10px; font-weight:700; letter-spacing:1.5px;
		vertical-align:middle; user-select:none;
	}
	.subtitle { font-size:13px; color:#9a9a9a; margin-top:3px; }
	.external-links { display:flex; gap:6px; margin-top:8px; }
	.ext-link {
		font-size:11.5px; padding:3px 10px; background:#0a0a0a; border:1px solid #2a2a2a;
		border-radius:6px; color:#9a9a9a; transition:border-color .12s, color .12s;
	}
	.ext-link:hover { border-color:#888; color:#fff; }
	.header-actions { display:flex; gap:8px; }

	.info-grid { display:grid; grid-template-columns:repeat(auto-fill,minmax(150px,1fr)); gap:10px; margin-bottom:16px; }
	.info-card { background:#101010; border:1px solid #2a2a2a; border-radius:10px; padding:14px; text-align:center; }
	.card-label { font-size:10.5px; text-transform:uppercase; letter-spacing:0.6px; color:#7a7a7a; margin-bottom:6px; }
	.card-value { font-size:17px; font-weight:600; }

	.section-label { font-size:12px; font-weight:600; text-transform:uppercase; letter-spacing:0.6px; color:#9a9a9a; margin-bottom:10px; }
	.section { margin-bottom:16px; }
	.motd-text { font-size:14.5px; line-height:1.6; }

	.players-grid { display:flex; flex-wrap:wrap; gap:8px; }
	.player-badge {
		display:flex; align-items:center; gap:6px;
		padding:5px 12px; background:#0a0a0a; border:1px solid #2a2a2a; border-radius:999px;
		font-size:12.5px; color:#d4d4d4; transition:border-color .12s;
	}
	.player-badge:hover { border-color:#888; }
	.player-avatar { width:20px; height:20px; border-radius:4px; }

	.table-wrap { overflow-x:auto; border:1px solid #2a2a2a; border-radius:10px; }
	table { width:100%; border-collapse:collapse; font-size:13px; }
	thead th { padding:10px 12px; text-align:left; background:#161616; border-bottom:1px solid #2a2a2a; font-size:11px; text-transform:uppercase; letter-spacing:0.5px; color:#9a9a9a; font-weight:500; }
	tbody td { padding:9px 12px; border-top:1px solid #1c1c1c; vertical-align:middle; }
	tbody tr:hover { background:#151515; }
	.center { text-align:center; }
	.right { text-align:right; }
	tr.failed td { color:#8a7a7a; }
	tr.failed .fail-mark { color:#e88; margin-right:4px; font-weight:700; }
	tr.failed .muted { color:#6a5a5a; }

	.link-btn { background:none; border:none; color:#f5f5f5; cursor:pointer; font:inherit; padding:0; text-decoration:underline; text-underline-offset:2px; }
	.link-btn:hover { color:#fff; }

	.popup { border-color:#555; }
	.popup-header { display:flex; justify-content:space-between; align-items:center; }
	.icon-btn {
		display:inline-flex; align-items:center; justify-content:center;
		width:26px; height:26px; border-radius:6px; border:none;
		background:transparent; color:#9a9a9a; cursor:pointer;
	}
	.icon-btn:hover { background:#2a2a2a; color:#fff; }
	.icon-btn .material-symbols-outlined { font-size:16px; }

	.not-found { display:flex; flex-direction:column; align-items:center; gap:10px; text-align:center; padding:60px 20px; }
	.not-found .material-symbols-outlined { font-size:40px; color:#555; }
	.not-found h2 { font-size:18px; }
	.not-found code { font-family:monospace; background:#1c1c1c; padding:2px 8px; border-radius:5px; font-size:12px; }
</style>
