import { query } from '$lib/server/db.js';
import type { RequestHandler } from './$types.js';

export const GET: RequestHandler = async () => {
	const row = await query('SELECT is_running, scan_rate, servers_scanned, last_updated FROM scanner_status WHERE id = 1');
	const total = await query('SELECT COUNT(*) as c FROM servers');

	const status = row.rows[0] || { is_running: false, scan_rate: 10000, servers_scanned: 0 };
	const total_servers = parseInt(total.rows[0]?.c || '0');

	return new Response(JSON.stringify({
		is_running: status.is_running,
		scan_rate: status.scan_rate,
		servers_scanned: status.servers_scanned,
		total_servers,
		last_updated: status.last_updated
	}), {
		headers: { 'content-type': 'application/json' }
	});
};
