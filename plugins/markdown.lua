local bind = vimacs.keymap.set
for _, name in ipairs({ "markdown", "md", "MarkdownPreview" }) do
  vimacs.commands.add(name, function(args)
    vimacs.core("markdown", { args = args })
  end)
end
bind("normal", "<leader> m p", "markdown")
vimacs.commands.add("markdown_browser", function()
  vimacs.core("markdown", { args = "browser" })
end)
bind("normal", "<leader> m b", "markdown_browser")
for _, mode in ipairs({ "normal", "visual", "insert" }) do
  bind(mode, "f5", "markdown")
  for _, dir in ipairs({ "up", "down" }) do
    bind(mode, "alt-" .. dir, function() vimacs.core("markdown", { args = dir }) end)
  end
end

return {}
