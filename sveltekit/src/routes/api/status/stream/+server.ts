import type { RequestHandler } from './$types.js';

const SCANNER_URL = 'http://scanner:9123';
let lastStatus = '';

export const GET: RequestHandler = async () => {
	const stream = new ReadableStream({
		async pull(controller) {
			const poll = async () => {
				try {
					const r = await fetch(`${SCANNER_URL}/status`);
					const text = await r.text();
					if (text !== lastStatus) {
						controller.enqueue(`data: ${text}\n\n`);
						lastStatus = text;
					}
				} catch {}

				if (!(controller as any).closed) {
					setTimeout(poll, 1500);
				}
			};
			poll();
		},
		cancel() {}
	});

	return new Response(stream, {
		headers: {
			'content-type': 'text/event-stream',
			'cache-control': 'no-cache',
			'connection': 'keep-alive'
		}
	});
};
