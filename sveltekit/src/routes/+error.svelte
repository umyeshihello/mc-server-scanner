<script lang="ts">
	import { page } from '$app/stores';
	let { error } = $props();
</script>

<svelte:head><title>{$page.status === 404 ? 'Not Found' : 'Error'} | MC Scanner</title></svelte:head>

<div class="error-page">
	<div class="code">{$page.status}</div>
	<h1>{$page.status === 404 ? 'Page not found' : 'Something went wrong'}</h1>
	<p class="muted">
		{#if $page.status === 404}
			The page <code>{$page.url.pathname}</code> doesn't exist.
		{:else}
			An internal error occurred. Try again or check the logs.
		{/if}
	</p>
	<a href="/" class="btn-blue">← Back to scan</a>
</div>

<style>
	.error-page { text-align:center; padding:80px 20px; height:100vh; overflow-y:auto; }
	.code { font-size:72px; font-weight:800; color:#30363d; line-height:1; margin-bottom:8px; }
	h1 { font-size:24px; font-weight:600; margin-bottom:8px; }
	.muted { color:#8b949e; font-size:14px; }
	.muted code { font-family:monospace; background:#21262d; padding:2px 6px; border-radius:3px; }
	.btn-blue {
		display:inline-block; margin-top:24px; padding:8px 20px; background:#238636; color:#fff;
		border:none; border-radius:6px; cursor:pointer; font-size:14px; text-decoration:none;
	}
	.btn-blue:hover { background:#2ea043; }
</style>
