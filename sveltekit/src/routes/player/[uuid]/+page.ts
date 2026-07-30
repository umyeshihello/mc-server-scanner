import type { PageLoad } from './$types.js';
import { browser } from '$app/environment';

const API = browser ? '' : 'http://host:8001';

export const load: PageLoad = async ({ fetch, params }) => {
	const uuid = params.uuid;
	const r = await fetch(`${API}/api/players/${uuid}`);
	if (!r.ok) return { player: null, error: 'Player not found' };
	return { player: await r.json(), error: '' };
};
