//! Real local Git repositories exercise installation, startup loading and update
//! notifications together without network access or the user's plugin state.
use super::*;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) struct Project(pub(super) PathBuf);

impl Project {
    pub(super) fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = env::temp_dir().join(format!(
            "vimacs-managed-plugin-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&root).unwrap();
        let project = Self(root);
        project.git(&["init", "--initial-branch=main", "work"]);
        project.git(&["init", "--bare", "--initial-branch=main", "remote.git"]);
        project.git(&["-C", "work", "config", "user.name", "Vimacs Tests"]);
        project.git(&[
            "-C",
            "work",
            "config",
            "user.email",
            "vimacs-tests@example.invalid",
        ]);
        std::fs::create_dir_all(project.0.join("config")).unwrap();
        std::fs::write(
            project.0.join("config/init.lua"),
            "vimacs.state.config_saw_plugin = vimacs.state.managed_version\n",
        )
        .unwrap();
        project
    }

    pub(super) fn git(&self, args: &[&str]) {
        let result = Command::new("git")
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "commit.gpgSign=false",
            ])
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    pub(super) fn publish(&self, version: u32) {
        std::fs::write(self.0.join("work/plugin.lua"), format!(
            "vimacs.state.managed_version = {version}\nvimacs.commands.add('managed_hello', function() vimacs.message('version {version}') end)\n"
        )).unwrap();
        self.git(&["-C", "work", "add", "plugin.lua"]);
        self.git(&[
            "-C",
            "work",
            "commit",
            "-m",
            &format!("plugin version {version}"),
        ]);
        self.git(&[
            "-C",
            "work",
            "push",
            self.0.join("remote.git").to_str().unwrap(),
            "main",
        ]);
    }

