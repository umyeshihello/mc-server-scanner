<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/stores';

	let data = $state<any>(null);
	let loading = $state(true);
	let error = $state('');

	const uuid = () => $page.params.uuid;

	onMount(async () => {
		try {
			const r = await fetch('/api/players/' + uuid());
			if (r.ok) data = await r.json();
			else error = 'Player not found';
		} catch { error = 'Network error'; }
		loading = false;
	});
</script>

<svelte:head><title>{data?.player_name ?? 'Player'} | MC Scanner</title></svelte:head>

<div class="container">
	<a href="/players" class="back-link">← Player search</a>

	{#if loading}
		<p class="muted">Loading...</p>
	{:else if error}
		<div class="not-found">
			<h2>{error}</h2>
			<p>No data for UUID <code>{uuid()}</code>.</p>
		</div>
	{:else}
		<div class="player-header">
			<img src="https://api.mineatar.io/face/{data.player_uuid}" alt="" class="avatar" />
			<div class="header-info">
				<h1>{data.player_name}</h1>
				<div class="uuid mono">{data.player_uuid}</div>
				<div class="links">
					<a href="https://namemc.com/profile/{data.player_uuid}" target="_blank" class="ext-link">NameMC</a>
				</div>
			</div>
		</div>

		<h2 class="section-title">Seen on {data.servers.length} server{data.servers.length !== 1 ? 's' : ''}</h2>

		<div class="server-list">
			{#each data.servers as s}
				<a href="/server/{s.ip}" class="server-card">
					<div class="server-info">
						<div class="ip mono">{s.ip}<span class="port">:{s.port}</span></div>
						<div class="version">{s.version_name ?? 'Unknown version'}</div>
					</div>
					<div class="server-meta">
						<div class="seen-label">last seen</div>
						<div class="seen-time">{new Date(s.last_seen).toLocaleString()}</div>
					</div>
				</a>
			{/each}
		</div>
	{/if}
</div>

<style>
	.container { max-width:700px; margin:0 auto; padding:20px; }
	.back-link { color:#58a6ff; text-decoration:none; font-size:14px; display:inline-block; margin-bottom:16px; }
	.back-link:hover { text-decoration:underline; }
	.mono { font-family:'SF Mono','Fira Code','Cascadia Code',monospace; }
	.muted { color:#8b949e; }
	.not-found { text-align:center; padding:60px 20px; }
	.not-found h2 { margin-bottom:8px; }
	.not-found code { font-family:monospace; background:#21262d; padding:2px 6px; border-radius:3px; }

	.player-header {
		display:flex; align-items:center; gap:16px; margin-bottom:32px;
		padding:20px; background:#161b22; border:1px solid #30363d; border-radius:12px;
	}
	.avatar { width:64px; height:64px; border-radius:10px; image-rendering:pixelated; }
	.header-info { flex:1; }
	.header-info h1 { font-size:22px; }
	.uuid { font-size:13px; color:#8b949e; margin-top:2px; }
	.links { margin-top:6px; display:flex; gap:8px; }
	.ext-link { font-size:12px; padding:3px 10px; background:#0d1117; border:1px solid #21262d; border-radius:4px; color:#58a6ff; text-decoration:none; }
	.ext-link:hover { border-color:#58a6ff; }

	.section-title { font-size:16px; font-weight:600; margin-bottom:16px; }
	.server-list { display:flex; flex-direction:column; gap:8px; }
	.server-card {
		display:flex; justify-content:space-between; align-items:center;
		padding:14px 16px; background:#0d1117; border:1px solid #21262d; border-radius:8px;
		text-decoration:none; color:#c9d1d9; transition:border-color .15s;
	}
	.server-card:hover { border-color:#58a6ff; }
	.ip { font-size:15px; font-weight:600; }
	.port { color:#8b949e; font-weight:400; font-size:13px; margin-left:2px; }
	.version { font-size:12px; color:#8b949e; margin-top:2px; }
	.server-meta { text-align:right; }
	.seen-label { font-size:11px; color:#8b949e; }
	.seen-time { font-size:13px; color:#c9d1d9; margin-top:1px; }
</style>
