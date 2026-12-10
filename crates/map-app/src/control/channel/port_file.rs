//! The file a running window writes its control port to, under the write root, so that a client can find
//! the window without being told its port.

use std::path::{Path, PathBuf};

/// The file's name.
pub const NAME: &str = "control-port";

fn path(write_root: &Path) -> PathBuf {
    write_root.join(NAME)
}

pub fn write(write_root: &Path, port: u16) -> Result<(), String> {
    let file = path(write_root);
    std::fs::write(&file, format!("{port}\n"))
        .map_err(|why| format!("{} does not write: {why}", file.display()))
}

/// The port the file says, if there is a file that does.
pub fn read(write_root: &Path) -> Option<u16> {
    std::fs::read_to_string(path(write_root))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// The window is closing: the file goes with it.
pub fn remove(write_root: &Path) {
    let _ = std::fs::remove_file(path(write_root));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_port_is_written_read_and_removed() {
        let folder = std::env::temp_dir().join(format!("atrium-map-port-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(read(&folder), None);
        write(&folder, 40123).unwrap();
        assert_eq!(read(&folder), Some(40123));
        remove(&folder);
        assert_eq!(read(&folder), None);
    }
}
