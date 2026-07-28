<script lang="ts">
	let { data }: { data: import('./$types.js').PageData } = $props();

	let search = $state(data.search ?? '');
	let wl_filter = $state(data.wl_filter ?? '');

	// Scanner status (polled)
	let is_running = $state(false);
	let scan_rate = $state(10000);
	let total_servers = $state(0);
	let rate_input = $state('10000');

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
		params.set('sort', col); params.set('dir', newDir);
		params.set('page', '1');
		return `?${params.toString()}`;
	}

	function sortArrow(col: string): string {
		if (data.sort !== col) return '';
		return data.dir === 'asc' ? ' ▲' : ' ▼';
	}

	function handleSearch() {
		const p = new URLSearchParams(window.location.search);
		if (search) p.set('q', search); else p.delete('q');
		p.set('page', '1');
		window.location.href = `?${p.toString()}`;
	}

	function handleWlFilter() {
		const p = new URLSearchParams(window.location.search);
		if (wl_filter) p.set('whitelisted', wl_filter); else p.delete('whitelisted');
		p.set('page', '1');
		window.location.href = `?${p.toString()}`;
	}

	function pageUrl(p: number): string {
		const params = new URLSearchParams(window.location.search);
		params.set('page', String(p));
		return `?${params.toString()}`;
	}

	async function pollStatus() {
		try {
			const r = await fetch('/api/status');
			const s = await r.json();
			is_running = s.is_running;
			scan_rate = s.scan_rate;
			total_servers = s.total_servers;
			rate_input = String(s.scan_rate);
		} catch {}
	}

	async function sendCommand(cmd: string) {
		await fetch('/api/control', {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: JSON.stringify({ command: cmd })
		});
		setTimeout(pollStatus, 1000);
	}

	async function setRate() {
		const v = parseInt(rate_input);
		if (v > 0 && v <= 1000000) {
			await sendCommand('rate:' + v);
			scan_rate = v;
		}
	}

	$effect(() => {
		pollStatus();
		const iv = setInterval(pollStatus, 5000);
		return () => clearInterval(iv);
	});
</script>

<svelte:head>
	<title>MC Server Scanner</title>
</svelte:head>

