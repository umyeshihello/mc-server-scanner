import { a6 as head, a8 as attr, a4 as escape_html, a9 as ensure_array_like, aa as stringify, ab as unsubscribe_stores, ac as store_get, a5 as getContext } from '../../../../chunks/index.js-Cy2wv3pY.js';
import '../../../../chunks/exports.js-8HOoaa4e.js';
import '../../../../chunks/utils2.js-BQzn9ikS.js';
import '../../../../chunks/utils.js-C_uV9PPW.js';
import '../../../../chunks/root.js-C2f0vk1U.js';
import '../../../../chunks/state.svelte.js-CuHj9Xji.js';

const getStores = () => {
  const stores$1 = getContext("__svelte__");
  return {
    /** @type {typeof page} */
    page: {
      subscribe: stores$1.page.subscribe
    },
    /** @type {typeof navigating} */
    navigating: {
      subscribe: stores$1.navigating.subscribe
    },
    /** @type {typeof updated} */
    updated: stores$1.updated
  };
};
const page = {
  subscribe(fn) {
    const store = getStores().page;
    return store.subscribe(fn);
  }
};
function _page($$renderer, $$props) {
  $$renderer.component(($$renderer2) => {
    var $$store_subs;
    let { data } = $$props;
    let detail = data.detail;
    const ip = () => store_get($$store_subs ??= {}, "$page", page).params.ip;
    function fmtMotd(m) {
      if (!m) return "-";
      return m.replace(/[§&][0-9a-fk-or]/gi, "");
    }
    head("letj8", $$renderer2, ($$renderer3) => {
      $$renderer3.title(($$renderer4) => {
        $$renderer4.push(`<title>Server ${escape_html(ip())} | MC Scanner</title>`);
      });
    });
    $$renderer2.push(`<div class="container svelte-letj8"><a href="/" class="back-link svelte-letj8">← Back to scan</a> `);
    if (detail) {
      $$renderer2.push("<!--[0-->");
      const s = detail.server;
      const history = detail.history ?? [];
      const players = detail.players ?? [];
      $$renderer2.push(`<div class="server-header svelte-letj8"><div class="ip-section svelte-letj8">`);
      if (s.icon) {
        $$renderer2.push("<!--[0-->");
        $$renderer2.push(`<img${attr("src", s.icon)} alt="" class="server-icon-large svelte-letj8"/>`);
      } else {
        $$renderer2.push("<!--[-1-->");
      }
      $$renderer2.push(`<!--]--> <div><h1 class="mono svelte-letj8">${escape_html(s.ip)}:${escape_html(s.port ?? 25565)}</h1> <p class="subtitle svelte-letj8">${escape_html(s.version_name || "Unknown version")}</p></div></div> <div class="header-actions svelte-letj8"><button class="btn-blue svelte-letj8">↻ Refresh</button> <button class="btn-danger svelte-letj8">✕ Delete</button></div></div> <div class="info-grid svelte-letj8"><div class="info-card svelte-letj8"><div class="card-label svelte-letj8">Players</div> <div class="card-value svelte-letj8">${escape_html(s.players_online ?? "?")} / ${escape_html(s.players_max ?? "?")}</div></div> <div class="info-card svelte-letj8"><div class="card-label svelte-letj8">Latency</div> <div class="card-value svelte-letj8">${escape_html(s.latency_ms ? `${s.latency_ms.toFixed(0)}ms` : "-")}</div></div> <div class="info-card svelte-letj8"><div class="card-label svelte-letj8">Protocol</div> <div class="card-value svelte-letj8">${escape_html(s.protocol ?? "-")}</div></div> <div class="info-card svelte-letj8"><div class="card-label svelte-letj8">First Seen</div> <div class="card-value small svelte-letj8">${escape_html(new Date(s.first_seen).toLocaleString())}</div></div> <div class="info-card svelte-letj8"><div class="card-label svelte-letj8">Last Seen</div> <div class="card-value small svelte-letj8">${escape_html(new Date(s.last_seen).toLocaleString())}</div></div></div> `);
      if (s.motd) {
        $$renderer2.push("<!--[0-->");
        $$renderer2.push(`<div class="motd-box svelte-letj8"><div class="section-label svelte-letj8">MOTD</div> <div class="motd-text svelte-letj8">${escape_html(fmtMotd(s.motd))}</div></div>`);
      } else {
        $$renderer2.push("<!--[-1-->");
      }
      $$renderer2.push(`<!--]--> `);
      if (players.length > 0) {
        $$renderer2.push("<!--[0-->");
        $$renderer2.push(`<div class="section svelte-letj8"><div class="section-label svelte-letj8">Online Players (${escape_html(players.length)} sample${escape_html(players.length !== 1 ? "s" : "")})</div> <div class="players-grid svelte-letj8"><!--[-->`);
        const each_array = ensure_array_like(players);
        for (let $$index = 0, $$length = each_array.length; $$index < $$length; $$index++) {
          let p = each_array[$$index];
          $$renderer2.push(`<a${attr("href", `https://namemc.com/profile/${stringify(p.player_uuid)}`)} target="_blank" class="player-badge svelte-letj8"><img${attr("src", `https://crafatar.com/avatars/${stringify(p.player_uuid)}?size=24`)} alt="" class="player-avatar svelte-letj8"/> ${escape_html(p.player_name)}</a>`);
        }
        $$renderer2.push(`<!--]--></div></div>`);
      } else {
        $$renderer2.push("<!--[-1-->");
      }
      $$renderer2.push(`<!--]--> `);
      if (history.length > 0) {
        $$renderer2.push("<!--[0-->");
        $$renderer2.push(`<div class="section svelte-letj8"><div class="section-label svelte-letj8">Scan History (${escape_html(history.length)} scans)</div> <div class="table-wrap svelte-letj8"><table class="svelte-letj8"><thead class="svelte-letj8"><tr><th class="svelte-letj8">Time</th><th class="svelte-letj8">Version</th><th class="svelte-letj8">Players</th><th class="svelte-letj8">Latency</th><th class="svelte-letj8">MOTD (preview)</th></tr></thead><tbody class="svelte-letj8"><!--[-->`);
        const each_array_1 = ensure_array_like(history);
        for (let $$index_1 = 0, $$length = each_array_1.length; $$index_1 < $$length; $$index_1++) {
          let h = each_array_1[$$index_1];
          $$renderer2.push(`<tr class="svelte-letj8"><td class="small svelte-letj8">${escape_html(new Date(h.scanned_at).toLocaleString())}</td><td class="svelte-letj8">${escape_html(h.version_name || "-")}</td><td class="center svelte-letj8">${escape_html(h.players_online ?? "?")}/${escape_html(h.players_max ?? "?")}</td><td class="right svelte-letj8">${escape_html(h.latency_ms ? `${h.latency_ms.toFixed(0)}ms` : "-")}</td><td class="small muted svelte-letj8">${escape_html(fmtMotd(h.motd).slice(0, 60))}</td></tr>`);
        }
        $$renderer2.push(`<!--]--></tbody></table></div></div>`);
      } else {
        $$renderer2.push("<!--[-1-->");
      }
      $$renderer2.push(`<!--]-->`);
    } else {
      $$renderer2.push("<!--[-1-->");
      $$renderer2.push(`<div class="not-found svelte-letj8"><h2 class="svelte-letj8">Server not found</h2> <p>No data for IP <code class="svelte-letj8">${escape_html(ip())}</code> in the database.</p> <button class="btn-blue svelte-letj8">↻ Try scanning it</button></div>`);
    }
    $$renderer2.push(`<!--]--></div>`);
    if ($$store_subs) unsubscribe_stores($$store_subs);
  });
}

export { _page as default };
//# sourceMappingURL=_page.svelte.js-D1kBGr2U.js.map
