
// this file is generated — do not edit it


declare module "svelte/elements" {
	export interface HTMLAttributes<T> {
		'data-sveltekit-keepfocus'?: true | '' | 'off' | undefined | null;
		'data-sveltekit-noscroll'?: true | '' | 'off' | undefined | null;
		'data-sveltekit-preload-code'?:
			| true
			| ''
			| 'eager'
			| 'viewport'
			| 'hover'
			| 'tap'
			| 'off'
			| undefined
			| null;
		'data-sveltekit-preload-data'?: true | '' | 'hover' | 'tap' | 'off' | undefined | null;
		'data-sveltekit-reload'?: true | '' | 'off' | undefined | null;
		'data-sveltekit-replacestate'?: true | '' | 'off' | undefined | null;
	}
}

export {};


declare module "$app/types" {
	type MatcherParam<M> = M extends (param : string) => param is (infer U extends string) ? U : string;

	export interface AppTypes {
		RouteId(): "/" | "/api" | "/api/control" | "/api/rescan" | "/api/servers" | "/api/servers/clear" | "/api/servers/since" | "/api/servers/[ip]" | "/api/status" | "/server" | "/server/[ip]";
		RouteParams(): {
			"/api/servers/[ip]": { ip: string };
			"/server/[ip]": { ip: string }
		};
		LayoutParams(): {
			"/": { ip?: string | undefined };
			"/api": { ip?: string | undefined };
			"/api/control": Record<string, never>;
			"/api/rescan": Record<string, never>;
			"/api/servers": { ip?: string | undefined };
			"/api/servers/clear": Record<string, never>;
			"/api/servers/since": Record<string, never>;
			"/api/servers/[ip]": { ip: string };
			"/api/status": Record<string, never>;
			"/server": { ip?: string | undefined };
			"/server/[ip]": { ip: string }
		};
		Pathname(): "/" | "/api/control" | "/api/rescan" | "/api/servers/clear" | "/api/servers/since" | `/api/servers/${string}` & {} | "/api/status" | `/server/${string}` & {};
		ResolvedPathname(): `${"" | `/${string}`}${ReturnType<AppTypes['Pathname']>}`;
		Asset(): "/favicon.png" | string & {};
	}
}