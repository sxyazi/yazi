Preview = {
	_id = "preview",
}

Preview.__index = Preview

function Preview:new(area, tab)
	return setmetatable({
		_area = area,
		_tab = tab,
		_folder = tab.preview.folder,
	}, self)
end

function Preview:reflow() return { self } end

function Preview:redraw() return {} end

-- Mouse events
function Preview:click(event, up)
	if up then
		return
	elseif not event.is_left and not event.is_right then
		return
	end

	local y = event.y - self._area.y + 1
	local window = self._folder and self._folder.window or {}
	if window[y] then
		Entity:new(window[y]):click(event, up)
	elseif not up and event.is_left then
		ya.emit("enter", {})
	end
end

function Preview:scroll(event, step) ya.emit("seek", { step }) end

function Preview:touch(event, step) end
