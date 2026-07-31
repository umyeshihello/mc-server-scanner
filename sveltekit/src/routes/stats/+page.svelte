<script lang="ts">
	import { onMount } from 'svelte';

	let { data } = $props();

	let stats = $state(data.stats);
	let error = $state(data.error ?? '');

	// If SSR didn't have data (e.g. client-side navigation), fetch it now
	onMount(() => {
		if (!stats && !error) {
			fetch('/api/stats')
				.then((r) => (r.ok ? r.json() : Promise.reject()))
				.then((d) => (stats = d))
				.catch(() => (error = 'Failed to load stats'));
		}
	});
</script>

<svelte:head><title>Stats | MC Scanner</title></svelte:head>

<div class="container">
	<h1 class="page-title">Database stats</h1>

	{#if error}
		<div class="card error-card"><span class="material-symbols-outlined">error</span> {error}</div>
	{/if}

	{#if stats}
		<div class="grid">
			{#each Object.entries(stats.tables) as [name, info]}
				<div class="card stat-card">
					<div class="stat-icon"><span class="material-symbols-outlined">table_rows</span></div>
					<div class="stat-name">{name}</div>
					<div class="stat-rows">{info.rows.toLocaleString()}</div>
					<div class="stat-size">{info.size}</div>
				</div>
			{/each}
			<div class="card stat-card total">
				<div class="stat-icon"><span class="material-symbols-outlined">database</span></div>
				<div class="stat-name">Total DB</div>
				<div class="stat-rows">{stats.total_db_size}</div>
				<div class="stat-size">database size</div>
			</div>
		</div>
	{:else if !error}
		<div class="loading"><span class="spinner"></span> Loading…</div>
	{/if}
</div>

<style>
	.container { max-width:900px; margin:0 auto; padding:24px; height:100vh; overflow-y:auto; }
	.page-title { font-size:18px; font-weight:600; margin-bottom:20px; }
	.card {
		background:#101010; border:1px solid #2a2a2a; border-radius:10px;
		padding:20px; display:flex; flex-direction:column; gap:6px;
	}
	.grid { display:grid; grid-template-columns:repeat(auto-fill,minmax(200px,1fr)); gap:14px; }
	.stat-card { align-items:flex-start; }
	.stat-card.total { border-color:#555; }
	.stat-icon { color:#9a9a9a; }
	.stat-icon .material-symbols-outlined { font-size:22px; }
	.stat-name { font-size:11px; font-weight:600; text-transform:uppercase; letter-spacing:0.8px; color:#9a9a9a; }
	.stat-rows { font-size:26px; font-weight:700; }
	.stat-size { font-size:12px; color:#7a7a7a; }
	.error-card { flex-direction:row; align-items:center; gap:10px; color:#f66; }
	.error-card .material-symbols-outlined { font-size:20px; }
	.loading { display:flex; align-items:center; gap:12px; color:#9a9a9a; padding:40px; justify-content:center; }
	.spinner {
		width:16px; height:16px; border:2px solid #2a2a2a; border-top-color:#fff;
		border-radius:50%; animation:spin .8s linear infinite;
	}
	@keyframes spin { to { transform:rotate(360deg); } }
</style>
