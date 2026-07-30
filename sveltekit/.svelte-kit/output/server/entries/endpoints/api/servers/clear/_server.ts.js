import { q as query } from "../../../../../chunks/db.js";
const POST = async () => {
  await query("DELETE FROM servers");
  await query("ALTER SEQUENCE servers_id_seq RESTART WITH 1");
  return new Response(JSON.stringify({ ok: true }));
};
export {
  POST
};
