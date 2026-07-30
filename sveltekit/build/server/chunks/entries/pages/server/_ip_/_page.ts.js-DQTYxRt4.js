const load = async ({ fetch, params }) => {
  const ip = params.ip;
  const [detailRes, serversRes] = await Promise.all([
    fetch("/api/servers/" + ip),
    fetch("/api/servers?sort=ip&dir=asc&page=1")
  ]);
  const detail = detailRes.ok ? await detailRes.json() : null;
  const allServers = serversRes.ok ? await serversRes.json() : { servers: [] };
  return { detail, servers: allServers.servers };
};

var _page_ts = /*#__PURE__*/Object.freeze({
  __proto__: null,
  load: load
});

export { _page_ts as _ };
//# sourceMappingURL=_page.ts.js-DQTYxRt4.js.map
