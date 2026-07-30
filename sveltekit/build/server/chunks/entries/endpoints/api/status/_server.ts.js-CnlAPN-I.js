import { q as query } from '../../../../chunks/db.js-jBIB-Y8k.js';
import 'pg';

const SCANNER_URL = "http://scanner:9123";
const GET = async () => {
  let is_running = false, scan_rate = 1e4, servers_scanned = 0;
  try {
    const r = await fetch(`${SCANNER_URL}/status`);
    const s = await r.json();
    is_running = s.is_running;
    scan_rate = s.scan_rate;
    servers_scanned = s.servers_scanned;
  } catch {
  }
  const total = await query("SELECT COUNT(*)::int as c FROM servers");
  const total_servers = parseInt(total?.rows?.[0]?.c ?? "0");
  return new Response(JSON.stringify({ is_running, scan_rate, servers_scanned, total_servers }), {
    headers: { "content-type": "application/json" }
  });
};

export { GET };
//# sourceMappingURL=_server.ts.js-CnlAPN-I.js.map
