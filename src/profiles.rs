//! Local choices for embedded Lua modules. Git installations have a separate lockfile.
use super::*;
use mlua::{Function, Table};
use std::collections::BTreeSet;
use std::fs;

#[derive(serde::Deserialize)]
pub struct Extra {
    pub name: String,
    pub version: String,
    pub entry: String,
    pub command: String,
    pub description: String,
}

pub static CATALOG: std::sync::LazyLock<Vec<Extra>> = std::sync::LazyLock::new(|| {
    serde_json::from_str(include_str!("../plugins/catalog.json"))
        .expect("embedded Core Extras catalog")
});

pub fn names() -> impl Iterator<Item = &'static str> {
    CATALOG.iter().map(|extra| extra.name.as_str())
}

const FILE: &str = "bundled-plugins.json";
type Disabled = BTreeSet<String>;

pub fn first_run(dir: &Path) -> bool {
    let empty = match fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    };
    empty
        && !jumps::default_state_path().is_some_and(|p| p.exists())
        && !plugin_manager::default_root().exists()
        && !mason::default_root().exists()
}

pub fn read(dir: &Path, first: bool, errors: &mut Vec<String>) -> Disabled {
    if first {
        return names().map(String::from).collect();
    }
    let path = dir.join(FILE);
    let mut disabled: Disabled = match fs::read(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Disabled::new(),
        data => {
            match data.and_then(|bytes| serde_json::from_slice(&bytes).map_err(io::Error::other)) {
                Ok(set) => set,
                Err(e) => {
                    errors.push(format!("{}: {e} · bundled plugins off", path.display()));
                    return names().map(String::from).collect();
                }
            }
        }
    };
    if disabled.contains("mason") {
        disabled.insert("lsp".into());
    }
    disabled
}

fn save(dir: &Path, disabled: &Disabled) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut tmp, disabled)?;
    writeln!(tmp)?;
    tmp.as_file().sync_all()?;
    tmp.persist(dir.join(FILE))?;
    Ok(())
}

impl Editor {
    pub(super) fn bundled_state(&self, name: &str) -> &'static str {
        if !self.lua.enabled(name) {
            "Disabled"
        } else if self.lua.loaded(name) {
            "Loaded"
        } else {
            "Enabled"
        }
    }

    pub(super) fn change_bundled(&mut self, operation: &str, value: &str) -> String {
        let mut disabled: Disabled = names()
            .filter(|n| !self.lua.enabled(n))
            .map(|n| n.to_string())
            .collect();
        let mut dependency = false;
        match (operation, value) {
            ("profile", "essential") => disabled = names().map(String::from).collect(),
            ("profile", "developer") => disabled = ["org".into(), "markdown".into()].into(),
            ("profile", "complete") => disabled.clear(),
            ("profile", "custom") => {}
            ("enable" | "disable", name) if !names().any(|n| n == name) => {
                return format!("Unknown bundled plugin: {name}")
            }
            ("enable", name) => {
                disabled.remove(name);
                if name == "lsp" {
                    dependency = disabled.remove("mason");
                }
            }
            ("disable", "mason") if !disabled.contains("lsp") => {
                return "LSP requires Mason · disable LSP first".into()
            }
            ("disable", name) => {
                disabled.insert(name.into());
            }
            _ => return "Profiles: essential, developer, complete, custom".into(),
        }
        if disabled.contains("toggleterm") && !self.terminals.is_empty() {
            return "Exit open terminal sessions before disabling ToggleTerm".into();
        }
        if disabled.contains("mason") && self.mason.busy() {
            return "Wait for Mason installs to finish before disabling it".into();
        }
        let result = self.with_lua(10, |runtime| {
            let lua = runtime.lua();
            let api = lua.globals().get::<Table>("vimacs")?;
            let flags = lua.create_table_from(disabled.iter().map(|n| (n.as_str(), true)))?;
            let names = lua.create_sequence_from(names())?;
            lua.scope(|scope| {
                let persist = scope.create_function(|_, ()| {
                    save(runtime.config_dir(), &disabled).map_err(mlua::Error::external)
                })?;
                api.get::<Function>("_profile")?
                    .call::<()>((flags, names, persist))
            })
        });
        self.drain_lua_actions();
        if let Err(e) = result {
            return format!("Plugins unchanged: {e}");
        }
        if disabled.contains("tree") {
            self.tree = None;
        }
        if disabled.contains("markdown") {
            self.markdown = markdown::Preview::default();
        }
        if disabled.contains("mason") {
            self.mason_picker = None;
        }
        if operation == "profile" {
            if value == "custom" {
                self.open_plugin_picker();
            }
            format!("Profile {value} · :plugins to customize · ? for states")
        } else {
            format!(
                "{value}: {}{}",
                self.bundled_state(value),
                if dependency {
                    " · Mason enabled for LSP"
                } else {
                    ""
                }
            )
        }
    }
}