    fn editor(&self) -> Editor {
        let runtime = LuaRuntime::with_config_dir(&self.0, self.0.join("config")).unwrap();
        let mut editor = Editor::with_runtime(Document::from_text("unchanged buffer"), runtime);
        editor.managed_plugins = plugin_manager::Manager::new(self.0.join("managed"));
        editor.screen.size = Some((120, 24));
        editor
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn finish(editor: &mut Editor) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        editor.poll_plugins();
        if !editor.managed_plugins.is_busy() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "plugin work did not finish: {}",
            editor.message
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    editor.poll_plugins();
}

#[test]
fn git_plugin_lifecycle_keeps_running_version_until_restart_and_reports_updates() {
    let project = Project::new();
    project.publish(1);
    let mut editor = project.editor();
    editor.command(&format!(
        "plugins add demo {}",
        project.0.join("remote.git").display()
    ));
    finish(&mut editor);
    assert!(editor.plugin_restart_required, "{}", editor.message);
    assert!(
        editor.managed_plugins.installed().is_empty(),
        "a new install must not execute in an existing VM"
    );
    drop(editor);

    let mut editor = project.editor();
    editor.load_lua_config();
    assert!(
        editor.plugin_load_errors.is_empty(),
        "{:?}",
        editor.plugin_load_errors
    );
    editor.command("managed_hello");
    assert_eq!(editor.message, "version 1");
    editor.command("lua assert(vimacs.state.config_saw_plugin == 1); assert(vimacs.plugins.list()[1].name == 'demo')");
    assert!(
        !editor.message.starts_with("Lua error"),
        "{}",
        editor.message
    );
    let running_sha = editor.managed_plugins.installed()[0].sha.clone();

    project.publish(2);
    editor.command("plugins checks manual");
    editor.managed_plugins.check_on_start();
    assert!(!editor.managed_plugins.is_busy());
    editor.command("plugins check");
    finish(&mut editor);
    assert_eq!(
        editor.managed_plugins.update_count(),
        1,
        "{}",
        editor.message
    );
    assert!(editor.plugin_status_hint().contains("↑1"));
    assert!(editor.message.contains("update"), "{}", editor.message);
    editor.command("managed_hello");
    assert_eq!(editor.message, "version 1");
    editor.command("plugins update demo");
    finish(&mut editor);
    assert!(editor.plugin_restart_required);
    assert_eq!(editor.managed_plugins.installed()[0].sha, running_sha);
    editor.command("managed_hello");
    assert_eq!(editor.message, "version 1");
    drop(editor);

    let mut editor = project.editor();
    editor.load_lua_config();
    assert!(
        editor.plugin_load_errors.is_empty(),
        "{:?}",
        editor.plugin_load_errors
    );
    editor.command("managed_hello");
    assert_eq!(editor.message, "version 2");
    assert_ne!(editor.managed_plugins.installed()[0].sha, running_sha);
    editor.command("plugins remove demo");
    editor.command("managed_hello");
    assert_eq!(
        editor.message, "version 2",
        "removal must not unload live callbacks"
    );
    drop(editor);

    let mut editor = project.editor();
    editor.load_lua_config();
    assert!(editor.managed_plugins.installed().is_empty());
    editor.command("managed_hello");
    assert!(editor.message.contains("Unknown command"));
    assert_eq!(editor.doc.lsp_text(), "unchanged buffer");
}

#[test]
fn core_extras_from_one_git_repo_have_independent_versions() {
    let p = Project::new();
    let dir = p.0.join("work/plugins");
    std::fs::create_dir(&dir).unwrap();
    let catalog = dir.join("catalog.json");
    std::fs::write(&catalog,r#"[{"entry":"plugins/markdown.lua","version":"1.0.2"},{"entry":"plugins/gitsigns.lua","version":"2.1.0"}]"#).unwrap();
    std::fs::write(
        dir.join("markdown.lua"),
        include_str!("../plugins/markdown.lua"),
    )
    .unwrap();
    std::fs::write(
        dir.join("gitsigns.lua"),
        include_str!("../plugins/gitsigns.lua"),
    )
    .unwrap();
    p.git(&["-C", "work", "add", "plugins"]);
    p.publish(1);
    let mut e = p.editor();
    e.command("plugins profile essential");
    for name in ["markdown", "gitsigns"] {
        e.command(&format!(
            "plugins add extra-{name} {} main plugins/{name}.lua",
            p.0.join("remote.git").display()
        ));
        finish(&mut e);
        assert!(e.plugin_restart_required, "{}", e.message);
    }
    drop(e);
    let mut e = p.editor();
    e.load_lua_config();
    assert!(
        e.plugin_load_errors.is_empty(),
        "{:?}",
        e.plugin_load_errors
    );
    let commands = e.lua.command_names().unwrap();
    for cmd in ["md", "gitsigns"] {
        assert!(commands.iter().any(|c| c == cmd), "{}", e.message);
    }
    let installed = e.managed_plugins.installed();
    assert_eq!(installed.len(), 2);
    assert_eq!(installed[0].root, installed[1].root);
    e.command("plugins");
    let rows = e.plugin_view(100).unwrap().matches;
    assert!(rows
        .iter()
        .any(|r| r.contains("extra-markdown") && r.contains("v1.0.2")));
    e.command("plugins catalog");
    let rows = e.plugin_view(100).unwrap().matches;
    assert_eq!(rows.len(), profiles::CATALOG.len());
    assert!(rows.iter().all(|r| r.contains("core extra")));
    let old = installed[0].sha.clone();
    std::fs::write(p.0.join("work/README.md"), "docs only").unwrap();
    p.git(&["-C", "work", "add", "README.md"]);
    p.git(&["-C", "work", "commit", "-m", "docs"]);
    p.git(&[
        "-C",
        "work",
        "push",
        p.0.join("remote.git").to_str().unwrap(),
        "main",
    ]);
    e.command("plugins check");
    finish(&mut e);
    assert_eq!(e.managed_plugins.update_count(), 0, "{}", e.message);
    e.command("plugins update");
    finish(&mut e);
    assert!(!e.plugin_restart_required);
    assert!(p
        .editor()
        .managed_plugins
        .installed()
        .iter()
        .all(|plugin| plugin.sha == old));
    std::fs::write(&catalog,r#"[{"entry":"plugins/markdown.lua","version":"1.1.0"},{"entry":"plugins/gitsigns.lua","version":"2.1.0"}]"#).unwrap();
    std::fs::write(
        dir.join("markdown.lua"),
        format!(
            "vimacs.commands.add('newmd',function() end)\n{}",
            include_str!("../plugins/markdown.lua")
        ),
    )
    .unwrap();
    p.git(&["-C", "work", "add", "plugins"]);
    p.publish(2);
    e.command("plugins check");
    finish(&mut e);
    assert_eq!(e.managed_plugins.update_count(), 1, "{}", e.message);
    e.command("plugins");
    assert!(e
        .plugin_view(100)
        .unwrap()
        .matches
        .iter()
        .any(|r| r.contains("v1.0.2 → v1.1.0")));
    e.command("plugins update");
    finish(&mut e);
    drop(e);
    let mut e = p.editor();
    e.load_lua_config();
    assert!(e.lua.command_names().unwrap().iter().any(|c| c == "newmd"));
    let active = e.managed_plugins.installed();
    assert_eq!(active.len(), 2);
    assert_ne!(active[0].root, active[1].root);
    assert_eq!(
        e.managed_plugins.revision("extra-markdown").unwrap(),
        "v1.1.0"
    );
    assert_eq!(
        e.managed_plugins.revision("extra-gitsigns").unwrap(),
        "v2.1.0"
    );
    for a in active {
        assert_eq!(a.sha == old, a.name == "extra-gitsigns");
    }
}

#[test]
fn first_setup_and_live_toggles_survive_restart() {
    let p = Project::new();
    let runtime = LuaRuntime::start(&p.0, p.0.join("config"), true).unwrap();
    let mut e = Editor::with_runtime(Document::empty(), runtime);
    e.screen.size = Some((120, 30));
    e.sync_lua_events();
    e.command("setup first-run");
    e.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), 28);
    assert_eq!(e.bundled_state("tree"), "Loaded", "{}", e.message);
    assert_eq!(e.bundled_state("org"), "Disabled");
    e.command("plugins");
    for ch in "org ".chars() {
        e.plugin_picker_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    assert_eq!(e.bundled_state("org"), "Enabled", "{}", e.message);
    e.plugin_picker_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    e.command("org todo");
    assert_eq!(e.bundled_state("org"), "Loaded", "{}", e.message);
    e.command("plugins disable org");
    e.command("plugins disable tree");
    for editor in [&e, &p.editor()] {
        let names = editor.lua.command_names().unwrap();
        assert!(!names
            .iter()
            .any(|n| matches!(n.as_str(), "agenda" | "tree" | "md" | "org-action")));
    }
}

#[test]
fn failed_profile_changes_restore_modules_and_registrations() {
    let p = Project::new();
    let mut e = p.editor();
    let config = p.0.join("config");
    std::fs::create_dir(config.join("bundled-plugins.json")).unwrap();
    e.command("plugins profile essential");
    assert_eq!(e.bundled_state("tree"), "Loaded");
    assert!(e.lua.command_names().unwrap().iter().any(|c| c == "tree"));
    std::fs::remove_dir(config.join("bundled-plugins.json")).unwrap();
    e.command("plugins profile essential");
    std::fs::create_dir(config.join("plugins")).unwrap();
    std::fs::write(
        config.join("plugins/tree.lua"),
        "vimacs.commands.add('leak',function()end);error('broken')",
    )
    .unwrap();
    e.command("plugins profile complete");
    assert_eq!(e.bundled_state("mason"), "Disabled");
    assert!(!e
        .lua
        .command_names()
        .unwrap()
        .iter()
        .any(|c| c == "leak" || c == "mason"));
    assert_eq!(p.editor().bundled_state("tree"), "Disabled");
}

#[test]
fn disabled_extras_preserve_init_options_and_dependency_order() {
    let p = Project::new();
    p.editor().command("plugins profile essential");
    std::fs::write(
        p.0.join("config/init.lua"),
        r#"
 require("vimacs.gitsigns").setup{base="head"}
 assert(not vimacs.plugins.enabled("gitsigns"))
 vimacs.commands.add("after_setup",function()end)
 vimacs.commands.add("tree",function() vimacs.message("user override") end)
 "#,
    )
    .unwrap();
    let mut e = p.editor();
    e.load_lua_config();
    let names = e.lua.command_names().unwrap();
    assert!(names.iter().any(|c| c == "after_setup"), "{}", e.message);
    assert!(!names.iter().any(|c| c == "gitsigns"));
    e.command("plugins enable tree");
    e.command("tree");
    assert_eq!(e.message, "user override");
    e.command("plugins enable gitsigns");
    e.command("gitsigns");
    assert!(e.message.contains("base head"), "{}", e.message);
    e.command("plugins enable lsp");
    e.command("plugins disable mason");
    assert_eq!(e.bundled_state("mason"), "Loaded");
    assert_eq!(e.bundled_state("lsp"), "Loaded");
}
