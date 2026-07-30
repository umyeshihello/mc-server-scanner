<script lang="ts">
	let { children } = $props();
</script>

<svelte:head>
	<title>MC Scanner</title>
</svelte:head>

{@render children()}

<style>
	:global(*) { box-sizing:border-box; margin:0; padding:0; }
	:global(body) { font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',system-ui,sans-serif; background:#0d1117; color:#c9d1d9; }
	:global(html), :global(body) { overflow:hidden; }
	:global(a) { color:#58a6ff; text-decoration:none; }
	:global(a:hover) { text-decoration:underline; }
</style>
