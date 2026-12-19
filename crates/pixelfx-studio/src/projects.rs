//! The projects Studio opened before, kept in one per-user file so the launcher and the palette can offer them again.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const VERSION: u32 = 1;
/// The list keeps this many projects (the newest).
pub const MAX_RECENT: usize = 12;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Recent {
    pub path: PathBuf,
    pub name: String,
    /// Seconds since the Unix epoch.
    pub last_opened: u64,
}

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    projects: Vec<Recent>,
}

/// The per-user list file.
pub fn file() -> PathBuf {
    crate::store::data_base().join("projects.json")
}

/// The saved list, newest first, without projects whose folder is gone. Unreadable or another version: empty.
pub fn load(file: &Path) -> Vec<Recent> {
    let Some(f) = crate::layout_file::load::<File>(file).filter(|f| f.version == VERSION) else {
        return Vec::new();
    };
    let mut list: Vec<Recent> = f.projects.into_iter().filter(|r| r.path.is_dir()).collect();
    list.sort_by_key(|r| std::cmp::Reverse(r.last_opened));
    list
}

/// Put `path` first (replacing its earlier entry) and keep at most [`MAX_RECENT`].
pub fn touch(list: &mut Vec<Recent>, path: &Path, name: &str, now: u64) {
    list.retain(|r| r.path != path);
    list.insert(0, Recent { path: path.to_path_buf(), name: name.to_string(), last_opened: now });
    list.truncate(MAX_RECENT);
}

pub fn save(file: &Path, list: &[Recent]) -> std::io::Result<()> {
    #[derive(Serialize)]
    struct Out<'a> {
        version: u32,
        projects: &'a [Recent],
    }
    crate::layout_file::save(file, &Out { version: VERSION, projects: list })
}

/// Start another Studio for `dir` and return without waiting for it.
pub fn relaunch(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    // its own process group, off the terminal's input: this Studio quits right after, and whatever ends
    // this one (a closing terminal, a supervisor killing the group) must not take the new one along
    std::process::Command::new(std::env::current_exe()?)
        .arg(dir)
        .process_group(0)
        .stdin(std::process::Stdio::null())
        .env_remove("PIXELFX_ROOT")
        .env_remove("PIXELFX_STUDIO_SCRIPT")
        .env_remove("PIXELFX_STUDIO_DUMP")
        .spawn()
        .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pixelfx-studio-projects-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn r(path: &str, t: u64) -> Recent {
        Recent { path: PathBuf::from(path), name: path.to_string(), last_opened: t }
    }

    #[test]
    fn touching_moves_a_known_path_to_the_front_and_keeps_twelve() {
        let mut list: Vec<Recent> = (0..12).map(|i| r(&format!("/p{i}"), 100 - i)).collect();
        touch(&mut list, Path::new("/p5"), "five", 200);
        assert_eq!(list.len(), 12);
        assert_eq!(list[0], Recent { path: "/p5".into(), name: "five".into(), last_opened: 200 });
        assert_eq!(list.iter().filter(|x| x.path == Path::new("/p5")).count(), 1);
        touch(&mut list, Path::new("/new"), "new", 300);
        assert_eq!(list.len(), MAX_RECENT);
        assert_eq!(list[0].path, Path::new("/new"));
        assert!(!list.iter().any(|x| x.path == Path::new("/p11")));
    }

    #[test]
    fn loading_drops_gone_folders_and_other_versions_and_sorts_newest_first() {
        let dir = tmp("load");
        let (a, b) = (dir.join("a"), dir.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let f = dir.join("projects.json");
        let list = vec![
            Recent { path: a.clone(), name: "a".into(), last_opened: 1 },
            Recent { path: dir.join("gone"), name: "gone".into(), last_opened: 5 },
            Recent { path: b.clone(), name: "b".into(), last_opened: 3 },
        ];
        save(&f, &list).unwrap();
        let got = load(&f);
        assert_eq!(got.iter().map(|x| x.path.clone()).collect::<Vec<_>>(), vec![b, a]);

        std::fs::write(&f, format!(r#"{{"version":2,"projects":[{{"path":{:?},"name":"a","last_opened":1}}]}}"#, dir.join("a"))).unwrap();
        assert!(load(&f).is_empty());
        std::fs::write(&f, "{broken").unwrap();
        assert!(load(&f).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
