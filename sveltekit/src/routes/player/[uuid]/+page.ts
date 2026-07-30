import type { PageLoad } from './$types.js';
import { apiBase } from '$lib/api';

export const load: PageLoad = async ({ fetch, params }) => {
	const uuid = params.uuid;
	const r = await fetch(`${apiBase()}/api/players/${uuid}`);
	if (!r.ok) return { player: null, error: 'Player not found' };
	return { player: await r.json(), error: '' };
};
