import { q as query } from "../../../../../chunks/db.js";
const DELETE = async ({ params }) => {
  const ip = params.ip;
  if (!ip) {
    return new Response(JSON.stringify({ error: "missing ip" }), { status: 400 });
  }
  await query("DELETE FROM servers WHERE ip = $1::inet", [ip]);
  return new Response(JSON.stringify({ ok: true }));
};
export {
  DELETE
};
