--   ▄▄▄  ▄▄▄   ▄▄▄       ▄▄▄▄▄▄     ▄▄▄▄▄▄     ▄▄▄         ▄▄       ▄▄     ▄▄▄   ▄▄▄▄▄▄   
--  █▀██  ██   █▀██  ██  █▀██▀▀▀█▄  █▀██▀▀▀█▄  ▀██▀       ▄█▀▀█▄     ██▄   ██▀   █▀██▀▀██  
--    ██  ██     ██  ██    ██▄▄▄█▀    ██▄▄▄█▀   ██        ██  ██     ███▄  ██      ██   ██ 
--    ██████     ██  ██    ██▀▀▀      ██▀▀█▄    ██        ██▀▀██     ██ ▀█▄██      ██   ██ 
--    ██  ██     ██  ██  ▄ ██       ▄ ██  ██    ██      ▄ ██  ██     ██   ▀██    ▄ ██   ██ 
--  ▀██▀  ▀██▄   ▀█████▄ ▀██▀       ▀██▀  ▀██▀ ████████ ▀██▀  ▀█▄█ ▀██▀    ██    ▀██▀███▀  
--               ▄   ██                                                                    
--               ▀████▀                                                                    

-- Hyprland Lua Configuration
-- Modules are loaded with require()

require("monitors")
require("my_programs")
require("environmentvariables")
require("lookandfell")
-- Use the system GPU by default. For NVIDIA, run switcherooctl launch <command>.
require("input_keybinds")
require("window_workspace")
require("desktop")
