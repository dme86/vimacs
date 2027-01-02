# Plugins and configuration

## Choose a starting profile

**Core** is the editor itself, including buffers, windows, editing, offline help and the plugin manager.
**Core Extras** are optional Lua plugins included with Vimacs. They work offline and update with the editor.
**Git** identifies separately installed code. It can come from our repository or another trusted author.
Profiles only change Core Extras. They leave Git plugins and your own Lua configuration alone.

On a fresh interactive start, choose with the arrow keys and **Enter**.
Press **Esc** for Developer. Later, open **`:setup`** whenever you like. Esc then cancels.
Existing installations with configuration or saved editor state keep their previous defaults.

| Profile | What you get |
| --- | --- |
| Essential | Core with all seven Extras switched off |
| Developer | Tree with fuzzy file search, GitSigns, ToggleTerm, LSP and Mason |
| Complete | Developer plus Org and Markdown |
| Custom | Pick individually from your current selection, initially all off on a fresh start |

## Plugin catalog and versions

Run `:plugins catalog` to browse the offline Core Extras catalog. Use Space to
switch an Extra on or off. The full `:plugins` list also shows Git installations.
A label such as **v0.1.0** refers to that plugin's version, independent of the
editor version in the footer. For a disabled Extra this is the version available
locally. A local Lua override can differ from the shipped version.

Maintainers set each Extra's version in [plugins/catalog.json](../plugins/catalog.json).
Bump only the changed entries, using patch for fixes, minor for features and
major for incompatible releases. A Git repository can publish the same file.
The minimal format is a JSON array with one record per entry file.

```json
[
  {"entry":"plugins/notes.lua","version":"1.2.0"},
  {"entry":"plugins/tasks.lua","version":"0.4.1"}
]
```

Git installations read the catalog from the installed commit. The entry path
must match exactly. Missing, duplicate or invalid version metadata falls back
to a short commit ID such as **@abcdef12**. When restart is required the row
shows the version on disk. Restart to activate it. For versioned plugins, a changed branch triggers a catalog check.
Vimacs compares the version for each registered entry with its installed
version using SemVer precedence. A row such as **v1.0.2 → v1.1.0** means that
Ctrl+U can update that plugin. Equal versions, build metadata changes and
downgrades are skipped, including during bulk updates.

If an installed plugin has no version, Vimacs compares commit IDs until it
installs a valid version. Once versioned, a plugin needs a valid matching
catalog entry to update. A missing or malformed entry reports an error and
leaves the installed code in place. Offline checks retain the last known results.

Checks share a catalog per repository and commit. Public GitHub HTTPS sources
use the commit-specific raw catalog when available. Other Git hosts can require
a temporary shallow fetch. The check never runs the downloaded Lua code.

## Checking version bumps

CI compares pull requests with their base commit and main pushes with the
previous tip. Changing a plugin entry file or the Org loader requires a higher
version for that Extra. The first catalog establishes the baseline. To check a
working tree locally against a main branch that already contains the catalog,
run `VIMACS_PLUGIN_BASE=$(git rev-parse origin/main) cargo test plugin_versions_against_base`.

## What the plugin states mean

Open **`:plugins`**, type a name, select a row and press **Space** to toggle a Core Extra.
Press **?** for the legend, or use `:plugins help` and `:help plugin states`.

| State | Meaning and next step |
| --- | --- |
| Disabled | The code ships with Vimacs. Its commands, shortcuts and hooks are off. Space turns it on without downloading anything. |
| Enabled | Switched on and waiting for first use. Open an Org file or run `:agenda` to load Org. |
| Loaded | The plugin is running in this session. A shell or language server may still be stopped. Space switches the plugin off. |
| Available | A Git source is registered. Enter installs it. |
| Queued / installing | Git work is waiting or in progress. You can keep editing. |
| Restart required | The Git installation changed on disk. Restart to use the new version. |
| Installed / update available | The installed Git revision is active, or a newer version or unversioned commit was found. Ctrl+U updates the selected Git plugin. |
| Failed / load failed | Installation or startup failed. Read the error before retrying. |

