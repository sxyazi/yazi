local M = {}

local titles = {
	File = "Choose a file",
	Files = "Choose files",
	Directory = "Choose a directory",
	Directories = "Choose directories",
	Save = "Save as",
	SaveMany = "Choose a directory",
}

local function warn(message) ya.notify { title = titles.Save, content = message, level = "warn", timeout = 5 } end

function M:setup()
	local request = os.getenv("YAZI_DESKTOP")
	if not request or os.getenv("YAZI_LEVEL") ~= "1" then
		return
	end

	if request == "Spot" then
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
		args.value = args.value or title .. ": " .. cx.active.name
		return args
	end)
	if mode == "Save" then
		ya.async(M.save_as, suggested)
	end
end

function M.save_as(suggested)
	while true do
		local input, event = ya.input {
			pos = { "top-center", y = 2, w = 50 },
			title = "Save as:",
			value = suggested,
		}
		if event ~= 1 or input == "" then
			return ya.emit("app:quit", {})
		end

		local url = M.save_target(input)
		if url then
			return M.submit(url)
		end
		suggested = input
	end
end

function M.save_target(input)
	local url = Url(rt.args.entries[1]):join(input)
	local lstat, err = fs.lstat(url)
	if lstat then
		return ya.confirm {
			pos = { "center", w = 60, h = 5 },
			title = ui.Line("Overwrite?"):style(th.confirm.title),
			body = input,
		} and url or nil
	elseif err.kind ~= "NotFound" then
		return warn(tostring(err))
	end
	return url
end

function M.submit(url)
	local code, path = 0, tostring(url.path)
	for _, output in ipairs(rt.args.chooser_files) do
		local data = output.format == "url" and "regular://" .. path or path
		local ok, err = fs.write(Url(output.path), data)
		if not ok then
			ya.err(err)
			code = 2
		end
	end
	ya.emit("app:quit", { code = code })
end

return M
