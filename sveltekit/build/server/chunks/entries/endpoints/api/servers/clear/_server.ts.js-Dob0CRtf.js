import { q as query } from '../../../../../chunks/db.js-jBIB-Y8k.js';
import 'pg';

const POST = async () => {
  await query("DELETE FROM servers");
  await query("ALTER SEQUENCE servers_id_seq RESTART WITH 1");
  return new Response(JSON.stringify({ ok: true }));
};

export { POST };
//# sourceMappingURL=_server.ts.js-Dob0CRtf.js.map
