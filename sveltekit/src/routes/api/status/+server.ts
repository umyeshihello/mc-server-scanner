import type { RequestHandler } from './$types.js';

const SCANNER_URL = 'http://scanner:9123';

export const GET: RequestHandler = async () => {
	try {
		const r = await fetch(`${SCANNER_URL}/status`);
		const data = await r.json();
		return new Response(JSON.stringify(data), {
			headers: { 'content-type': 'application/json' }
		});
	} catch {
		return new Response(JSON.stringify({
			is_running: false, scan_rate: 10000, servers_scanned: 0, total_servers: 0
		}), { headers: { 'content-type': 'application/json' } });
	}
};
