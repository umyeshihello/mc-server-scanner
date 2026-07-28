import pg from 'pg';

const pool = new pg.Pool({
	host: process.env.PG_HOST || 'localhost',
	database: process.env.PG_DB || 'mcscanner',
	user: process.env.PG_USER || 'mcscanner',
	password: process.env.PG_PASSWORD || 'mcscanner_pass',
	max: 10
});

export async function query(text: string, params?: (string | number | boolean | null)[]) {
	return pool.query(text, params);
}
