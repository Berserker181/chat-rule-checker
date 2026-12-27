-- The changes that fix a problem. The checker program says what to change, and this makes the new text itself, so
-- that what is written is exactly what was shown.

local Fixes = {}

-- `start` and `end` are where the old text begins and ends, in bytes, counted from 0.
export type Edit = { start: number, ["end"]: number, old: string, text: string, line: number }

-- Returns the fixed text, or nil if the edits don't fit this text.
function Fixes.apply(source: string, edits: { Edit }): string?
	local ordered = table.clone(edits)
	table.sort(ordered, function(a, b)
		return a.start < b.start
	end)
	local parts, done = {}, 0
	for _, edit in ordered do
		if edit.start < done or edit.start > #source or string.sub(source, edit.start + 1, edit["end"]) ~= edit.old or edit["end"] ~= edit.start + #edit.old then
			return nil
		end
		table.insert(parts, string.sub(source, done + 1, edit.start))
		table.insert(parts, edit.text)
		done = edit["end"]
	end
	table.insert(parts, string.sub(source, done + 1))
	return table.concat(parts)
end

local function trim(text: string): string
	return (string.gsub(text, "^%s*(.-)%s*$", "%1"))
end

-- The first lines, and how many more there are.
local function cut(text: string, most: number): string
	local lines = string.split(text, "\n")
	if #lines <= most + 1 then
		return text
	end
	return `{table.concat(lines, "\n", 1, most)}\n... and {#lines - most} more lines`
end

-- The same changes in words. With `most`, long ones are shown up to that line.
function Fixes.preview(edits: { Edit }, most: number?): string
	local parts = {}
	for _, edit in edits do
		local text, old = trim(edit.text), edit.old
		if most then
			text, old = cut(text, most), cut(old, most)
		end
		table.insert(parts, if edit.old == "" then `Line {edit.line}: add this\n{text}` else `Line {edit.line}: change this\n{old}\nto this\n{text}`)
	end
	return table.concat(parts, "\n\n")
end

return Fixes
