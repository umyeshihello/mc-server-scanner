import { query } from '$lib/server/db.js';
import type { RequestHandler } from './$types.js';

export const POST: RequestHandler = async ({ request }) => {
	const body = await request.json();
	const command: string = body.command;

	if (!command) {
		return new Response(JSON.stringify({ error: 'missing command' }), { status: 400 });
	}

	// Write the command for the scanner to pick up
	await query(
		'INSERT INTO scanner_control (command, issued_at) VALUES ($1, NOW())',
		[command]
	);

	// Immediately update scanner_status for instant UI responsiveness
	if (command === 'start') {
		await query(
			'UPDATE scanner_status SET is_running = TRUE, last_updated = NOW() WHERE id = 1'
		);
	} else if (command === 'stop') {
		await query(
			'UPDATE scanner_status SET is_running = FALSE, last_updated = NOW() WHERE id = 1'
		);
	} else if (command.startsWith('rate:')) {
		const rate = parseInt(command.split(':')[1]);
		if (rate > 0 && rate <= 1000000) {
			await query(
				'UPDATE scanner_status SET scan_rate = $1, last_updated = NOW() WHERE id = 1',
				[rate]
			);
		}
	}

	return new Response(JSON.stringify({ ok: true, command }));
};
