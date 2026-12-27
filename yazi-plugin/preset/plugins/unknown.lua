local M = {}

function M:spot(job)
	ya.spot_table(
		job,
		ui.Table({
			ui.Row { "Loading..." },
		}):area(ui.Pos { "center", w = 60, h = 20 })
	)
end

return M
