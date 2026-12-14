/*
    File helpers for the small JSON files both apps keep: the PC's paired phones and the
    phone's paired PCs. Writes are atomic so a crash or a full disk never leaves half a
    file, and a file that cannot be read is moved aside rather than deleted.
*/

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

// Reads a text file, or returns `None` when it does not exist yet.
pub fn read_if_present(path: &Path) -> std::io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

// Writes a temporary file beside `path`, flushes it to disk and renames it over `path`.
pub fn write_atomically(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut temporary_name = path.as_os_str().to_owned();
    temporary_name.push(".tmp");
    let temporary = PathBuf::from(temporary_name);
    {
        let mut handle = fs::File::create(&temporary)?;
        handle.write_all(text.as_bytes())?;
        handle.sync_all()?;
    }
    fs::rename(&temporary, path)
}

// Renames an unreadable file to `<name>.unreadable-<time>` and returns where it went.
pub fn move_aside(path: &Path) -> std::io::Result<PathBuf> {
    let mut kept_name = path.as_os_str().to_owned();
    kept_name.push(format!(".unreadable-{}", unix_now()));
    let kept_at = PathBuf::from(kept_name);
    fs::rename(path, &kept_at)?;
    Ok(kept_at)
}

// Seconds since 1970. A clock set before 1970 reads as 0 rather than failing.
pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new() -> TempFolder {
            let mut suffix = [0u8; 8];
            getrandom::fill(&mut suffix).expect("random");
            let name: String = suffix.iter().map(|byte| format!("{byte:02x}")).collect();
            TempFolder(std::env::temp_dir().join(format!("rc-store-{name}")))
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _removed = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn writes_creates_folders_and_replaces() {
        let folder = TempFolder::new();
        let path = folder.0.join("nested").join("file.json");
        assert_eq!(read_if_present(&path).expect("read"), None);
        write_atomically(&path, "one").expect("write");
        write_atomically(&path, "two").expect("write again");
        assert_eq!(
            read_if_present(&path).expect("read").as_deref(),
            Some("two")
        );
        let leftovers = fs::read_dir(path.parent().expect("parent"))
            .expect("list")
            .count();
        assert_eq!(leftovers, 1);
    }

    #[test]
    fn moves_a_file_aside() {
        let folder = TempFolder::new();
        let path = folder.0.join("file.json");
        write_atomically(&path, "broken").expect("write");
        let kept_at = move_aside(&path).expect("move");
        assert!(!path.exists());
        assert_eq!(fs::read_to_string(kept_at).expect("kept"), "broken");
    }
}