Try `:plugins enable org`, run `:agenda`, then `:plugins disable org`. The agenda command disappears.
No notes, settings or plugin files are deleted. Changes are saved in `bundled-plugins.json` beside `init.lua`.
Turning on LSP also enables Mason. Disable LSP first to turn off Mason.
Exit open shells before disabling ToggleTerm and let ongoing Mason installations finish.

## Explore what ships with Vimacs

A plugin adds behavior to the editor. Type `:plugins` and press Enter.
Filter for `tree`. If Disabled, press **Space** first. Then press Enter. The file sidebar opens. Press **q**
while it has focus to close it. You have just used a plugin without installing anything.

| Bundled module | Try it | What it does |
| --- | --- | --- |
| [org](org.md) | `:agenda` | Organize notes, tasks and dates |
| markdown | `:md` | Preview a Markdown document |
| gitsigns | `:gitsigns` | See lines changed since the Git index |
| tree | `:tree` | Browse project files |
| toggleterm | **Ctrl+T** | Open a shell in your project |
| mason | `:mason` | Manage language servers |
| lsp | `:diagnostics` | Inspect messages from a connected server |

## Change a shortcut

Try `:leader ,` and then press **,** **f** **f** to open the file prompt.
Press **Esc** to cancel. Use `:leader space` to restore the default.
For persistent settings, see the [Lua guide](lua-api.md).

`:plugins` lists Core Extras alongside
registered Git plugins. Enter opens the indicated command for a bundled module
or installs a registered plugin. Bundled defaults ship with Vimacs and update
with the editor. No remote catalog is fetched. Register a trusted external
repository with `:plugins add NAME REPO`.

## Lua configuration and plugins

Commands, default keymaps, hooks and plugins run in **one persistent Lua 5.4
runtime**. Rust provides fast text operations, rendering, I/O, PTY sessions and
asynchronous LSP services. The tree, toggleterm, LSP and Mason plugins share the
same public API and module cache.

Try a command immediately with `:lua vimacs.message("Hello")`, load a plugin with
`:luafile /path/to/plugin.lua`, then edit it and use `:reload /path/to/plugin.lua`.
`:reload tree`, `:reload toggleterm`, `:reload lsp` and `:reload mason` update the
bundled modules without rebuilding or restarting. `:reload` reloads your user
configuration. Registered Lua commands are available directly from `:`.

User configuration lives in `~/.config/vimacs/init.lua` (or
`$XDG_CONFIG_HOME/vimacs/init.lua`; `$VIMACS_CONFIG_DIR` overrides the directory).
Place modified bundled plugin files in that directory's `plugins/` folder,
such as `~/.config/vimacs/plugins/mason.lua`, then reload the module.

The [Lua API guide](lua-api.md) documents configuration discovery, commands,
multi-key mappings, buffers, editor events and reload behavior.
[examples/init.lua](../examples/init.lua) is a usable configuration example;
[lua/defaults.lua](../lua/defaults.lua) contains the existing default editor policy.
Embedded Lua files remain available as installation fallbacks.

## Multiple plugins in one repository

Each Git registration has its own name, entry file and installed commit. For a local test,
use a **committed** checkout containing both files on main. Switch off the bundled copies
first to avoid duplicate commands. Replace the absolute path below with your own.

```text
:plugins disable markdown
:plugins disable gitsigns
:plugins add extra-markdown /path/to/vimacs main plugins/markdown.lua
:plugins add extra-gitsigns /path/to/vimacs main plugins/gitsigns.lua
```

Wait for installation and restart. Try `:md` and `:gitsigns`. Run `:plugins update extra-markdown`
to advance just that entry. A Markdown version bump leaves GitSigns on its current commit. Entries with the same repository string and commit share one immutable
checkout. Updating a single entry keeps the previous checkout available for
other entries and running sessions. Older per-plugin installations remain
readable and switch to shared storage on their next update. Cached snapshots
are retained after removal.
The disabled Core Extra row refers only to the bundled copy. Remove the Git copies with
`:plugins remove extra-markdown` and `:plugins remove extra-gitsigns`, restart and re-enable the Extras.
Only install trusted code. Git plugins execute in the editor with your account's permissions.

