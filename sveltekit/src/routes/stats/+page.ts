import type { PageLoad } from './$types';
import { apiBase } from '$lib/api';

export const load: PageLoad = async ({ fetch }) => {
	const r = await fetch(`${apiBase()}/api/stats`);
	if (!r.ok) return { stats: null, error: 'Failed to load stats' };
	return { stats: await r.json(), error: '' };
};
