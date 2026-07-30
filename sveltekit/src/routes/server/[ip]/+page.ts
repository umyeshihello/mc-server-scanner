import type { PageLoad } from './$types.js';
import { apiBase } from '$lib/api';

export const load: PageLoad = async ({ fetch, params }) => {
	const ip = params.ip;

	const [detailRes, serversRes] = await Promise.all([
		fetch(`${apiBase()}/api/servers/${ip}`),
		fetch(`${apiBase()}/api/servers?sort=ip&dir=asc&page=1`)
	]);

	const detail = detailRes.ok ? await detailRes.json() : null;
	const allServers = serversRes.ok ? await serversRes.json() : { servers: [] };

	return { detail, servers: allServers.servers };
};