## Git plugin manager

Open **`:plugins`** and press **Ctrl+A**, or run **`:plugins add`**. Git must be available on PATH.

1. Paste `owner/repo`, an HTTPS GitHub repository URL or a GitHub link to a Lua file such as `https://github.com/owner/repo/blob/main/plugins/notes.lua`.
2. Review the repository, local name, branch and entry file. Select a row with the arrows and press Enter to edit it. A repository defaults to `main` and `plugin.lua`. For branches containing slashes, enter the repository first and edit the branch and file separately.
3. Choose **Trust this repository and install** or cancel with Esc. Vimacs registers the source, fetches the commit in the background and checks the entry path and Lua syntax. Only a successful check promotes a revision. A failed registration can be retried with Enter or removed with `:plugins remove NAME`.
4. Restart Vimacs to run the plugin. A syntax check cannot establish whether a plugin is safe. Plugins run with your account's permissions.

For other Git hosts or a local checkout, specify the name and repository directly:

```text
:plugins add notes https://example.com/you/vimacs-notes.git
```

**`add` registers and installs the plugin explicitly.** Optional arguments select
the branch and repository-relative entry file:
`:plugins add NAME REPO [BRANCH] [ENTRY]` (defaults: `main`, `plugin.lua`).
Installations and updates run in the background and become active **after
restarting Vimacs**. They do not reload the running plugin.

| Action | Command / popup keys |
| --- | --- |
| Open searchable manager | **`:plugins`** |
| Install a registered plugin | **`:plugins install NAME`** or **Enter** on its row |
| Install missing registered plugins | **`:plugins sync`** or **Ctrl+S** |
| Update one installed plugin | **`:plugins update NAME`** or **Ctrl+U** on its row |
| Update all installed plugins | **`:plugins update`** |
| Add from GitHub | **Ctrl+A** or **`:plugins add`** |
| Show storage directory | **`:plugins path`** |
| Show check mode | **`:plugins checks`** |
| Check for plugin updates | **`:plugins check`** or **Ctrl+R** |
| Remove a registration | **`:plugins remove NAME`** |

Type to filter; arrows or Tab select a row, **Ctrl+L** clears the filter, and
**Esc** closes the popup. The title shows the check mode. **`:plugins checks auto`** (default)
runs one background check at each interactive startup. There is no periodic polling.
**`:plugins checks manual`** skips startup checks. Ctrl+R works in either mode.
The footer shows the update count. A red arrow and target version or commit identify
each update in the list. Checks never install updates. `update` without a name checks all installed
plugins and applies eligible updates. `sync` installs only missing
plugins. Removal takes effect after restart and retains cached snapshots.

Run `:plugins path` to see the active storage directory. Its `manifest.json`
records the check mode, sources, entry paths, versions and installed commits.
Shared snapshots live under `packages/.repo-<repository hash>/<commit>/`.
The storage directory defaults to the following locations.

- macOS: `~/Library/Application Support/Vimacs/plugins`.
- Linux: `${XDG_DATA_HOME:-~/.local/share}/vimacs/plugins`.
- Set **`VIMACS_PLUGIN_HOME`** to an absolute directory to override that location.

At startup, installed entries load alphabetically in the shared Lua interpreter,
after bundled plugins/defaults and before `init.lua`, so user configuration can
override them. A repository's `plugin.lua` must use the **Vimacs Lua API**;
Neovim plugins are not automatically compatible. Namespaced helper modules can
live under `lua/`, for example `lua/notes/helpers.lua` loaded with
`require("notes.helpers")`. Configuration-directory Lua modules have priority.
This version does not manage plugin dependencies or build hooks. See the
[managed plugin API and repository layout](lua-api.md#managed-git-plugins)
for authoring details.
