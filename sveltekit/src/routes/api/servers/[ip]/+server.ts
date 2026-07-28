import { query } from '$lib/server/db.js';
import type { RequestHandler } from './$types.js';

export const DELETE: RequestHandler = async ({ params }) => {
	const ip = params.ip;
	if (!ip) {
		return new Response(JSON.stringify({ error: 'missing ip' }), { status: 400 });
	}
	await query('DELETE FROM servers WHERE ip = $1::inet', [ip]);
	return new Response(JSON.stringify({ ok: true }));
};
