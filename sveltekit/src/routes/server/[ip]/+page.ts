import type { PageLoad } from './$types.js';
import { browser } from '$app/environment';

// Server-side: fetch via internal nginx (no SSL/auth, Docker bridge network).
// Client-side: fetch through the browser's nginx proxy (relative URL).
const API = browser ? '' : 'http://host:8001';

export const load: PageLoad = async ({ fetch, params }) => {
	const ip = params.ip;

	const [detailRes, serversRes] = await Promise.all([
		fetch(`${API}/api/servers/${ip}`),
		fetch(`${API}/api/servers?sort=ip&dir=asc&page=1`)
	]);

	const detail = detailRes.ok ? await detailRes.json() : null;
	const allServers = serversRes.ok ? await serversRes.json() : { servers: [] };

	return { detail, servers: allServers.servers };
};