<div style="max-width:1400px;margin:0 auto;padding:20px;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',system-ui,sans-serif">
	<h1 style="margin:0 0 4px 0">🌍 MC Server Scanner</h1>

	<!-- STATUS BAR -->
	<div style="display:flex;gap:16px;align-items:center;flex-wrap:wrap;padding:12px 16px;background:#1a1a2e;color:#fff;border-radius:8px;margin:12px 0 20px 0;font-size:14px">
		<span style="display:flex;align-items:center;gap:6px">
			<span style="display:inline-block;width:10px;height:10px;border-radius:50%;background:{is_running ? '#2ecc71' : '#e74c3c'}"></span>
			{is_running ? '🟢 Scanning' : '🔴 Stopped'}
		</span>

		<span style="color:#aaa">|</span>
		<span>Rate: <b id="rate-display">{scan_rate.toLocaleString()}</b> pkts/s</span>

		<span style="color:#aaa">|</span>
		<span>Servers found: <b>{total_servers.toLocaleString()}</b></span>

		<span style="flex:1"></span>

		<div style="display:flex;gap:6px;align-items:center">
			<input type="number" id="rate-input" bind:value={rate_input}
				style="width:100px;padding:5px 8px;border:1px solid #555;border-radius:4px;background:#16213e;color:#fff;font-size:13px"
				min="100" max="1000000" step="1000"
				onkeydown={e => e.key === 'Enter' && setRate()}
			/>
			<button onclick={setRate}
				style="padding:5px 12px;background:#3498db;color:#fff;border:none;border-radius:4px;cursor:pointer;font-size:13px"
			>Set Rate</button>
		</div>

		<button onclick={() => sendCommand(is_running ? 'stop' : 'start')}
			style="padding:6px 20px;border:none;border-radius:4px;cursor:pointer;font-weight:600;font-size:13px;background:{is_running ? '#e74c3c' : '#2ecc71'};color:#fff"
		>{is_running ? '⏹ Stop' : '▶ Start'}</button>
	</div>

	<!-- SEARCH / FILTER -->
	<div style="display:flex;gap:12px;margin-bottom:16px;flex-wrap:wrap;align-items:center">
		<input type="text" placeholder="Search IP or version..." bind:value={search}
			onkeydown={e => e.key === 'Enter' && handleSearch()}
			style="padding:8px 12px;border:1px solid #ccc;border-radius:6px;font-size:14px;flex:1;min-width:200px"
		/>
		<button onclick={handleSearch}
			style="padding:8px 16px;background:#1a1a2e;color:#fff;border:none;border-radius:6px;cursor:pointer"
		>Search</button>

		<select bind:value={wl_filter} onchange={handleWlFilter}
			style="padding:8px 12px;border:1px solid #ccc;border-radius:6px;font-size:14px">
			<option value="">All statuses</option>
			<option value="open">✅ Open</option>
			<option value="whitelisted">⚠️ Whitelisted</option>
			<option value="unknown">❓ Unknown</option>
		</select>
	</div>

	<!-- TABLE -->
	<div style="overflow-x:auto;border:1px solid #e0e0e0;border-radius:8px">
		<table style="width:100%;border-collapse:collapse;font-size:13px">
			<thead>
				<tr style="background:#1a1a2e;color:#fff">
					<th style="padding:10px 12px;text-align:left;cursor:pointer;white-space:nowrap" onclick={() => window.location.href = sortUrl('ip')}>IP{sortArrow('ip')}</th>
					<th style="padding:10px 12px;text-align:left;cursor:pointer;white-space:nowrap" onclick={() => window.location.href = sortUrl('version_name')}>Version{sortArrow('version_name')}</th>
					<th style="padding:10px 12px;text-align:center;cursor:pointer;white-space:nowrap" onclick={() => window.location.href = sortUrl('players_online')}>Players{sortArrow('players_online')}</th>
					<th style="padding:10px 12px;text-align:right;cursor:pointer;white-space:nowrap" onclick={() => window.location.href = sortUrl('latency_ms')}>Latency{sortArrow('latency_ms')}</th>
					<th style="padding:10px 12px;text-align:center;cursor:pointer;white-space:nowrap" onclick={() => window.location.href = sortUrl('whitelisted')}>Status{sortArrow('whitelisted')}</th>
					<th style="padding:10px 12px;text-align:right;cursor:pointer;white-space:nowrap" onclick={() => window.location.href = sortUrl('last_seen')}>Last Seen{sortArrow('last_seen')}</th>
					<th style="padding:10px 12px;text-align:center">Links</th>
				</tr>
			</thead>
			<tbody>
				{#each data.servers as s, i}
					<tr style="border-top:1px solid #eee;background:{i % 2 === 0 ? '#fff' : '#f8f9fa'}"
						onmouseover="this.style.background='#eef'"
						onmouseout="this.style.background='{i % 2 === 0 ? '#fff' : '#f8f9fa'}'">
						<td style="padding:8px 12px;font-family:monospace">{s.ip}:{s.port}</td>
						<td style="padding:8px 12px">{s.version_name || '-'}</td>
						<td style="padding:8px 12px;text-align:center">{s.players_online}/{s.players_max}</td>
						<td style="padding:8px 12px;text-align:right">{s.latency_ms ? `${s.latency_ms}ms` : '-'}</td>
						<td style="padding:8px 12px;text-align:center;color:{wl_color(s.whitelisted)};font-weight:600">{wl_label(s.whitelisted)}</td>
						<td style="padding:8px 12px;text-align:right;font-size:12px;color:#888">{new Date(s.last_seen).toLocaleString()}</td>
						<td style="padding:8px 12px;text-align:center;white-space:nowrap">
							<a href="https://ipinfo.io/{s.ip}" target="_blank" style="color:#3498db;text-decoration:none;font-size:12px">ipinfo</a>
							<span style="color:#ccc"> · </span>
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

	<!-- PAGINATION -->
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
