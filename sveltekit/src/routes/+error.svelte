<script lang="ts">
	import { page } from '$app/stores';
	let { error } = $props();
</script>

<svelte:head><title>{$page.status === 404 ? 'Not Found' : 'Error'} | MC Scanner</title></svelte:head>

<div class="error-page">
	<div class="icon"><span class="material-symbols-outlined">{$page.status === 404 ? 'search_off' : 'error'}</span></div>
	<div class="code">{$page.status}</div>
	<h1>{$page.status === 404 ? 'Page not found' : 'Something went wrong'}</h1>
	<p class="muted">
		{#if $page.status === 404}
			The page <code>{$page.url.pathname}</code> doesn't exist.
		{:else}
			An internal error occurred. Try again or check the logs.
		{/if}
	</p>
	<a href="/" class="btn">Back to servers</a>
</div>

<style>
	.error-page {
		display:flex; flex-direction:column; align-items:center; justify-content:center; gap:10px;
		height:100vh; padding:24px; text-align:center;
	}
	.icon .material-symbols-outlined { font-size:48px; color:#555; }
	.code { font-size:64px; font-weight:800; color:#2a2a2a; line-height:1; }
	h1 { font-size:22px; font-weight:600; }
	.muted { color:#7a7a7a; font-size:14px; }
	.muted code { font-family:monospace; background:#1c1c1c; padding:2px 8px; border-radius:5px; font-size:12px; }
	.btn {
		margin-top:16px; padding:9px 22px; background:#fff; color:#0a0a0a;
		border:none; border-radius:8px; font-size:13.5px; font-weight:500; cursor:pointer;
	}
	.btn:hover { background:#e8e8e8; }
</style>
