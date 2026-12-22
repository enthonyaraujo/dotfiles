-- Apply only explicit Settings overrides, after the normal Hyprland modules.
local options = {}
for key, value in pairs(require("preferences")) do
    local section, child, field = key:match("^(%w+):([%w_]+):?([%w_]*)$")
    if section and section ~= "display" and section ~= "bind" then
        options[section] = options[section] or {}
        if field == "" then
            options[section][child] = value
        else
            options[section][child] = options[section][child] or {}
            options[section][child][field] = value
        end
    end
end
if next(options) then hl.config(options) end
