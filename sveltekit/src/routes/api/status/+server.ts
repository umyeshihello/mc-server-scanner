import type { RequestHandler } from './$types.js';
import { query } from '$lib/server/db.js';

const SCANNER_URL = 'http://scanner:9123';

export const GET: RequestHandler = async () => {
	let is_running = false, scan_rate = 10000, servers_scanned = 0;

	try {
		const r = await fetch(`${SCANNER_URL}/status`);
		const s = await r.json();
		is_running = s.is_running;
		scan_rate = s.scan_rate;
		servers_scanned = s.servers_scanned;
	} catch {}

	// Get total from DB (DB is the source of truth for stored servers)
	const total = await query('SELECT COUNT(*)::int as c FROM servers');
	const total_servers = parseInt(total?.rows?.[0]?.c ?? '0');

	return new Response(JSON.stringify({ is_running, scan_rate, servers_scanned, total_servers }), {
		headers: { 'content-type': 'application/json' }
	});
};
