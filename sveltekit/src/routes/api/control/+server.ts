import type { RequestHandler } from './$types.js';

const SCANNER_URL = 'http://scanner:9123';

export const POST: RequestHandler = async ({ request }) => {
	const body = await request.json();
	const command: string = body.command;
	if (!command) {
		return new Response(JSON.stringify({ error: 'missing command' }), { status: 400 });
	}

	// Proxy directly to the scanner's HTTP server
	try {
		const r = await fetch(`${SCANNER_URL}/command`, {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: JSON.stringify({ command })
		});
		const data = await r.json();
		return new Response(JSON.stringify(data));
	} catch {
		return new Response(JSON.stringify({ error: 'scanner unreachable' }), { status: 502 });
	}
};
