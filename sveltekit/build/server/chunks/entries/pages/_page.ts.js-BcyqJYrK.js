const API = "";
const load = async ({ fetch, url }) => {
  const page = url.searchParams.get("page") || "1";
  const sort = url.searchParams.get("sort") || "last_seen";
  const dir = url.searchParams.get("dir") || "desc";
  const q = url.searchParams.get("q") || "";
  let query = `?page=${page}&sort=${sort}&dir=${dir}`;
  if (q) query += `&q=${encodeURIComponent(q)}`;
  const [statusRes, serversRes] = await Promise.all([
    fetch(`${API}/api/status`),
    fetch(`${API}/api/servers${query}`)
  ]);
  const status = statusRes.ok ? await statusRes.json() : { is_running: false, scan_rate: 2e4, servers_scanned: 0, discovered: 0 };
  const servers = serversRes.ok ? await serversRes.json() : { servers: [], total: 0, page: 1, total_pages: 1 };
  return {
    status,
    servers: servers.servers,
    total: servers.total,
    page: servers.page,
    total_pages: servers.total_pages,
    search: q,
    sort,
    dir
  };
};

var _page_ts = /*#__PURE__*/Object.freeze({
  __proto__: null,
  load: load
});

export { _page_ts as _ };
//# sourceMappingURL=_page.ts.js-BcyqJYrK.js.map
