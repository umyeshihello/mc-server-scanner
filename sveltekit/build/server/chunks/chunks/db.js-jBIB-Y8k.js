import pg from 'pg';

const pool = new pg.Pool({
  host: process.env.PG_HOST || "localhost",
  database: process.env.PG_DB || "mcscanner",
  user: process.env.PG_USER || "mcscanner",
  password: process.env.PG_PASSWORD || "mcscanner_pass",
  max: 10
});
async function query(text, params) {
  return pool.query(text, params);
}

export { query as q };
//# sourceMappingURL=db.js-jBIB-Y8k.js.map
