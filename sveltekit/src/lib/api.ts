/**
 * API URL helper for SvelteKit load functions.
 *
 * During SSR (server-side rendering), the Node.js `fetch` in load functions
 * can't resolve relative URLs like `/api/stats` — it tries to fetch from
 * the internal Node server (127.0.0.1:3000), not nginx. And the Rust API
 * behind nginx requires auth + SSL.
 *
 * To work around this, we have an internal nginx server on port 8001
 * (no SSL, no auth) that's only reachable from the Docker bridge network.
 * The sveltekit container reaches it via `host:8001` (resolved via
 * extra_hosts: host-gateway in docker-compose).
 *
 * On the client side (browser), relative URLs work fine because the
 * browser resolves them against the page's origin (nginx on port 8000
 * with full auth + SSL).
 *
 * Usage:
 *   import { apiBase } from '$lib/api';
 *   const r = await fetch(`${apiBase()}/api/servers`);
 *
 * On server:  fetches http://host:8001/api/...  (internal nginx, no auth)
 * On client:  fetches  /api/...                 (through nginx, with auth)
 */

import { browser } from '$app/environment';

/** Returns the API base URL string to use in `fetch` calls.
 *  Empty string on the client (relative URL), internal nginx URL on the server. */
export function apiBase(): string {
	return browser ? '' : 'http://host:8001';
}
