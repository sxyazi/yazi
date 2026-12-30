ObjC.import("AppKit")

function run(args) {
	const workspace = $.NSWorkspace.sharedWorkspace
	const folder = $.NSClassFromString("UTType").typeWithIdentifier("public.folder")

	if (args.length) {
		let failure
		const app = args[0] ? $.NSURL.fileURLWithPath(args[0]) : workspace.URLForApplicationWithBundleIdentifier("com.apple.finder")
		workspace.setDefaultApplicationAtURLToOpenContentTypeCompletionHandler(app, folder, error => {
			failure = ObjC.unwrap(error?.localizedDescription) ?? null
		})

		const deadline = Date.now() + 60_000
		while (failure === undefined && Date.now() < deadline)
			$.NSRunLoop.currentRunLoop.runUntilDate($.NSDate.dateWithTimeIntervalSinceNow(0.1))

		if (failure !== null) throw new Error(failure ?? "Timed out changing the folder handler")
		return
	}

	const prefs = $.NSUserDefaults.standardUserDefaults.persistentDomainForName($.NSGlobalDomain)
	return JSON.stringify({
		viewer: ObjC.unwrap(prefs.objectForKey("NSFileViewer")) || null,
		folder: ObjC.unwrap(workspace.URLForApplicationToOpenContentType(folder).path),
	})
}
