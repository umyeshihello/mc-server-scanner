const SCANNER_URL = "http://scanner:9123";
const POST = async ({ request }) => {
  const body = await request.json();
  const ip = body.ip;
  if (!ip) {
    return new Response(JSON.stringify({ error: "missing ip" }), { status: 400 });
  }
  try {
    const r = await fetch(`${SCANNER_URL}/command`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ command: `force_rescan:${ip}` })
    });
    const data = await r.json();
    return new Response(JSON.stringify(data));
  } catch {
    return new Response(JSON.stringify({ error: "scanner unreachable" }), { status: 502 });
  }
};

export { POST };
//# sourceMappingURL=_server.ts.js-BkHpjEUq.js.map
