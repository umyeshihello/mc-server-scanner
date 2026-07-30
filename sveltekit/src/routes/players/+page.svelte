<script lang="ts">
	let query = $state('');
	let results = $state<any[] | null>(null);
	let loading = $state(false);
	let error = $state('');

	async function search() {
		if (!query.trim()) { results = []; return; }
		loading = true;
		error = '';
		try {
			const r = await fetch('/api/players?q=' + encodeURIComponent(query));
			if (r.ok) results = (await r.json()).players;
			else error = 'Search failed';
		} catch { error = 'Network error'; }
		loading = false;
	}
</script>

<svelte:head><title>Player Search | MC Scanner</title></svelte:head>

<div class="container">
	<a href="/" class="back-link">← Back to scan</a>
	<h1>Player Search</h1>

	<div class="search-bar">
		<input
			type="text"
			placeholder="Search by player name or UUID…"
			bind:value={query}
			onkeydown={(e) => e.key === 'Enter' && search()}
		/>
		<button class="btn-blue" onclick={search} disabled={loading}>
			{loading ? 'Searching…' : 'Search'}
		</button>
	</div>

	{#if error}
		<p class="error">{error}</p>
	{/if}

	{#if results !== null}
		{#if results.length === 0}
			<p class="muted">No players found.</p>
		{:else}
			<p class="count">{results.length} player{results.length !== 1 ? 's' : ''} found</p>
			<div class="player-list">
				{#each results as p}
					<a href="/player/{p.player_uuid}" class="player-card">
						<img src="https://api.mineatar.io/face/{p.player_uuid}" alt="" class="avatar" />
						<div class="info">
							<div class="name">{p.player_name}</div>
							<div class="uuid">{p.player_uuid}</div>
						</div>
						<div class="meta">
							<div class="count">{p.server_count} server{p.server_count !== 1 ? 's' : ''}</div>
							<div class="seen">{new Date(p.last_seen).toLocaleString()}</div>
						</div>
					</a>
				{/each}
			</div>
		{/if}
	{/if}
</div>

<style>
	.container { max-width:700px; margin:0 auto; padding:20px; height:100vh; overflow-y:auto; }
	.back-link { color:#58a6ff; text-decoration:none; font-size:14px; display:inline-block; margin-bottom:16px; }
	.back-link:hover { text-decoration:underline; }
	h1 { font-size:20px; font-weight:600; margin-bottom:20px; }
	.search-bar { display:flex; gap:8px; margin-bottom:20px; }
	input {
		flex:1; padding:8px 12px; background:#0d1117; border:1px solid #30363d; border-radius:6px;
		color:#c9d1d9; font-size:14px; outline:none;
	}
	input:focus { border-color:#58a6ff; }
	.btn-blue { padding:8px 16px; background:#238636; color:#fff; border:none; border-radius:6px; cursor:pointer; font-size:14px; white-space:nowrap; }
	.btn-blue:hover { background:#2ea043; }
	.btn-blue:disabled { opacity:0.6; cursor:default; }
	.error { color:#f85149; margin-bottom:12px; }
	.muted { color:#8b949e; }
	.count { font-size:13px; color:#8b949e; margin-bottom:12px; }
	.player-list { display:flex; flex-direction:column; gap:8px; }
	.player-card {
		display:flex; align-items:center; gap:12px; padding:12px; background:#0d1117;
		border:1px solid #21262d; border-radius:8px; text-decoration:none; color:#c9d1d9; transition:border-color .15s;
	}
	.player-card:hover { border-color:#58a6ff; }
	.avatar { width:40px; height:40px; border-radius:6px; image-rendering:pixelated; }
	.info { flex:1; min-width:0; }
	.name { font-size:15px; font-weight:600; }
	.uuid { font-size:12px; color:#8b949e; font-family:monospace; word-break:break-all; }
	.meta { text-align:right; flex-shrink:0; }
	.count { font-size:13px; color:#58a6ff; }
	.seen { font-size:11px; color:#8b949e; margin-top:2px; }
</style>
