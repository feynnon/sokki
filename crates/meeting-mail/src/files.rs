//! A mail's attachments as files, for a mail app that adds them by path
//! (Apple Mail, Outlook).

use crate::Attachment;
use std::path::{Path, PathBuf};

/// The attachments as files in a fresh folder of the temp directory, each
/// under its own name (what the mail app shows). The folder goes when this
/// does.
pub(crate) struct AttachmentFiles {
    pub(crate) dir: Option<PathBuf>,
    pub(crate) paths: Vec<PathBuf>,
}

impl AttachmentFiles {
    pub(crate) fn write(attachments: &[Attachment]) -> std::io::Result<Self> {
        if attachments.is_empty() {
            return Ok(Self {
                dir: None,
                paths: Vec::new(),
            });
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("sokki-mail-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let mut files = Self {
            dir: Some(dir.clone()),
            paths: Vec::new(),
        };
        for (i, a) in attachments.iter().enumerate() {
            // Only the name's last part, never a line break (Apple Mail's
            // script takes the paths one per line), nor a character Windows
            // refuses in a file name.
            let name: String = Path::new(&a.file_name)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
                .chars()
                .filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c))
                .collect();
            let name = if name.trim().is_empty() {
                format!("attachment-{}.txt", i + 1)
            } else {
                name
            };
            // Two attachments with one name each get their own folder.
            let sub = dir.join(i.to_string());
            std::fs::create_dir_all(&sub)?;
            let path = sub.join(name);
            std::fs::write(&path, a.content.as_bytes())?;
            files.paths.push(path);
        }
        Ok(files)
    }
}

impl Drop for AttachmentFiles {
    fn drop(&mut self) {
        if let Some(dir) = &self.dir {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}
