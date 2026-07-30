import type { PageLoad } from './$types';
import { browser } from '$app/environment';

const API = browser ? '' : 'http://host:8001';

export const load: PageLoad = async ({ fetch }) => {
	const r = await fetch(`${API}/api/stats`);
	if (!r.ok) return { stats: null, error: 'Failed to load stats' };
	return { stats: await r.json(), error: '' };
};
