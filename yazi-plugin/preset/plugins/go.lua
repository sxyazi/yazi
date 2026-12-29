local M = {}

function M:provide(job)
	if job.op == "Capabilities" then
		return { reroute = 3 }
	elseif job.op == "Reroute" then
		local path = job.url.path
		local target = fs.clean_url(Url(path.is_absolute and "regular://" .. path or tostring(path)))

		local route, err = fs.reroute(target)
		if err and err.kind == "Unsupported" then
			local stat, e = fs.stat(target)
			route, err = stat and { url = target, reveal = stat.is_file }, e
		end

		if err then
			return { url = Url("error://boot//" .. err) }
		elseif job.url.spec.domain == "reveal" then
			route.reveal = true
		end

		return route
	elseif job.op == "Revalidate" then
		return nil
	elseif job.op == "ReadDir" then
		return ya.co(function()
			while true do
				ya.sleep(1000)
			end
		end)
	end

	return false, Err("go:// does not support %s", job.op)
end

return M
