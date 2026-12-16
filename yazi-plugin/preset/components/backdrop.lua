Backdrop = {
	_id = "backdrop",
}

Backdrop.__index = Backdrop

function Backdrop:new(area) return setmetatable({ _area = area }, self) end

function Backdrop:reflow() return {} end

function Backdrop:redraw()
	return {
		ui.Fill(self._area):style(th.app.overall),
	}
end
