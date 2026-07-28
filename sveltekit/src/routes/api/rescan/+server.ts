import { query } from '$lib/server/db.js';
import type { RequestHandler } from './$types.js';

export const POST: RequestHandler = async ({ request }) => {
	const body = await request.json();
	const ip: string = body.ip;
	if (!ip) {
		return new Response(JSON.stringify({ error: 'missing ip' }), { status: 400 });
	}
	// Insert a force_rescan command into the control table
	await query(
		"INSERT INTO scanner_control (command, issued_at) VALUES ($1, NOW())",
		[`force_rescan:${ip}`]
	);
	return new Response(JSON.stringify({ ok: true }));
};
