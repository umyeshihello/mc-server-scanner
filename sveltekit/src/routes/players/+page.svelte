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
	<h1 class="page-title">Player search</h1>

	<div class="search-bar">
		<input
			type="text"
			placeholder="Search by player name or UUID…"
			bind:value={query}
			onkeydown={(e) => e.key === 'Enter' && search()}
		/>
		<button class="btn btn-solid" onclick={search} disabled={loading}>
			<span class="material-symbols-outlined">{loading ? 'hourglass_top' : 'search'}</span>
			{loading ? 'Searching…' : 'Search'}
		</button>
	</div>

	{#if error}
		<div class="card error-card"><span class="material-symbols-outlined">error</span> {error}</div>
	{/if}

	{#if results !== null}
		{#if results.length === 0}
			<div class="card empty"><span class="material-symbols-outlined">person_off</span> No players found.</div>
		{:else}
			<p class="count">{results.length} player{results.length !== 1 ? 's' : ''} found</p>
			<div class="list">
				{#each results as p}
					<a href="/player/{p.player_uuid}" class="row">
						<img src="https://api.mineatar.io/face/{p.player_uuid}" alt="" class="avatar" />
						<div class="row-info">
							<div class="row-name">{p.player_name}</div>
							<div class="row-sub mono">{p.player_uuid}</div>
						</div>
						<div class="row-meta">
							<div class="row-count">{p.server_count} server{p.server_count !== 1 ? 's' : ''}</div>
							<div class="row-sub">{new Date(p.last_seen).toLocaleString()}</div>
						</div>
					</a>
				{/each}
			</div>
		{/if}
	{/if}
</div>

<style>
	.container { max-width:720px; margin:0 auto; padding:24px; height:100vh; overflow-y:auto; }
	.page-title { font-size:18px; font-weight:600; margin-bottom:20px; }

	.search-bar { display:flex; gap:10px; margin-bottom:20px; }
	.search-bar input {
		flex:1; padding:10px 14px; background:#101010; border:1px solid #2a2a2a;
		border-radius:8px; color:#f5f5f5; font-size:14px;
	}
	.search-bar input:focus { border-color:#888; outline:none; }

	.btn {
		display:inline-flex; align-items:center; gap:6px;
		padding:8px 16px; border-radius:8px; border:1px solid transparent;
		font-size:13.5px; font-weight:500; cursor:pointer; white-space:nowrap;
	}
	.btn .material-symbols-outlined { font-size:18px; }
	.btn-solid { background:#fff; color:#0a0a0a; }
	.btn-solid:hover { background:#e8e8e8; }
	.btn-solid:disabled { opacity:0.5; cursor:default; }

	.card { background:#101010; border:1px solid #2a2a2a; border-radius:10px; padding:16px; }
	.error-card { display:flex; align-items:center; gap:10px; color:#f66; margin-bottom:16px; }
	.empty { display:flex; align-items:center; justify-content:center; gap:8px; color:#7a7a7a; padding:48px; }
	.count { font-size:12.5px; color:#9a9a9a; margin-bottom:12px; }

	.list { display:flex; flex-direction:column; gap:8px; }
	.row {
		display:flex; align-items:center; gap:14px; padding:12px 14px;
		background:#101010; border:1px solid #2a2a2a; border-radius:10px;
		transition:border-color .12s, background .12s;
	}
	.row:hover { border-color:#666; background:#141414; }
	.avatar { width:40px; height:40px; border-radius:8px; image-rendering:pixelated; flex-shrink:0; }
	.row-info { flex:1; min-width:0; }
	.row-name { font-size:14.5px; font-weight:600; }
	.row-sub { font-size:11.5px; color:#7a7a7a; margin-top:2px; }
	.row-meta { text-align:right; flex-shrink:0; }
	.row-count { font-size:13px; color:#f5f5f5; }
	.mono { font-family:'SF Mono','Fira Code','Cascadia Code',monospace; word-break:break-all; }
</style>
