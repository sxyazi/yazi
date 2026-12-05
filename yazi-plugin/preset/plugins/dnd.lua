local M = {
	_drag = {},
	_pending = {},
}

local function date() return os.date("%Y-%m-%d %H-%M-%S") end

local function selected()
	local s = cx.tab.selected
	local list, drag = {}, {}
	for i, f in ipairs(#s > 0 and s or { cx.tab.current.hovered }) do
		local path = tostring(f.path)
		local name = not f.url.spec.is_local and f.name

		list[i] = "file://" .. ya.percent_encode(name and path .. "/" .. name or path)
		drag[i] = { url = f.url, lstat = f.lstat }
	end
	return list, drag
end

--- Drag
function M:drag_offer()
	local list, drag = selected()
	self._drag = drag

	if #list == 0 then
		return false
	end

	local icon = string.format("%d selected file(s)", #list)
	rt.tty:queue("AgreeDrag", { type = "either", mimes = { "text/uri-list" } })
	rt.tty:queue("PresentDrag", { idx = 0, data = table.concat(list, "\r\n") })
	rt.tty:queue("PresentDragIcon", { format = 0, opacity = 0, width = 6, height = 4, data = icon })
	rt.tty:queue("StartDrag", {})
	rt.tty:flush()
	return true
end

function M:drag_finish(event)
	if self._task then
		self._worker:abort()

		if event.error then
			self._task:fail(event.error.desc == "" and event.error.name or event.error.desc)
		else
			self._task:cancel()
		end
	end

	if self._task and event.op == "move" then
		ya.async(function(drag)
			ya.iter(drag)
				:filter(function(item) return item.sent end)
				:map(function(item) return item.url end)
				:each(fs.remove_file)
		end, self._drag)
	end

	self._task, self._worker = nil, nil
	self._drag, self._pending = {}, {}
end

function M:drag_remote(idx)
	local drag = self._drag
	if #drag == 0 then
		return
	end

	if self._task then
		self._task:progress { total = 1 }
	end

	self._pending[#self._pending + 1] = idx
	if #self._pending > 1 then
		return
	end

	self._worker = ya.async(function()
		if not self._task then
			self._task = ya.task("custom", { scope = rt.scope() }):name("Drag files"):spawn()
			self._task:progress { total = #self._pending }
		end

		if self._drag ~= drag then
			self._task:cancel()
			self._task = nil
			return
		end

		for _, i in ipairs(self._pending) do
			local item = drag[i]
			if not item then
				return self:drag_remote_fail("File #" .. i .. ": Invalid file index")
			end

			local ok
			if item.lstat.is_link then
				ok = self:drag_remote_link(item, i)
			elseif item.lstat.is_file then
				ok = self:drag_remote_file(item, i)
			else
				ok = self:drag_remote_fail(item.url .. ": Not a regular file")
			end

			if not ok then
				return
			end
		end

		self._pending = {}
	end)
end

function M:drag_remote_file(item, idx)
	local ok, err = pcall(function()
		local file <close> = assert(fs.access():read(true):open(item.url))
		assert(assert(file:stat()).is_file, "Not a regular file")

		while true do
			local chunk = assert(file:read_chunk(49152))

			rt.tty:queue("PresentDragFile", { idx = idx, ent = 0, dir = 0, kind = 0, data = chunk })
			rt.tty:flush()

			if chunk == "" then
				break
			end
		end
	end)

	if ok then
		item.sent = true
		self._task:progress { succeeded = 1 }
		return true
	end

	self:drag_remote_fail(string.format("%s: %s", item.url, err))
end

function M:drag_remote_link(item, idx)
	local ok, err = pcall(function()
		local target = tostring(assert(fs.read_link(item.url)))
		rt.tty:queue("PresentDragFile", { idx = idx, ent = 0, dir = 0, kind = 1, data = target })
		rt.tty:queue("PresentDragFile", { idx = idx, ent = 0, dir = 0, kind = 1, data = "" })
		rt.tty:flush()
	end)

	if ok then
		item.sent = true
		self._task:progress { succeeded = 1 }
		return true
	end

	self:drag_remote_fail(string.format("%s: %s", item.url, err))
end

function M:drag_remote_fail(err)
	self._task:progress { failed = 1 }
	self:drag_finish { error = { desc = err } }

	rt.tty:queue("AbortDrag", {})
	rt.tty:flush()
end

--- Drop
function M.drop_ready(op, idx)
	if idx and op ~= "reject" then
		rt.tty:queue("ReadDrop", { type = "mime", idx = idx })
	else
		rt.tty:queue("FinishDrop", { type = "reject" })
	end
end

function M.drop(op, mime, event)
	if mime == "text/uri-list" and event.kind == 1 then
		return M.drop_remote(op, event.idx, event.data)
	end

	rt.tty:queue("FinishDrop", { type = op })
	M.drop_local(op, mime, event.data)
end

function M.drop_local(op, mime, data)
	cx.tasks.behavior:reset()

	if mime == "image/png" then
		return M.drop_local_png(data)
	elseif mime ~= "text/uri-list" then
		return
	end

	for uri in data:gmatch("[^\r\n]+") do
		if uri:sub(1, 7) == "file://" then
			M.drop_local_uri(op, ya.percent_decode(uri:sub(8)))
		elseif uri:match("^https?://") then
			M.drop_local_http(uri)
		elseif uri:sub(1, 5) == "data:" then
			M.drop_local_data(uri)
		end
	end
end

function M.drop_remote(op, mime, data)
	local cwd, partial = cx.tab.current.cwd

	local function receive()
		local uris = ya.iter(data:gmatch("[^\r\n]+")):filter(function(uri) return uri:sub(1, 1) ~= "#" end)
		assert(uris:peek(), "No files were dropped")

		for idx, uri in uris:enumerate() do
			local name = fs.safename(ya.percent_decode(uri:match("^file://.*/([^/]+)$") or ""))
			assert(name, "Invalid file URI")

			local dst, file = cwd:join(name)
			local ok, err = rt.term.read_drop(mime, idx, function(kind, batch)
				if kind == "link" then
					return assert(fs.unique_with(dst, function(u) return fs.symlink_file(u, batch) end))
				elseif not file then
					file = assert(fs.unique_file(dst))
					partial = file.url
				end
				assert(file:write_all(batch))
			end)

			local file <close> = file
			if file then
				local ok2, err2 = file:shutdown()
				ok, err = ok and ok2, err or err2
			end

			assert(ok, err)
			partial = nil
		end
	end

	ya.async(function()
		local ok, err
		local task = ya.task("custom", { pool = "plugin", scope = rt.scope() }):name("Drop files"):spawn()
		if task:acquire() then
			ok, err = pcall(receive)
		end

		if partial then
			fs.remove_file(partial)
		end
		rt.tty:queue("FinishDrop", { type = ok and op or "reject" })
		rt.tty:flush()

		if ok then
			task:succeed()
		elseif ok == false then
			task:fail(tostring(err))
		end
	end)
end

function M.drop_local_uri(op, path)
	local from = Url(path)
	if from.name then
		local to = cx.tab.current.cwd:join(from.name)
		ya.async(function() ya.task(op, { from = from, to = to }):spawn() end)
	end
end

function M.drop_local_http(url)
	local name = fs.safename(ya.percent_decode(url:match(".*/([^/?#]+)") or "")) or date()
	local to = cx.tab.current.cwd:join(name)

	ya.async(function()
		local task = ya.task("custom", { pool = "plugin", scope = rt.scope() }):name("Drop " .. name):spawn()
		if not task:acquire() then
			return
		end

		local session <close> = ya.http("GET", url):start()
		local resp, err = session:finish()
		if not resp then
			return task:fail(tostring(err))
		elseif resp.status < 200 or resp.status >= 300 then
			return task:fail("HTTP " .. resp.status .. " while downloading " .. url)
		end

		local file <close>, err = fs.unique_file(to)
		if not file then
			return task:fail(tostring(err))
		end

		local ok, err = resp:write(file)
		if ok then
			task:succeed { file.url }
		else
			task:fail(tostring(err))
		end
	end)
end

function M.drop_local_data(uri)
	local meta, data = uri:match("^data:([^,]*),(.*)$")
	if not data then
		return
	end

	meta = meta:lower()
	local ext = require("clipboard").mime_ext(meta:match("^[^;]*"))
	local to = cx.tab.current.cwd:join(date() .. "." .. ext)

	ya.async(function()
		local task = ya.task("custom", { pool = "plugin", scope = rt.scope() }):name("Drop data"):spawn()
		if not task:acquire() then
			return
		end

		data = ya.percent_decode(data)
		if meta:sub(-7) == ";base64" then
			local err
			data, err = ya.base64_decode(data)
			if not data then
				return task:fail(tostring(err))
			end
		end

		local file <close>, err = fs.unique_file(to)
		if not file then
			return task:fail(tostring(err))
		end

		local ok, err = file:write_all(data)
		if ok then
			ok, err = file:flush()
		end
		if ok then
			task:succeed { file.url }
		else
			task:fail(tostring(err))
		end
	end)
end

function M.drop_local_png(data)
	local to = cx.tab.current.cwd:join(date() .. ".png")
	ya.async(function()
		local task = ya.task("custom", { pool = "plugin", scope = rt.scope() }):name("Drop image"):spawn()
		if not task:acquire() then
			return
		end

		local file <close>, err = fs.unique_file(to)
		if not file then
			return task:fail(tostring(err))
		end

		local ok, err = file:write_all(data)
		if ok then
			ok, err = file:flush()
		end
		if ok then
			task:succeed { file.url }
		else
			task:fail(tostring(err))
		end
	end)
end

return M
