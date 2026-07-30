import { a6 as head, a7 as attr_class, a4 as escape_html, a8 as attr, a9 as ensure_array_like, aa as stringify } from '../../chunks/index.js-Cy2wv3pY.js';
import '../../chunks/utils.js-C_uV9PPW.js';
import '../../chunks/utils2.js-BQzn9ikS.js';

function _page($$renderer, $$props) {
  $$renderer.component(($$renderer2) => {
    let { data } = $$props;
    let search = data.search ?? "";
    let servers = data.servers;
    let total = data.total;
    let page = data.page;
    let total_pages = data.total_pages;
    let sort = data.sort;
    let dir = data.dir;
    let is_running = data.status.is_running;
    let scan_rate = data.status.scan_rate;
    let servers_scanned = data.status.servers_scanned;
    let discovered = data.status.discovered;
    let rate_input = String(scan_rate);
    function sortArrow(col) {
      if (sort !== col) return "";
      return dir === "asc" ? " ▲" : " ▼";
    }
    function fmtMotd(m) {
      if (!m) return "-";
      return m.replace(/[§&][0-9a-fk-or]/gi, "").replace(/<[^>]+>/g, "").slice(0, 80);
    }
    head("1uha8ag", $$renderer2, ($$renderer3) => {
      $$renderer3.title(($$renderer4) => {
        $$renderer4.push(`<title>MC Scanner</title>`);
      });
    });
    $$renderer2.push(`<div class="container svelte-1uha8ag"><h1 class="svelte-1uha8ag">🌍 MC Server Scanner</h1> <div class="controls svelte-1uha8ag"><div class="control-group svelte-1uha8ag"><button${attr_class("btn-toggle svelte-1uha8ag", void 0, { "btn-stop": is_running, "btn-start": !is_running })}>${escape_html(is_running ? "⏹ Stop" : "▶ Start")}</button> <div class="rate-group svelte-1uha8ag"><input type="number"${attr("value", rate_input)} min="100" max="1000000" step="1000" class="svelte-1uha8ag"/> <button class="btn-blue svelte-1uha8ag">Rate</button></div></div> <div class="stats svelte-1uha8ag"><span class="stat svelte-1uha8ag"><span${attr_class("dot svelte-1uha8ag", void 0, { "dot-green": is_running, "dot-red": !is_running })}></span> ${escape_html(is_running ? "Scanning" : "Idle")}</span> <span class="stat svelte-1uha8ag"><b>${escape_html(scan_rate.toLocaleString())}</b> pkts/s</span> <span class="stat svelte-1uha8ag"><b>${escape_html(servers_scanned.toLocaleString())}</b> scanned</span> <span class="stat svelte-1uha8ag"><b>${escape_html(discovered.toLocaleString())}</b> online</span> <span class="stat svelte-1uha8ag"><b>${escape_html(total.toLocaleString())}</b> in DB</span></div></div> <div class="toolbar svelte-1uha8ag"><input type="text" placeholder="Search IP, version, or MOTD..."${attr("value", search)} class="svelte-1uha8ag"/> <button class="btn-blue svelte-1uha8ag">Search</button> <button class="btn-danger svelte-1uha8ag">🗑 Clear All</button></div> <div class="table-wrap svelte-1uha8ag"><table class="svelte-1uha8ag"><thead class="svelte-1uha8ag"><tr><th class="svelte-1uha8ag">Server${escape_html(sortArrow("ip"))}</th><th class="svelte-1uha8ag">Version${escape_html(sortArrow("version_name"))}</th><th class="svelte-1uha8ag">Players${escape_html(sortArrow("players_online"))}</th><th class="svelte-1uha8ag">Latency${escape_html(sortArrow("latency_ms"))}</th><th class="svelte-1uha8ag">Last Seen${escape_html(sortArrow("last_seen"))}</th><th class="svelte-1uha8ag">Actions</th></tr></thead><tbody class="svelte-1uha8ag"><!--[-->`);
    const each_array = ensure_array_like(servers);
    for (let $$index = 0, $$length = each_array.length; $$index < $$length; $$index++) {
      let s = each_array[$$index];
      $$renderer2.push(`<tr class="svelte-1uha8ag"><td class="svelte-1uha8ag"><a${attr("href", `/server/${stringify(s.ip)}`)} class="server-link svelte-1uha8ag">`);
      if (s.icon) {
        $$renderer2.push("<!--[0-->");
        $$renderer2.push(`<img${attr("src", s.icon)} alt="" class="server-icon svelte-1uha8ag"/>`);
      } else {
        $$renderer2.push("<!--[-1-->");
      }
      $$renderer2.push(`<!--]--> <span class="mono svelte-1uha8ag">${escape_html(s.ip)}:${escape_html(s.port ?? 25565)}</span></a> `);
      if (s.motd) {
        $$renderer2.push("<!--[0-->");
        $$renderer2.push(`<div class="motd-line svelte-1uha8ag">${escape_html(fmtMotd(s.motd))}</div>`);
      } else {
        $$renderer2.push("<!--[-1-->");
      }
      $$renderer2.push(`<!--]--></td><td class="svelte-1uha8ag">${escape_html(s.version_name || "-")}</td><td class="center svelte-1uha8ag">${escape_html(s.players_online ?? "?")}/${escape_html(s.players_max ?? "?")}</td><td class="right svelte-1uha8ag">${escape_html(s.latency_ms ? `${s.latency_ms.toFixed(0)}ms` : "-")}</td><td class="right small muted svelte-1uha8ag">${escape_html(new Date(s.last_seen).toLocaleString())}</td><td class="actions svelte-1uha8ag"><button class="btn-sm btn-blue svelte-1uha8ag" title="Rescan">↻</button> <button class="btn-sm btn-danger svelte-1uha8ag" title="Delete">✕</button></td></tr>`);
    }
    $$renderer2.push(`<!--]-->`);
    if (servers.length === 0) {
      $$renderer2.push("<!--[0-->");
      $$renderer2.push(`<tr class="svelte-1uha8ag"><td colspan="6" class="empty svelte-1uha8ag">No servers found.</td></tr>`);
    } else {
      $$renderer2.push("<!--[-1-->");
    }
    $$renderer2.push(`<!--]--></tbody></table></div> `);
    if (total_pages > 1) {
      $$renderer2.push("<!--[0-->");
      $$renderer2.push(`<div class="pagination svelte-1uha8ag">`);
      if (page > 1) {
        $$renderer2.push("<!--[0-->");
        $$renderer2.push(`<button class="page-link svelte-1uha8ag">««</button> <button class="page-link svelte-1uha8ag">«</button>`);
      } else {
        $$renderer2.push("<!--[-1-->");
      }
      $$renderer2.push(`<!--]--> <span class="page-info svelte-1uha8ag">Page ${escape_html(page)} of ${escape_html(total_pages)} (${escape_html(total)} servers)</span> `);
      if (page < total_pages) {
        $$renderer2.push("<!--[0-->");
        $$renderer2.push(`<button class="page-link svelte-1uha8ag">»</button> <button class="page-link svelte-1uha8ag">»»</button>`);
      } else {
        $$renderer2.push("<!--[-1-->");
      }
      $$renderer2.push(`<!--]--></div>`);
    } else {
      $$renderer2.push("<!--[-1-->");
    }
    $$renderer2.push(`<!--]--></div>`);
  });
}

export { _page as default };
//# sourceMappingURL=_page.svelte.js-BF7BlGgV.js.map
