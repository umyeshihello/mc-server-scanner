import type { PageLoad } from './$types';
import { browser } from '$app/environment';
import { apiBase } from '$lib/api';

export const load: PageLoad = async ({ fetch, url }) => {
	// On the server, SvelteKit's fetch can't route /api/* to the Rust backend.
	// Skip SSR and let the client-side poll + onMount handle it.
	if (!browser) {
		return {
			status: { is_running: false, scan_rate: 20000, servers_scanned: 0, discovered: 0 },
			servers: [],
			total: 0,
			page: 1,
			total_pages: 1,
			search: '',
			sort: 'last_seen',
			dir: 'desc'
		};
	}

	const page = url.searchParams.get('page') || '1';
	const sort = url.searchParams.get('sort') || 'last_seen';
	const dir = url.searchParams.get('dir') || 'desc';
	const q = url.searchParams.get('q') || '';
	const within = url.searchParams.get('within') || '';
	const version = url.searchParams.get('version') || '';
	const pmin = url.searchParams.get('pmin') || '';
	const pmax = url.searchParams.get('pmax') || '';
	const statusFilter = url.searchParams.get('status') || '';

	let query = `?page=${page}&sort=${sort}&dir=${dir}`;
	if (q) query += `&q=${encodeURIComponent(q)}`;
	if (within) query += `&within=${within}`;
	if (version) query += `&version=${encodeURIComponent(version)}`;
	if (pmin) query += `&pmin=${pmin}`;
	if (pmax) query += `&pmax=${pmax}`;
	if (statusFilter) query += `&status=${statusFilter}`;

	const [statusRes, serversRes] = await Promise.all([
		fetch(`${apiBase()}/api/status`),
		fetch(`${apiBase()}/api/servers${query}`)
	]);

	const status = statusRes.ok ? await statusRes.json() : { is_running: false, scan_rate: 20000, servers_scanned: 0, discovered: 0 };
	const servers = serversRes.ok ? await serversRes.json() : { servers: [], total: 0, page: 1, total_pages: 1 };

	return {
		status,
		servers: servers.servers,
		total: servers.total,
		page: servers.page,
		total_pages: servers.total_pages,
		search: q,
		sort,
		dir
	};
};
