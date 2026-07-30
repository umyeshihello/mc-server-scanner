import type { PageLoad } from './$types.js';

const API = 'http://host:8001';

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
