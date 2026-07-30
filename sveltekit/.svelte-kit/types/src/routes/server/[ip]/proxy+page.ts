// @ts-nocheck
import type { PageLoad } from './$types.js';

export const load = async ({ fetch, params }: Parameters<PageLoad>[0]) => {
	const ip = params.ip;
	const [detailRes, serversRes] = await Promise.all([
		fetch('/api/servers/' + ip),
		fetch('/api/servers?sort=ip&dir=asc&page=1')
	]);

	const detail = detailRes.ok ? await detailRes.json() : null;
	const allServers = serversRes.ok ? await serversRes.json() : { servers: [] };

	return { detail, servers: allServers.servers };
};
