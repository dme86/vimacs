local bind = vimacs.keymap.set
-- Keep the Org parser off the startup path.
local function org(args)
  vimacs.plugins.load("org")
  assert(vimacs.commands.run("org-action",args))
end
vimacs.commands.add("org",org)
for name,key in pairs({agenda="a",capture="c",todo="t",deadline="d",schedule="s"}) do
  local command_name=(name=="agenda" or name=="capture") and name or "org-"..name
  vimacs.commands.add(command_name,function(args) org(name.." "..args) end)
  bind("normal","<leader> o "..key,command_name)
end
for _,event in ipairs({"buffer_open","buffer_saved"}) do
  vimacs.hooks.add(event,"org-loader",function(e)
    if e.path and e.path:lower():match("%.org$") then org("refresh "..e.id) end
  end)
end

return {}
