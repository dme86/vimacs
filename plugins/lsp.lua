-- LSP navigation keymaps. Language-specific server/installer policy is
-- centralized in plugins/mason.lua (loaded as vimacs.mason by the Rust host).

local M = {
  keys = {
    ["gd"] = "definition",
    ["K"] = "hover",
    ["gr"] = "references",
    ["gi"] = "implementation",
    ["gD"] = "peek",
    ["<leader> c r"] = "rename",
    ["<leader> c a"] = "actions",
  },
}

function M.server_for(extension)
  return require("vimacs.mason").server_for(extension)
end

function M.binding(keys)
  return M.keys[keys]
end

for _, action in ipairs({ "definition", "hover", "references", "implementation", "peek", "rename", "actions" }) do
  vimacs.commands.add("lsp-" .. action, function()
    vimacs.core("lsp", { action = action })
  end)
end
for keys, action in pairs(M.keys) do
  -- Multi-key normal-mode sequences use the public, space-separated notation.
  local sequence = keys:gsub("^g(.)$", "g %1")
  vimacs.keymap.set("normal", sequence, "lsp-" .. action)
end

vimacs.commands.add("signature", function(args)
  vimacs.core("signature", { args = args })
end)
vimacs.keymap.set("insert", "ctrl-k", "signature")

for _,name in ipairs({"diagnostics","diagnostic_next","diagnostic_previous","diagnostic_line"}) do
  vimacs.commands.add(name,function(_,ctx) vimacs.core(name,ctx) end)
end
for keys,name in pairs({
  ["] d"]="diagnostic_next", ["[ d"]="diagnostic_previous",
  ["g l"]="diagnostic_line", ["<leader> l d"]="diagnostics",
}) do vimacs.keymap.set("normal",keys,name) end

return M
