local self, other = ...
local is_error = Error.is

if getmetatable(other) ~= getmetatable(self) then
	other = ya.iter(select(2, ...))
end

assert(self ~= other, "cannot chain an iterator with itself")
self._closing[#self._closing + 1] = other

local next, pull = self._next
local function step(...)
	local value, err = ...
	if value ~= nil or (err and self._fallible and is_error(err)) then
		return ...
	end

	pull = other._next
	return pull()
end

pull = function() return step(next()) end
self._next = function() return pull() end

return self, nil, nil, self
