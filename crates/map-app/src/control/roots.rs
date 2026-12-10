//! Which files a tool may name: the read root and the write root.
//!
//! The same rule as the sound side's (`atrium_session::Roots`, `docs/mcp.md`, "Confining file
//! access"), written again here because that type is tied to the audio engine's commands: a path is
//! made absolute against the working directory, links are followed (what does not exist yet is
//! checked through its nearest folder that does, and may not use `..`), and the result must lie
//! under the root by whole folder names, so `out-other` is not inside `out`. What the window or the
//! command line does for the person at the keyboard is not held to it; only what arrives as a tool.

use std::path::{Component, Path, PathBuf};

/// Where a tool's pictures and files may be written, by default, under the repository.
pub const DEFAULT_WRITE_ROOT: &str = "target/map-app/mcp";

/// The two folders a tool is confined to.
#[derive(Debug, Clone)]
pub struct Roots {
    read: PathBuf,
    write: PathBuf,
}

impl Roots {
    /// The roots as given, each a folder that exists, or by default the repository for reading
    /// and `target/map-app/mcp` under it for writing (made if missing).
    pub fn new(read: Option<&Path>, write: Option<&Path>) -> Result<Roots, String> {
        let repository = repository_root();
        let read = match read {
            Some(path) => existing_folder("read root", path)?,
            None => repository.clone(),
        };
        let write = match write {
            Some(path) => existing_folder("write root", path)?,
            None => {
                let folder = repository.join(DEFAULT_WRITE_ROOT);
                std::fs::create_dir_all(&folder)
                    .map_err(|why| format!("{}: {why}", folder.display()))?;
                existing_folder("write root", &folder)?
            }
        };
        Ok(Roots { read, write })
    }

    pub fn read_root(&self) -> &Path {
        &self.read
    }

    pub fn write_root(&self) -> &Path {
        &self.write
    }

    /// `path`, absolute and with links followed, if a tool may read it.
    pub fn read_path(&self, path: &str) -> Result<PathBuf, String> {
        inside(path, &self.read, "read")
    }

    /// `path`, absolute and with links followed, if a tool may write it. Its folder is made.
    pub fn write_path(&self, path: &str) -> Result<PathBuf, String> {
        let resolved = inside(path, &self.write, "write")?;
        if let Some(folder) = resolved.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|why| format!("{} cannot be made: {why}", folder.display()))?;
        }
        Ok(resolved)
    }

    /// `<write root>/<folder>/<stem>-<n>.<extension>`: a name the tool chose, the first that does not
    /// exist, so two pictures in one second do not write one file.
    pub fn named_file(&self, folder: &str, stem: &str, extension: &str) -> Result<PathBuf, String> {
        let directory = self.write.join(folder);
        std::fs::create_dir_all(&directory)
            .map_err(|why| format!("{} cannot be made: {why}", directory.display()))?;
        (1..)
            .map(|number| directory.join(format!("{stem}-{number:04}.{extension}")))
            .find(|path| !path.exists())
            .ok_or_else(|| "no free file name".to_string())
    }
}

fn inside(path: &str, root: &Path, name: &str) -> Result<PathBuf, String> {
    let resolved =
        resolve(path).map_err(|reason| format!("the path `{path}` cannot be used: {reason}"))?;
    if resolved.starts_with(root) {
        Ok(resolved)
    } else {
        Err(format!(
            "the path `{path}` is outside the {name} root {}: this session lets a tool {name} files \
             only inside it",
            root.display()
        ))
    }
}

/// The repository this binary was built from, or the working folder if it has been moved away.
pub fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .or_else(|_| std::env::current_dir())
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn existing_folder(name: &str, path: &Path) -> Result<PathBuf, String> {
    let canonical = path
        .canonicalize()
        .map_err(|why| format!("the {name} {}: {why}", path.display()))?;
    if canonical.is_dir() {
        Ok(canonical)
    } else {
        Err(format!("the {name} {} is not a folder", path.display()))
    }
}

/// `path` made absolute against the working folder with every link followed. What does not exist yet is
/// appended to its nearest existing folder, and may not use `..`, which a link could turn into a way out.
fn resolve(path: &str) -> Result<PathBuf, String> {
    if path.trim().is_empty() {
        return Err("it is empty".into());
    }
    if path.contains('\0') {
        return Err("it holds a null character".into());
    }
    let absolute = std::env::current_dir()
        .map_err(|why| why.to_string())?
        .join(path);
    let mut existing = absolute.as_path();
    let mut missing = Vec::new();
    while !existing.exists() {
        let name = existing
            .file_name()
            .ok_or("it names no file")?
            .to_os_string();
        missing.push(name);
        existing = existing.parent().ok_or("it has no folder")?;
    }
    let mut resolved = existing.canonicalize().map_err(|why| why.to_string())?;
    for name in missing.into_iter().rev() {
        if Path::new(&name)
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::CurDir))
        {
            return Err("it goes up a folder (`..`) through a place that does not exist".into());
        }
        resolved.push(name);
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("atrium-map-roots-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder.canonicalize().unwrap()
    }

    /// Inside is allowed, a sibling whose name only starts the same is not, and neither is a way up
    /// through `..`, even in a part that does not exist yet; reading reaches the whole read root.
    #[test]
    fn a_path_must_lie_inside_by_whole_folder_names() {
        let base = scratch("names");
        let inside_folder = base.join("out");
        let sibling = base.join("out-other");
        std::fs::create_dir_all(&inside_folder).unwrap();
        std::fs::create_dir_all(&sibling).unwrap();
        let roots = Roots::new(Some(&base), Some(&inside_folder)).unwrap();

        let allowed = inside_folder.join("a/b/c.png");
        assert_eq!(
            roots.write_path(allowed.to_str().unwrap()).unwrap(),
            allowed
        );
        for refused in [
            sibling.join("c.png"),
            inside_folder.join("../c.png"),
            base.join("c.png"),
        ] {
            let error = roots.write_path(refused.to_str().unwrap()).unwrap_err();
            assert!(error.contains("write root"), "{error}");
        }
        assert!(roots
            .write_path(inside_folder.join("new/../../c.png").to_str().unwrap())
            .is_err());
        assert!(roots.read_path(sibling.join("x").to_str().unwrap()).is_ok());
        assert!(roots
            .read_path("/etc/hosts")
            .unwrap_err()
            .contains("read root"));
        assert!(roots.read_path("").is_err());
    }

    /// A link that leads out of a root is outside it.
    #[cfg(unix)]
    #[test]
    fn a_link_out_of_the_root_is_outside() {
        let base = scratch("links");
        let inside_folder = base.join("out");
        let elsewhere = base.join("elsewhere");
        std::fs::create_dir_all(&inside_folder).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        let _ = std::fs::remove_file(inside_folder.join("way"));
        std::os::unix::fs::symlink(&elsewhere, inside_folder.join("way")).unwrap();
        let roots = Roots::new(Some(&base), Some(&inside_folder)).unwrap();
        let error = roots
            .write_path(inside_folder.join("way/x.png").to_str().unwrap())
            .unwrap_err();
        assert!(error.contains("outside the write root"), "{error}");
    }

    #[test]
    fn a_name_the_tool_chooses_is_the_first_that_is_free() {
        let base = scratch("named");
        let roots = Roots::new(Some(&base), Some(&base)).unwrap();
        let first = roots.named_file("shots", "map", "png").unwrap();
        std::fs::write(&first, b"x").unwrap();
        let second = roots.named_file("shots", "map", "png").unwrap();
        assert_ne!(first, second);
        assert!(first.starts_with(base.join("shots")));
    }
}
