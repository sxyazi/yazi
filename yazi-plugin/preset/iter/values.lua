local self = ...

if not self._kv then
	self:kv()
end

self._kv = false -- Collect into an array instead of a dictionary in into()
return self:map(function(_, value) return value end)
