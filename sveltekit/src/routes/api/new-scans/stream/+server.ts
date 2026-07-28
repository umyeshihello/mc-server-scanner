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
	let lastMaxId = 0;

	const stream = new ReadableStream({
		async pull(controller) {
			const poll = async () => {
				try {
					// Prime lastMaxId on first call
					if (lastMaxId === 0) {
						const r = await pool.query('SELECT COALESCE(MAX(id), 0)::int as mid FROM servers');
						lastMaxId = r.rows[0]?.mid || 0;
					} else {
						// Fetch rows with id > lastMaxId
						const r = await pool.query(
							'SELECT id, ip, port, version_name, players_online, players_max, latency_ms, whitelisted, last_seen::text FROM servers WHERE id > $1 ORDER BY id ASC LIMIT 20',
							[lastMaxId]
						);
						if (r.rows.length > 0) {
							lastMaxId = r.rows[r.rows.length - 1].id;
							controller.enqueue(`data: ${JSON.stringify(r.rows)}\n\n`);
						}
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
