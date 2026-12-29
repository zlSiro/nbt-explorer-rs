export const manifest = (() => {
function __memo(fn) {
	let value;
	return () => value ??= (value = fn());
}

return {
	appDir: "_app",
	appPath: "_app",
	assets: new Set(["icons/about.png","icons/addtag-byte.png","icons/addtag-bytearray.png","icons/addtag-compound.png","icons/addtag-double.png","icons/addtag-float.png","icons/addtag-int.png","icons/addtag-intarray.png","icons/addtag-list.png","icons/addtag-long.png","icons/addtag-longarray.png","icons/addtag-short.png","icons/addtag-string.png","icons/block.png","icons/box.png","icons/document-attribute-b.png","icons/document-attribute-d.png","icons/document-attribute-f.png","icons/document-attribute-i.png","icons/document-attribute-l.png","icons/document-attribute-s.png","icons/edit-code-i.png","icons/edit-code-l.png","icons/edit-code-s.png","icons/edit-code.png","icons/edit-list.png","icons/edit-small-caps.png","icons/folder.png","icons/map.png","icons/menu-about.png","icons/menu-copy.png","icons/menu-cut.png","icons/menu-delete.png","icons/menu-editvalue.png","icons/menu-exit.png","icons/menu-find.png","icons/menu-findnext.png","icons/menu-movedown.png","icons/menu-moveup.png","icons/menu-open.png","icons/menu-openfolder.png","icons/menu-paste.png","icons/menu-refresh.png","icons/menu-rename.png","icons/menu-save.png","icons/question-white.png","icons/tb-copy.png","icons/tb-cut.png","icons/tb-delete.png","icons/tb-edit.png","icons/tb-findnext.png","icons/tb-open.png","icons/tb-openfolder.png","icons/tb-paste.png","icons/tb-refresh.png","icons/tb-rename.png","icons/tb-save.png","icons/wooden-box.png"]),
	mimeTypes: {".png":"image/png"},
	_: {
		client: {start:"_app/immutable/entry/start.GmPmggCZ.js",app:"_app/immutable/entry/app.1Vytwj4F.js",imports:["_app/immutable/entry/start.GmPmggCZ.js","_app/immutable/chunks/O1nPUwts.js","_app/immutable/chunks/D0IlrAOg.js","_app/immutable/entry/app.1Vytwj4F.js","_app/immutable/chunks/D0IlrAOg.js","_app/immutable/chunks/bDL1Kuj4.js"],stylesheets:[],fonts:[],uses_env_dynamic_public:false},
		nodes: [
			__memo(() => import('./nodes/0.js')),
			__memo(() => import('./nodes/1.js')),
			__memo(() => import('./nodes/2.js'))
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
