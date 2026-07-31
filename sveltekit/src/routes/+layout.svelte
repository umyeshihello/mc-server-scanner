<script lang="ts">
	import { page } from '$app/stores';
	let { children } = $props();

	const links = [
		{ href: '/', label: 'Servers', icon: 'dns' },
		{ href: '/players', label: 'Players', icon: 'groups' },
		{ href: '/stats', label: 'Stats', icon: 'monitoring' }
	];

	function isActive(href: string): boolean {
		if (href === '/') return $page.url.pathname === '/';
		return $page.url.pathname.startsWith(href);
	}
</script>

<svelte:head>
	<title>MC Scanner</title>
	<link rel="preconnect" href="https://fonts.googleapis.com" />
	<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
	<link href="https://fonts.googleapis.com/css2?family=Material+Symbols+Outlined:opsz,wght,FILL,GRAD@20..48,300..600,0,0&display=swap" rel="stylesheet" />
</svelte:head>

<nav class="topnav">
	<a href="/" class="brand">
		<span class="material-symbols-outlined">radar</span>
		<span class="brand-name">MC Scanner</span>
	</a>
	<div class="nav-links">
		{#each links as l}
			<a href={l.href} class="nav-link" class:active={isActive(l.href)}>
				<span class="material-symbols-outlined">{l.icon}</span>
				<span>{l.label}</span>
			</a>
		{/each}
	</div>
</nav>

<main class="page">
	{@render children()}
</main>

<style>
	:global(*) { box-sizing:border-box; margin:0; padding:0; }
	:global(html), :global(body) { height:100%; }
	:global(body) {
		font-family:'Inter',-apple-system,BlinkMacSystemFont,'Segoe UI',system-ui,sans-serif;
		background:#0a0a0a; color:#f5f5f5;
	}
	:global(a) { color:inherit; text-decoration:none; }
	:global(button) { font:inherit; }
	:global(input, select) { font:inherit; color:inherit; }
	:global(.material-symbols-outlined) {
		font-variation-settings:'FILL' 0,'wght' 400,'GRAD' 0,'opsz' 24;
		user-select:none;
	}

	.topnav {
		position:fixed; top:0; left:0; right:0; z-index:100;
		display:flex; align-items:center; gap:24px;
		height:56px; padding:0 20px;
		background:#101010; border-bottom:1px solid #2a2a2a;
	}
	.brand { display:flex; align-items:center; gap:8px; font-weight:600; font-size:15px; letter-spacing:0.2px; }
	.brand .material-symbols-outlined { color:#fff; }
	.nav-links { display:flex; gap:4px; }
	.nav-link {
		display:flex; align-items:center; gap:6px;
		padding:7px 14px; border-radius:6px;
		font-size:13.5px; color:#9a9a9a; transition:background .12s, color .12s;
	}
	.nav-link:hover { background:#1c1c1c; color:#fff; }
	.nav-link.active { background:#fff; color:#0a0a0a; font-weight:500; }
	.nav-link .material-symbols-outlined { font-size:18px; }

	.page { padding-top:56px; }
</style>
