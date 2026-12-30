local M = {}

local titles = {
	File = "Choose a file:",
	Files = "Choose files:",
	Directory = "Choose a directory:",
	Directories = "Choose directories:",
	Save = "Save as:",
	SaveMany = "Choose a directory:",
}

function M:setup()
	local request = os.getenv("YAZI_DESKTOP")
	if not request or os.getenv("YAZI_LEVEL") ~= "1" then
		return
	elseif request == "Spot" then
		ya.async(M.setup_spot)
	else
		M.setup_chooser(request)
	end
end

function M.setup_spot()
	local targets = {}
	for _, entry in ipairs(rt.args.entries) do
		local url = Url(entry)
		local route, err = fs.reroute(url)
		if route then
			targets[#targets + 1] = route.url
		elseif err.kind == "Unsupported" then
			targets[#targets + 1] = url
		else
			ya.err(err)
		end
	end
	if targets[1] then
		ya.emit("spot", targets)
	end
end

function M.setup_chooser(request)
	local mode, suggested = request:match("^([^:]+):?(.*)$")
	local title = titles[mode]
	if not title then
		return
	end

	ps.sub("ind-app-title", function(args)
		args.value = args.value or title .. " " .. cx.active.name
		return args
	end)

	if mode == "Save" then
		require(".save"):setup(title, suggested)
	end
end

return M
