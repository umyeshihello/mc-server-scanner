<script lang="ts">
	let { data }: { data: import('./$types.js').PageData } = $props();

	let search = $state(data.search ?? '');
	let wl_filter = $state(data.wl_filter ?? '');

	function wl_label(val: boolean | null): string {
		if (val === true) return '⚠️ Whitelisted';
		if (val === false) return '✅ Open';
		return '❓ Unknown';
	}

	function wl_color(val: boolean | null): string {
		if (val === true) return '#e74c3c';
		if (val === false) return '#2ecc71';
		return '#95a5a6';
	}

	function sortUrl(col: string): string {
		const params = new URLSearchParams(window.location.search);
		const currentDir = params.get('dir') === 'asc' ? 'desc' : 'asc';
		const newDir = params.get('sort') === col ? currentDir : 'desc';
		params.set('sort', col);
		params.set('dir', newDir);
		params.set('page', '1');
		return `?${params.toString()}`;
	}

	function sortArrow(col: string): string {
		if (data.sort !== col) return '';
		return data.dir === 'asc' ? ' ▲' : ' ▼';
	}

	function handleSearch() {
		const params = new URLSearchParams(window.location.search);
		if (search) params.set('q', search);
		else params.delete('q');
		params.set('page', '1');
		window.location.href = `?${params.toString()}`;
	}

	function handleWlFilter() {
		const params = new URLSearchParams(window.location.search);
		if (wl_filter) params.set('whitelisted', wl_filter);
		else params.delete('whitelisted');
		params.set('page', '1');
		window.location.href = `?${params.toString()}`;
	}

	function pageUrl(p: number): string {
		const params = new URLSearchParams(window.location.search);
		params.set('page', String(p));
		return `?${params.toString()}`;
	}
</script>

<svelte:head>
	<title>MC Server Scanner</title>
	<style>
		*, *::before, *::after { box-sizing: border-box; margin: 0; padding: 0; }
		body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', system-ui, sans-serif; }
	</style>
</svelte:head>

<div style="max-width:1400px;margin:0 auto;padding:20px">
	<h1 style="margin-bottom:8px">🌍 MC Server Scanner</h1>
	<p style="color:#888;margin-bottom:20px">{data.total_count.toLocaleString()} servers found</p>

	<div style="display:flex;gap:12px;margin-bottom:16px;flex-wrap:wrap;align-items:center">
		<input
			type="text"
			placeholder="Search IP or version..."
			bind:value={search}
			onkeydown={e => e.key === 'Enter' && handleSearch()}
			style="padding:8px 12px;border:1px solid #ccc;border-radius:6px;font-size:14px;flex:1;min-width:200px"
		/>
		<button onclick={handleSearch} style="padding:8px 16px;background:#1a1a2e;color:#fff;border:none;border-radius:6px;cursor:pointer">Search</button>

		<select bind:value={wl_filter} onchange={handleWlFilter} style="padding:8px 12px;border:1px solid #ccc;border-radius:6px;font-size:14px">
			<option value="">All statuses</option>
			<option value="open">✅ Open</option>
			<option value="whitelisted">⚠️ Whitelisted</option>
			<option value="unknown">❓ Unknown</option>
		</select>
	</div>

	<div style="overflow-x:auto;border:1px solid #e0e0e0;border-radius:8px">
		<table style="width:100%;border-collapse:collapse;font-size:13px">
			<thead>
				<tr style="background:#1a1a2e;color:#fff">
					<th style="padding:10px 12px;text-align:left;cursor:pointer;white-space:nowrap" onclick={() => window.location.href = sortUrl('ip')}>
						IP{sortArrow('ip')}
					</th>
					<th style="padding:10px 12px;text-align:left;cursor:pointer;white-space:nowrap" onclick={() => window.location.href = sortUrl('version_name')}>
						Version{sortArrow('version_name')}
					</th>
					<th style="padding:10px 12px;text-align:center;cursor:pointer;white-space:nowrap" onclick={() => window.location.href = sortUrl('players_online')}>
						Players{sortArrow('players_online')}
					</th>
					<th style="padding:10px 12px;text-align:right;cursor:pointer;white-space:nowrap" onclick={() => window.location.href = sortUrl('latency_ms')}>
						Latency{sortArrow('latency_ms')}
					</th>
					<th style="padding:10px 12px;text-align:center;cursor:pointer;white-space:nowrap" onclick={() => window.location.href = sortUrl('whitelisted')}>
						Status{sortArrow('whitelisted')}
					</th>
					<th style="padding:10px 12px;text-align:right;cursor:pointer;white-space:nowrap" onclick={() => window.location.href = sortUrl('last_seen')}>
						Last Seen{sortArrow('last_seen')}
					</th>
					<th style="padding:10px 12px;text-align:center">Links</th>
				</tr>
			</thead>
			<tbody>
				{#each data.servers as s, i}
					<tr style="border-top:1px solid #eee;background:{i % 2 === 0 ? '#fff' : '#f8f9fa'}"
						onmouseover="this.style.background='#eef'"
						onmouseout="this.style.background='{i % 2 === 0 ? '#fff' : '#f8f9fa'}'"
					>
						<td style="padding:8px 12px;font-family:monospace">{s.ip}:{s.port}</td>
						<td style="padding:8px 12px">{s.version_name || '-'}</td>
						<td style="padding:8px 12px;text-align:center">{s.players_online}/{s.players_max}</td>
						<td style="padding:8px 12px;text-align:right">{s.latency_ms ? `${s.latency_ms}ms` : '-'}</td>
						<td style="padding:8px 12px;text-align:center;color:{wl_color(s.whitelisted)};font-weight:600">{wl_label(s.whitelisted)}</td>
						<td style="padding:8px 12px;text-align:right;font-size:12px;color:#888">{new Date(s.last_seen).toLocaleString()}</td>
						<td style="padding:8px 12px;text-align:center;white-space:nowrap">
							<a href="https://ipinfo.io/{s.ip}" target="_blank" style="color:#3498db;text-decoration:none;font-size:12px">ipinfo</a>
							<span style="color:#ccc">·</span>
							<a href="https://www.shodan.io/host/{s.ip}" target="_blank" style="color:#3498db;text-decoration:none;font-size:12px">shodan</a>
						</td>
					</tr>
				{/each}
				{#if data.servers.length === 0}
					<tr><td colspan="7" style="padding:40px;text-align:center;color:#888">No servers found.</td></tr>
				{/if}
			</tbody>
		</table>
	</div>

	{#if data.total_pages > 1}
		<div style="display:flex;justify-content:center;gap:8px;margin-top:16px;flex-wrap:wrap">
			{#if data.page > 1}
				<a href={pageUrl(1)} style="padding:6px 12px;border:1px solid #ccc;border-radius:4px;text-decoration:none;color:#333">««</a>
				<a href={pageUrl(data.page - 1)} style="padding:6px 12px;border:1px solid #ccc;border-radius:4px;text-decoration:none;color:#333">«</a>
			{/if}

			<span style="padding:6px 12px;color:#666">Page {data.page} of {data.total_pages}</span>

			{#if data.page < data.total_pages}
				<a href={pageUrl(data.page + 1)} style="padding:6px 12px;border:1px solid #ccc;border-radius:4px;text-decoration:none;color:#333">»</a>
				<a href={pageUrl(data.total_pages)} style="padding:6px 12px;border:1px solid #ccc;border-radius:4px;text-decoration:none;color:#333">»»</a>
			{/if}
		</div>
	{/if}
</div>
