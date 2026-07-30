const manifest = (() => {
function __memo(fn) {
	let value;
	return () => value ??= (value = fn());
}

return {
	appDir: "_app",
	appPath: "_app",
	assets: new Set(["favicon.png"]),
	mimeTypes: {".png":"image/png"},
	_: {
		client: {start:"_app/immutable/entry/start.dBgwAVz3.js",app:"_app/immutable/entry/app.Ohy3OH1p.js",imports:["_app/immutable/entry/start.dBgwAVz3.js","_app/immutable/chunks/Wl1nwpoZ.js","_app/immutable/chunks/7Hd_P_60.js","_app/immutable/chunks/DXs7Ru0P.js","_app/immutable/chunks/B_9S8a3d.js","_app/immutable/entry/app.Ohy3OH1p.js","_app/immutable/chunks/7Hd_P_60.js","_app/immutable/chunks/DXs7Ru0P.js","_app/immutable/chunks/B_9S8a3d.js"],stylesheets:[],fonts:[],uses_env_dynamic_public:false},
		nodes: [
			__memo(() => import('./nodes/0.js-Cv3BkcdJ.js')),
			__memo(() => import('./nodes/1.js-BjLiJw4d.js')),
			__memo(() => import('./nodes/2.js-BEJkHwmx.js')),
			__memo(() => import('./nodes/3.js-CIICTsIM.js'))
		],
		remotes: {
			
		},
		routes: [
			{
				id: "/",
				pattern: /^\/$/,
				params: [],
				page: { layouts: [0,], errors: [1,], leaf: 2 },
				endpoint: null
			},
			{
				id: "/api/control",
				pattern: /^\/api\/control\/?$/,
				params: [],
				page: null,
				endpoint: __memo(() => import('./entries/endpoints/api/control/_server.ts.js-Da8rPt1P.js'))
			},
			{
				id: "/api/rescan",
				pattern: /^\/api\/rescan\/?$/,
				params: [],
				page: null,
				endpoint: __memo(() => import('./entries/endpoints/api/rescan/_server.ts.js-BkHpjEUq.js'))
			},
			{
				id: "/api/servers/clear",
				pattern: /^\/api\/servers\/clear\/?$/,
				params: [],
				page: null,
				endpoint: __memo(() => import('./entries/endpoints/api/servers/clear/_server.ts.js-Dob0CRtf.js'))
			},
			{
				id: "/api/servers/since",
				pattern: /^\/api\/servers\/since\/?$/,
				params: [],
				page: null,
				endpoint: __memo(() => import('./entries/endpoints/api/servers/since/_server.ts.js-CcvAUXj8.js'))
			},
			{
				id: "/api/servers/[ip]",
				pattern: /^\/api\/servers\/([^/]+?)\/?$/,
				params: [{"name":"ip","optional":false,"rest":false,"chained":false}],
				page: null,
				endpoint: __memo(() => import('./entries/endpoints/api/servers/_ip_/_server.ts.js-C5_SqC-5.js'))
			},
			{
				id: "/api/status",
				pattern: /^\/api\/status\/?$/,
				params: [],
				page: null,
				endpoint: __memo(() => import('./entries/endpoints/api/status/_server.ts.js-CnlAPN-I.js'))
			},
			{
				id: "/server/[ip]",
				pattern: /^\/server\/([^/]+?)\/?$/,
				params: [{"name":"ip","optional":false,"rest":false,"chained":false}],
				page: { layouts: [0,], errors: [1,], leaf: 3 },
				endpoint: null
			}
		],
		prerendered_routes: new Set([]),
		matchers: async () => {
			
			return {  };
		},
		server_assets: {}
	}
}
})();

export { manifest as m };
//# sourceMappingURL=manifest.js-CdNWVnKR.js.map
