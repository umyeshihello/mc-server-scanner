import { q as query } from '../../../../../chunks/db.js-jBIB-Y8k.js';
import 'pg';

const GET = async ({ url }) => {
  const since = parseInt(url.searchParams.get("id") || "0");
  const r = await query(
    "SELECT id, ip, port, version_name, players_online, players_max, latency_ms, whitelisted, motd, icon, last_seen::text FROM servers WHERE id > $1 ORDER BY id ASC LIMIT 20",
    [since]
  );
  return new Response(JSON.stringify(r.rows), {
    headers: { "content-type": "application/json" }
  });
};

export { GET };
//# sourceMappingURL=_server.ts.js-CcvAUXj8.js.map
