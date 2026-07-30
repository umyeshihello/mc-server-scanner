import { query } from '$lib/server/db.js';
import type { RequestHandler } from './$types.js';

export const POST: RequestHandler = async () => {
	await query('DELETE FROM servers');
	await query('ALTER SEQUENCE servers_id_seq RESTART WITH 1');
	return new Response(JSON.stringify({ ok: true }));
};
