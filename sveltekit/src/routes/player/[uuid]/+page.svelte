<script lang="ts">
	import { page } from '$app/stores';
	let { data } = $props();
</script>

<svelte:head><title>{data.player?.player_name ?? 'Player'} | MC Scanner</title></svelte:head>

<div class="container">
	{#if data.error}
		<div class="card not-found">
			<span class="material-symbols-outlined">person_off</span>
			<h2>{data.error}</h2>
			<p class="muted">No data for UUID <code>{$page.params.uuid}</code>.</p>
			<a href="/players" class="btn btn-outline">Back to player search</a>
		</div>
	{:else if data.player}
		{@const p = data.player}

		<div class="card header">
			<img src="https://api.mineatar.io/face/{p.player_uuid}" alt="" class="avatar" />
			<div class="header-info">
				<h1>{p.player_name}</h1>
				<div class="uuid mono">{p.player_uuid}</div>
			</div>
			<a href="https://namemc.com/profile/{p.player_uuid}" target="_blank" class="btn btn-outline">
				<span class="material-symbols-outlined">open_in_new</span>
				NameMC
			</a>
		</div>

		<h2 class="section-title">
			Seen on {p.servers.length} server{p.servers.length !== 1 ? 's' : ''}
		</h2>

		<div class="list">
			{#each p.servers as s}
				<a href="/server/{s.ip}" class="row">
					<div class="row-info">
						<div class="row-name mono">{s.ip}<span class="port">:{s.port}</span></div>
						<div class="row-sub">{s.version_name ?? 'Unknown version'}</div>
					</div>
					<div class="row-meta">
						<div class="row-label">last seen</div>
						<div class="row-time">{new Date(s.last_seen).toLocaleString()}</div>
					</div>
				</a>
			{/each}
		</div>
	{/if}
</div>

<style>
	.container { max-width:720px; margin:0 auto; padding:24px; height:100vh; overflow-y:auto; }
	.card { background:#101010; border:1px solid #2a2a2a; border-radius:10px; padding:20px; }
	.muted { color:#7a7a7a; }
	.mono { font-family:'SF Mono','Fira Code','Cascadia Code',monospace; }

	.header { display:flex; align-items:center; gap:16px; margin-bottom:24px; }
	.avatar { width:64px; height:64px; border-radius:12px; image-rendering:pixelated; flex-shrink:0; }
	.header-info { flex:1; }
	.header-info h1 { font-size:22px; font-weight:700; }
	.uuid { font-size:12.5px; color:#7a7a7a; margin-top:4px; word-break:break-all; }

	.btn {
		display:inline-flex; align-items:center; gap:6px;
		padding:8px 16px; border-radius:8px; font-size:13.5px; font-weight:500; cursor:pointer;
	}
	.btn .material-symbols-outlined { font-size:18px; }
	.btn-outline { background:transparent; border:1px solid #3a3a3a; color:#d4d4d4; }
	.btn-outline:hover { border-color:#888; background:#161616; }

	.section-title { font-size:15px; font-weight:600; margin-bottom:14px; }
	.list { display:flex; flex-direction:column; gap:8px; }
	.row {
		display:flex; justify-content:space-between; align-items:center;
		padding:14px 16px; background:#101010; border:1px solid #2a2a2a; border-radius:10px;
		transition:border-color .12s, background .12s;
	}
	.row:hover { border-color:#666; background:#141414; }
	.row-info { min-width:0; }
	.row-name { font-size:14.5px; font-weight:600; }
	.port { color:#7a7a7a; font-weight:400; font-size:12.5px; margin-left:2px; }
	.row-sub { font-size:12px; color:#7a7a7a; margin-top:3px; }
	.row-meta { text-align:right; flex-shrink:0; }
	.row-label { font-size:10.5px; text-transform:uppercase; letter-spacing:0.6px; color:#7a7a7a; }
	.row-time { font-size:13px; margin-top:2px; }

	.not-found { display:flex; flex-direction:column; align-items:center; gap:10px; text-align:center; padding:60px 20px; }
	.not-found .material-symbols-outlined { font-size:40px; color:#555; }
	.not-found h2 { font-size:18px; }
	.not-found code { font-family:monospace; background:#1c1c1c; padding:2px 8px; border-radius:5px; font-size:12px; }
</style>