#[test]
fn catalog_matches_shipped_modules() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = BTreeSet::new();
    for item in CATALOG.iter() {
        assert_eq!(item.entry, format!("plugins/{}.lua", item.name));
        assert!(root.join(&item.entry).is_file() && files.insert(&item.entry));
        assert!(!item.command.is_empty() && !item.description.is_empty());
        semver::Version::parse(&item.version).unwrap();
    }
    assert_eq!(
        files.len(),
        fs::read_dir(root.join("plugins"))
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|ext| ext == "lua"))
            .count()
    );
}

#[cfg(test)]
mod version_policy {
    use super::*;
    use semver::Version;
    use std::{cmp::Ordering, process::Command};

    fn accepts(previous: &str, next: &str, changed: bool) -> bool {
        match Version::parse(next)
            .unwrap()
            .cmp_precedence(&Version::parse(previous).unwrap())
        {
            Ordering::Greater => true,
            Ordering::Equal => !changed,
            Ordering::Less => false,
        }
    }

    #[test]
    fn version_policy_handles_metadata_and_prereleases() {
        assert!(!accepts("1.0.0", "1.0.0+build2", true));
        assert!(!accepts("1.0.0", "0.9.9", false));
        assert!(accepts("1.0.0", "1.0.0", false));
        assert!(accepts("1.0.0-rc.2", "1.0.0-rc.10", true));
    }

    fn git(args: &[&str]) -> Vec<u8> {
        let out = Command::new("git").args(args).output().unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    }

    #[test]
    fn plugin_versions_against_base() {
        let Ok(base) = std::env::var("VIMACS_PLUGIN_BASE") else {
            return;
        };
        assert!(matches!(base.len(), 40 | 64) && base.bytes().all(|c| c.is_ascii_hexdigit()));
        if base.bytes().all(|b| b == b'0') {
            return;
        }
        let path = "plugins/catalog.json";
        // The first release introducing the catalog establishes the baseline.
        if git(&["ls-tree", &base, "--", path]).is_empty() {
            return;
        }
        let bytes = git(&["show", &format!("{base}:{path}")]);
        #[derive(serde::Deserialize)]
        struct Release {
            name: String,
            version: String,
            entry: String,
        }
        let old: Vec<Release> = serde_json::from_slice(&bytes).unwrap();
        let changes = git(&[
            "diff",
            "--no-renames",
            "--name-only",
            "-z",
            &base,
            "--",
            "plugins",
            "lua/org_loader.lua",
        ]);
        let changed = |path: &str| changes.split(|b| *b == 0).any(|p| p == path.as_bytes());
        let current = fs::read(path).unwrap();
        let latest: Vec<Release> = serde_json::from_slice(&current).unwrap();
        for item in latest {
            let Some(prior) = old
                .iter()
                .find(|prev| prev.name == item.name || prev.entry == item.entry)
            else {
                continue;
            };
            let touched = prior.entry != item.entry
                || changed(&item.entry)
                || (item.name == "org" && changed("lua/org_loader.lua"));
            assert!(accepts(&prior.version,&item.version,touched),
              "{}: bump the version in {path} above {} for changed code, never downgrade (found {})",item.name,prior.version,item.version);
        }
    }
}
