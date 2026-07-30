// @ts-nocheck
import type { PageServerLoad } from './$types.js';
import { query } from '$lib/server/db.js';

const PAGE_SIZE = 100;
const SCANNER_URL = 'http://scanner:9123';

interface Row {
	id: number;
	ip: string;
	port: number;
	version_name: string | null;
	players_online: number;
	players_max: number;
	latency_ms: number | null;
	whitelisted: boolean | null;
	last_seen: string;
	total_count: string;
}

export const load = async ({ url }: Parameters<PageServerLoad>[0]) => {
	const sort = url.searchParams.get('sort') || 'last_seen';
	const dir = url.searchParams.get('dir') === 'asc' ? 'ASC' : 'DESC';
	const search = url.searchParams.get('q') || '';
	const page = Math.max(1, parseInt(url.searchParams.get('page') || '1'));
	const wl_filter = url.searchParams.get('whitelisted') || '';

	const allowed_sorts = ['last_seen', 'ip', 'port', 'version_name', 'players_online', 'players_max', 'latency_ms', 'whitelisted'];
	const sort_col = allowed_sorts.includes(sort) ? sort : 'last_seen';

	const conditions: string[] = [];
	const params: (string | number | boolean | null)[] = [];
	let idx = 1;

	if (search) {
		conditions.push(`(ip::text ILIKE $${idx} OR version_name ILIKE $${idx})`);
		params.push(`%${search}%`);
		idx++;
	}

	if (wl_filter === 'whitelisted') {
		conditions.push('whitelisted = TRUE');
	} else if (wl_filter === 'open') {
		conditions.push('whitelisted = FALSE');
	} else if (wl_filter === 'unknown') {
		conditions.push('whitelisted IS NULL');
	}

	const where = conditions.length > 0 ? `WHERE ${conditions.join(' AND ')}` : '';
	const offset = (page - 1) * PAGE_SIZE;

	const countResult = await query(`SELECT COUNT(*) as total_count FROM servers ${where}`, params);
	const total_count = parseInt(countResult.rows[0]?.total_count || '0');
	const total_pages = Math.ceil(total_count / PAGE_SIZE);

	const result = await query(
		`SELECT * FROM servers ${where} ORDER BY ${sort_col} ${dir} LIMIT $${idx} OFFSET $${idx + 1}`,
		[...params, PAGE_SIZE, offset]
	);

	return {
		servers: result.rows as Row[],
		total_count,
		total_pages,
		page,
		sort,
		dir: dir.toLowerCase(),
		search,
		wl_filter,
		status: await (async () => {
			try {
				const r = await fetch(`${SCANNER_URL}/status`);
				const s = await r.json();
				const total = parseInt(countResult.rows[0]?.total_count || '0');
				return { is_running: s.is_running, scan_rate: s.scan_rate, total_servers: total };
			} catch {
				return { is_running: false, scan_rate: parseInt(process.env.SCAN_RATE || '10000'), total_servers: parseInt(countResult.rows[0]?.total_count || '0') };
			}
		})(),
	};
}

export const config = {
	runtime: 'nodejs20x',
};
