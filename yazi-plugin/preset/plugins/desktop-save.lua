--- @sync entry

local M = {}
M.__index = M

local key = { on = "<Tab>", run = "app:plugin desktop.save", desc = "Toggle Save As focus" }

local function warn(message) ya.notify { title = M.title, content = message, level = "warn", timeout = 5 } end

function M:new(area)
	local row = ui.Layout():constraints({ ui.Constraint.Fill(1), ui.Constraint.Length(3) }):split(area)[2]
	local col = ui.Layout()
		:direction(ui.Layout.HORIZONTAL)
		:constraints({ ui.Constraint.Fill(1), ui.Constraint.Length(60), ui.Constraint.Fill(1) })
		:split(row)[2]
	return setmetatable({ _area = col }, self)
end

function M:setup(title, suggested)
	self.title = title
	self.input = ui.Input { value = suggested, hint = "Filename" }

	Modal:children_add(self, 10)

	km.mgr.rules:insert(1, key)
	self:entry()

	ps.sub("key-input-close", M.on_close)
	ps.sub("ind-input-close", M.on_close)
end

function M:entry()
	if self.input_rule then
		km.input.rules:remove { id = self.input_rule.id }
		self.input_rule = nil
	else
		self.input_rule = km.input.rules:insert(1, key)
	end

	self.input:focus(self.input_rule)
	ui.render()
end

function M:reflow() return { self } end

function M:redraw()
	return {
		ui.Clear(self._area),
		ui.Border(ui.Edge.ALL)
			:area(self._area)
			:set(th.input.border_set)
			:style(self.input_rule and th.input.border or th.mgr.border_style)
			:title(self.title)
			:title(ui.Line(" Press <Tab> to switch focus "):style(th.input.hint):align(ui.Align.CENTER), ui.Edge.BOTTOM),
		self.input:area(self._area:pad(ui.Pad(1, 2, 1, 2))),
	}
end

function M.on_close(args)
	if not M.input_rule then
		return args
	elseif args.submit then
		ps.unsub("key-input-close")
		ps.unsub("ind-input-close")
		ya.async(M.save_as, cx.active.current.cwd, cx.input.alt.value)
	else
		M:entry()
	end
	return args
end

function M.save_as(cwd, input)
	local url = M.save_target(cwd, input)
	if url then
		return M.submit(url)
	end

	ps.sub("key-input-close", M.on_close)
	ps.sub("ind-input-close", M.on_close)
end

function M.save_target(cwd, input)
	if input == "" then
		return warn("Filename cannot be empty")
	elseif not cwd.spec.is_regular then
		return warn("Choose a local directory")
	end

	local url = cwd:join(input)
	local lstat, err = fs.lstat(url)
	if lstat then
		return ya.confirm {
			pos = { "center", w = 60, h = 5 },
			title = "Overwrite?",
			body = input,
		} and url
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
