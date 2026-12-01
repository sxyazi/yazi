local self = ...

local seen = {}
return self:filter(function(value)
	if value ~= value then
		return true -- NaN never equals itself and cannot be a table key.
	elseif seen[value] then
		return false
	end

	seen[value] = true
	return true
end)
