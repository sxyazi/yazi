local self = ...

if self._peek ~= self._next then
	local next = self._next
	local values = table.pack(next())

	local function pull(peek)
		local v = values
		if not v then
			return next()
		elseif not peek then
			values = nil
			if self._peek == pull then
				self._peek = false
			end
			if self._next == pull then
				self._next = next
			end
		end
		return table.unpack(v, 1, v.n)
	end

	self._peek, self._next = pull, pull
end

return self:_advance(self._next(true))
