<script lang="ts">
	import { onMount } from 'svelte';

	let { data } = $props();

	let stats = $state(data.stats);
	let error = $state(data.error ?? '');

	// If SSR didn't have data (e.g. client-side navigation), fetch it now
	onMount(() => {
		if (!stats && !error) {
			fetch('/api/stats')
				.then(r => r.ok ? r.json() : Promise.reject())
				.then(d => stats = d)
				.catch(() => error = 'Failed to load stats');
		}
	});
</script>

<svelte:head><title>Stats | MC Scanner</title></svelte:head>

<div class="container">
	<a href="/" class="back-link">← Back to scan</a>
	<h1>Database Stats</h1>

	{#if error}
		<p class="error">{error}</p>
	{/if}

	{#if stats}
		<div class="stat-grid">
			{#each Object.entries(stats.tables) as [name, info]}
				<div class="stat-card">
					<div class="stat-name">{name}</div>
					<div class="stat-rows">{info.rows.toLocaleString()} rows</div>
					<div class="stat-size">{info.size}</div>
				</div>
			{/each}
			<div class="stat-card total">
				<div class="stat-name">Total DB</div>
				<div class="stat-size large">{stats.total_db_size}</div>
			</div>
		</div>
	{:else if !error}
		<p class="muted">Loading...</p>
	{/if}
</div>

<style>
	.container { max-width:700px; margin:0 auto; padding:20px; height:100vh; overflow-y:auto; }
	.back-link { color:#58a6ff; text-decoration:none; font-size:14px; display:inline-block; margin-bottom:16px; }
	.back-link:hover { text-decoration:underline; }
	h1 { font-size:20px; font-weight:600; margin-bottom:20px; }
	.error { color:#f85149; }
	.muted { color:#8b949e; }
	.stat-grid { display:grid; grid-template-columns:repeat(auto-fill,minmax(200px,1fr)); gap:12px; }
	.stat-card {
		padding:16px; background:#0d1117; border:1px solid #21262d; border-radius:8px;
		text-align:center;
	}
	.stat-card.total { border-color:#58a6ff; }
	.stat-name { font-size:12px; font-weight:600; color:#8b949e; text-transform:uppercase; margin-bottom:8px; }
	.stat-rows { font-size:24px; font-weight:700; margin-bottom:4px; }
	.stat-size { font-size:13px; color:#8b949e; }
	.stat-size.large { font-size:18px; color:#58a6ff; font-weight:600; }
</style>
