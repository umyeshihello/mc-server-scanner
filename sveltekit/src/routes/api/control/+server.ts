import { query } from '$lib/server/db.js';
import type { RequestHandler } from './$types.js';

export const POST: RequestHandler = async ({ request }) => {
	const body = await request.json();
	const command: string = body.command;

	if (!command) {
		return new Response(JSON.stringify({ error: 'missing command' }), { status: 400 });
	}

	if (command === 'start' || command === 'stop' || command.startsWith('rate:')) {
		await query(
			'INSERT INTO scanner_control (command, issued_at) VALUES ($1, NOW())',
			[command]
		);
		return new Response(JSON.stringify({ ok: true, command }));
	}

	return new Response(JSON.stringify({ error: 'invalid command' }), { status: 400 });
};
