local Prices = {}

function Prices.price(name)
	if not (name == "sword") then
		return 5
	end
	return 10
end

return Prices
