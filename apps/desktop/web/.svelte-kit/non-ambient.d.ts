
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
		RouteId(): "/";
		RouteParams(): {
			
		};
		LayoutParams(): {
			"/": Record<string, never>
		};
		Pathname(): "/";
		ResolvedPathname(): `${"" | `/${string}`}${ReturnType<AppTypes['Pathname']>}`;
		Asset(): "/icons/about.png" | "/icons/addtag-byte.png" | "/icons/addtag-bytearray.png" | "/icons/addtag-compound.png" | "/icons/addtag-double.png" | "/icons/addtag-float.png" | "/icons/addtag-int.png" | "/icons/addtag-intarray.png" | "/icons/addtag-list.png" | "/icons/addtag-long.png" | "/icons/addtag-longarray.png" | "/icons/addtag-short.png" | "/icons/addtag-string.png" | "/icons/block.png" | "/icons/box.png" | "/icons/document-attribute-b.png" | "/icons/document-attribute-d.png" | "/icons/document-attribute-f.png" | "/icons/document-attribute-i.png" | "/icons/document-attribute-l.png" | "/icons/document-attribute-s.png" | "/icons/edit-code-i.png" | "/icons/edit-code-l.png" | "/icons/edit-code-s.png" | "/icons/edit-code.png" | "/icons/edit-list.png" | "/icons/edit-small-caps.png" | "/icons/folder.png" | "/icons/map.png" | "/icons/menu-about.png" | "/icons/menu-copy.png" | "/icons/menu-cut.png" | "/icons/menu-delete.png" | "/icons/menu-editvalue.png" | "/icons/menu-exit.png" | "/icons/menu-find.png" | "/icons/menu-findnext.png" | "/icons/menu-movedown.png" | "/icons/menu-moveup.png" | "/icons/menu-open.png" | "/icons/menu-openfolder.png" | "/icons/menu-paste.png" | "/icons/menu-refresh.png" | "/icons/menu-rename.png" | "/icons/menu-save.png" | "/icons/question-white.png" | "/icons/tb-copy.png" | "/icons/tb-cut.png" | "/icons/tb-delete.png" | "/icons/tb-edit.png" | "/icons/tb-findnext.png" | "/icons/tb-open.png" | "/icons/tb-openfolder.png" | "/icons/tb-paste.png" | "/icons/tb-refresh.png" | "/icons/tb-rename.png" | "/icons/tb-save.png" | "/icons/wooden-box.png" | string & {};
	}
}