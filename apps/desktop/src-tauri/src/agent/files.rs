//! Local, non-overwriting creation. Only one name below the Windows Documents folder.
use anyhow::{bail, ensure, Result};
use std::{fs, path::Path};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Creation {
    Folder(String),
    Note(String),
}

impl Creation {
    pub fn parse(task: &str) -> Option<Self> {
        let raw = task.trim().trim_end_matches(['.', '!', '।']);
        let lower = raw.to_ascii_lowercase();
        for (prefix, note) in [
            ("create folder ", false),
            ("create a folder ", false),
            ("create text file ", true),
            ("create a text file ", true),
        ] {
            if lower.starts_with(prefix) {
                let mut name = raw[prefix.len()..].trim();
                if name.to_ascii_lowercase().ends_with(" in documents") {
                    name = name[..name.len() - " in documents".len()].trim();
                }
                if name.starts_with("called ") {
                    name = name[7..].trim();
                }
                if note && name.to_ascii_lowercase().ends_with(".txt") {
                    name = &name[..name.len() - 4];
                }
                return Some(if note {
                    Self::Note(name.into())
                } else {
                    Self::Folder(name.into())
                });
            }
        }
        None
    }

    pub fn filename(&self) -> Result<String> {
        let (stem, ext) = match self {
            Self::Folder(n) => (n, ""),
            Self::Note(n) => (n, ".txt"),
        };
        let upper = stem.to_ascii_uppercase();
        let reserved = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ["COM", "LPT"].iter().any(|p| {
                upper
                    .strip_prefix(p)
                    .is_some_and(|s| s.chars().count() == 1 && s.chars().all(char::is_numeric))
            });
        ensure!(!reserved && !stem.is_empty() && stem.trim()==stem && stem.chars().count()<=80
            && stem.chars().all(|c| c.is_alphanumeric() || matches!(c,' '|'_'|'-'|'\u{0900}'..='\u{0963}')),
            "Use a single, non-reserved name with letters, numbers, spaces, underscores or hyphens.");
        Ok(format!("{stem}{ext}"))
    }

    pub fn create(&self, root: &Path) -> Result<String> {
        let name = self.filename()?;
        let path = root.join(&name);
        let result = match self {
            Self::Folder(_) => fs::create_dir(&path),
            Self::Note(_) => fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map(drop),
        };
        if let Err(err) = result {
            if err.kind() == std::io::ErrorKind::AlreadyExists {
                bail!("Already exists in Documents. Nothing was overwritten.")
            }
            bail!("Could not create the item in Documents. Check folder permissions.");
        }
        let kind = fs::symlink_metadata(&path)?.file_type();
        ensure!(
            match self {
                Self::Folder(_) => kind.is_dir(),
                Self::Note(_) => kind.is_file(),
            },
            "Could not verify the new item in Documents."
        );
        Ok(format!("Created {name} in Documents."))
    }

    pub fn in_documents(&self) -> Result<String> {
        let dirs = directories::UserDirs::new()
            .ok_or_else(|| anyhow::anyhow!("User folders unavailable."))?;
        self.create(
            dirs.document_dir()
                .ok_or_else(|| anyhow::anyhow!("Documents unavailable."))?,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_one_safe_name() {
        for name in [
            "..",
            "../test",
            "C:\\test",
            "a/b",
            "a.txt:stream",
            "CON",
            "LPT1",
            "COM²",
            "a.lnk",
            "NUL.txt",
            "hello\nworld",
        ] {
            assert!(
                Creation::parse(&format!("Create text file {name}"))
                    .unwrap()
                    .filename()
                    .is_err(),
                "{name}"
            );
        }
        assert!(Creation::parse("don't create folder home").is_none());
        assert_eq!(
            Creation::parse("Create folder काम in Documents")
                .unwrap()
                .filename()
                .unwrap(),
            "काम"
        );
    }
    #[test]
    fn never_overwrites_or_replays() {
        let root = tempfile::tempdir().unwrap();
        let note = Creation::parse("Create a text file Ideas.txt in Documents").unwrap();
        note.create(root.path()).unwrap();
        let path = root.path().join("Ideas.txt");
        fs::write(&path, "keep me").unwrap();
        assert!(note.create(root.path()).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "keep me");
        let folder = Creation::Folder("Ideas".into());
        folder.create(root.path()).unwrap();
        assert!(root.path().join("Ideas").is_dir());
        assert!(folder.create(root.path()).is_err());
    }
}
