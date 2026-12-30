Progress = {
	_id = "progress",
}

Progress.__index = Progress

function Progress:new(area, offset)
	local me = setmetatable({ _area = area, _offset = offset }, self)
	if offset then
		me:layout()
	end
	return me
end

function Progress:layout()
	local width = self._area.w - self._offset - 1

	self._area = ui.Rect {
		x = math.max(0, width - 20),
		y = self._area.y,
		w = ya.clamp(0, width, 20),
		h = math.min(1, self._area.h),
	}
end

function Progress:reflow() return { self } end

function Progress:redraw()
	local summary = cx.tasks.summary
	if summary.total_tasks == 0 then
		return {}
	end

	local style = summary.failed_tasks == 0 and th.status.progress_normal or th.status.progress_error
	local percent = summary.percent
	local left = summary.total_tasks - summary.succeeded_tasks
	local label = percent and string.format("%3d%%, %d left", percent // 1, left) or string.format("%d left", left)

	return {
		ui.Clear(self._area),
		ui.Gauge()
			:area(self._area)
			:gauge_style(style)
			:percent(percent or 0)
			:label(ui.Span(label):style(th.status.progress_label)),
	}
end
