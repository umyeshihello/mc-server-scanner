import type { RequestHandler } from './$types.js';
import pg from 'pg';

const pool = new pg.Pool({
	host: process.env.PG_HOST || 'localhost',
	database: process.env.PG_DB || 'mcscanner',
	user: process.env.PG_USER || 'mcscanner',
	password: process.env.PG_PASSWORD || 'mcscanner_pass',
	max: 2
});

export const GET: RequestHandler = async () => {
	let lastHash = '';

	const stream = new ReadableStream({
		async pull(controller) {
			const poll = async () => {
				try {
					const r = await pool.query(
						"SELECT is_running, scan_rate, servers_scanned, last_updated::text FROM scanner_status WHERE id = 1"
					);
					const total = await pool.query('SELECT COUNT(*)::int as c FROM servers');
					const row = r.rows[0] || { is_running: false, scan_rate: 10000, servers_scanned: 0 };
					const payload = JSON.stringify({
						is_running: row.is_running,
						scan_rate: row.scan_rate,
						servers_scanned: row.servers_scanned,
						total_servers: parseInt(total.rows[0]?.c || '0'),
						last_updated: row.last_updated
					});
					if (payload !== lastHash) {
						controller.enqueue(`data: ${payload}\n\n`);
						lastHash = payload;
					}
				} catch {}

				if (!(controller as any).closed) {
					setTimeout(poll, 2000);
				}
			};
			poll();
		},
		cancel() {
			pool.end().catch(() => {});
		}
	});

	return new Response(stream, {
		headers: {
			'content-type': 'text/event-stream',
			'cache-control': 'no-cache',
			'connection': 'keep-alive'
		}
	});
};
