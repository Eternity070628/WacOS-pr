//! Undo history for Finder's asynchronous copy. Keep a copy of each replaced file
//! until its undo record is used or discarded. Existing directories are never recycled.

use super::*;
use std::sync::Arc;
use std::os::windows::fs::FileTypeExt;
use comum::windows::Win32::Storage::FileSystem::{SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN};

#[derive(Clone, Debug, Default)]
pub struct CopyHistory {
    created: Vec<String>,
    replaced: Vec<Arc<PreviousFile>>,
}

impl CopyHistory {
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    pub(super) fn len(&self) -> usize { self.created.len() + self.replaced.len() }
}

#[derive(Debug)]
struct PreviousFile {
    target: PathBuf,
    folder: PathBuf,
}

impl Drop for PreviousFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.folder.join("before"));
        // If the Recycle Bin was unavailable, keep the replacement recoverable.
        let _ = fs::remove_dir(&self.folder);
    }
}

fn reserve_folder(parent: &Path) -> io::Result<PathBuf> {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let folder = parent.join(format!(".wacos-copy-undo-{}-{seq}", std::process::id()));
    fs::create_dir(&folder)?;
    let path = HSTRING::from(folder.to_string_lossy().as_ref());
    let _ = unsafe { SetFileAttributesW(&path, FILE_ATTRIBUTE_HIDDEN) };
    Ok(folder)
}

fn save_file(src: &Path, dst: &Path) -> io::Result<()> {
    if fs::hard_link(src, dst).is_err() {
        if let Err(e) = fs::copy(src, dst) {
            let _ = fs::remove_file(dst);
            return Err(e);
        }
        preserve_tags_and_mtime(src, dst);
    }
    Ok(())
}

fn copy_new_file(src: &Path, dst: &Path, cancel: &AtomicBool, on_bytes: &mut impl FnMut(u64)) -> io::Result<()> {
    let folder = reserve_folder(dst.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    let staged = folder.join("pending");
    let result = copy_entry_recursive(src, &staged, false, cancel, on_bytes).and_then(|()| {
        let from = HSTRING::from(staged.to_string_lossy().as_ref());
        let to = HSTRING::from(dst.to_string_lossy().as_ref());
        unsafe { MoveFileExW(&from, &to, MOVEFILE_WRITE_THROUGH) }.map_err(|e| win32_err(&e))
    });
    if let Ok(md) = fs::symlink_metadata(&staged) {
        if md.file_type().is_symlink_dir() {
            let _ = fs::remove_dir(&staged);
        } else {
            let _ = fs::remove_file(&staged);
        }
    }
    let _ = fs::remove_dir(&folder);
    result
}

impl PreviousFile {
    fn new(target: &Path) -> io::Result<Self> {
        let parent = target.parent().ok_or(io::ErrorKind::InvalidInput)?;
        let entry = Self { target: target.to_owned(), folder: reserve_folder(parent)? };
        save_file(target, &entry.folder.join("before"))?;
        Ok(entry)
    }

    fn restore(&self, recycle: impl FnOnce(&Path) -> bool) -> io::Result<()> {
        let before = self.folder.join("before");
        let replacement = self.folder.join("replacement");
        let had_replacement = match fs::symlink_metadata(&self.target) {
            Ok(md) if md.file_type().is_file() => {
                if fs::symlink_metadata(&replacement).is_ok() {
                    return Err(io::ErrorKind::AlreadyExists.into());
                }
                save_file(&self.target, &replacement)?;
                true
            }
            Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(e),
        };
        let from = HSTRING::from(before.to_string_lossy().as_ref());
        let to = HSTRING::from(self.target.to_string_lossy().as_ref());
        let flags = if had_replacement { MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH } else { MOVEFILE_WRITE_THROUGH };
        if let Err(e) = unsafe { MoveFileExW(&from, &to, flags) } {
            if had_replacement {
                let _ = fs::remove_file(&replacement);
            }
            return Err(win32_err(&e));
        }
        if had_replacement && !recycle(&replacement) {
            flash(&format!("{} {}", tr("A cópia desfeita foi guardada em"), replacement.display()));
        }
        Ok(())
    }
}

/// A merged directory can contain both newly copied and replaced files. Record
/// these individually, so undo never sends its unrelated contents to the bin.
pub(super) fn copy_recorded(
    src: &Path,
    dst: &Path,
    replace: bool,
    cancel: &AtomicBool,
    history: &mut CopyHistory,
    on_bytes: &mut impl FnMut(u64),
) -> io::Result<()> {
    if cancel.load(Ordering::Relaxed) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    if norm_win_path(src) == norm_win_path(dst) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let kind = fs::symlink_metadata(src)?.file_type();
    let old = match fs::symlink_metadata(dst) {
        Ok(md) => md.file_type(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if kind.is_dir() && !kind.is_symlink() {
                if is_descendant(src, dst) {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                fs::create_dir(dst)?;
                history.created.push(dst.to_string_lossy().into_owned());
                for entry in fs::read_dir(src)? {
                    let entry = entry?;
                    copy_entry_recursive(&entry.path(), &dst.join(entry.file_name()), false, cancel, on_bytes)?;
                }
                preserve_tags_and_mtime(src, dst);
            } else {
                copy_new_file(src, dst, cancel, on_bytes)?;
                history.created.push(dst.to_string_lossy().into_owned());
            }
            return Ok(());
        }
        Err(e) => return Err(e),
    };
    if kind.is_dir() && old.is_dir() && !kind.is_symlink() && !old.is_symlink() {
        if is_descendant(src, dst) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            copy_recorded(&entry.path(), &dst.join(entry.file_name()), replace, cancel, history, on_bytes)?;
        }
        return Ok(());
    }
    if !replace || !kind.is_file() || !old.is_file() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let saved = PreviousFile::new(dst)?;
    copy_file_atomic(src, dst, true, cancel, on_bytes)?;
    history.replaced.push(Arc::new(saved));
    Ok(())
}

pub fn undo_copy(history: &mut CopyHistory) -> bool {
    undo_copy_with(history, |p| undo_batch_copy(&[p.to_string_lossy().into_owned()]) == 1)
}

fn undo_copy_with(history: &mut CopyHistory, mut recycle: impl FnMut(&Path) -> bool) -> bool {
    let mut changed = false;
    while let Some(entry) = history.replaced.last() {
        if entry.restore(&mut recycle).is_err() {
            return changed;
        }
        history.replaced.pop();
        changed = true;
    }
    history.created.retain(|p| {
        let path = Path::new(p);
        if fs::symlink_metadata(path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
            return false;
        }
        if recycle(path) {
            changed = true;
            return false;
        }
        true
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_restores_overwritten_files_and_keeps_unrelated_directory_contents() {
        let root = std::env::temp_dir().join(format!("wacos-copy-undo-{}-{}", std::process::id(), TMP_SEQ.fetch_add(1, Ordering::Relaxed)));
        let from = root.join("from");
        let to = root.join("to");
        fs::create_dir_all(&from).unwrap();
        fs::create_dir(&to).unwrap();
        fs::write(from.join("both.txt"), b"new").unwrap();
        fs::write(from.join("added.txt"), b"added").unwrap();
        fs::write(to.join("both.txt"), b"old").unwrap();
        fs::write(to.join("unrelated.txt"), b"unrelated").unwrap();
        let mut history = CopyHistory::default();
        copy_recorded(&from, &to, true, &AtomicBool::new(false), &mut history, &mut |_| {}).unwrap();
        assert_eq!(fs::read(to.join("both.txt")).unwrap(), b"new");
        fs::write(to.join("both.txt"), b"edited").unwrap();

        let mut recycled = Vec::new();
        assert!(undo_copy_with(&mut history, |p| {
            recycled.push(fs::read(p).unwrap());
            fs::remove_file(p).is_ok()
        }));
        assert!(history.is_empty());
        assert_eq!(recycled, [b"edited".to_vec(), b"added".to_vec()]);
        assert_eq!(fs::read(to.join("both.txt")).unwrap(), b"old");
        assert_eq!(fs::read(to.join("unrelated.txt")).unwrap(), b"unrelated");
        assert!(!to.join("added.txt").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rejects_copying_a_file_over_itself() {
        let path = std::env::temp_dir().join(format!("wacos-copy-same-{}-{}", std::process::id(), TMP_SEQ.fetch_add(1, Ordering::Relaxed)));
        fs::write(&path, b"keep").unwrap();
        let mut history = CopyHistory::default();
        let err = copy_recorded(&path, &path, true, &AtomicBool::new(false), &mut history, &mut |_| {}).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert!(history.is_empty());
        assert_eq!(fs::read(&path).unwrap(), b"keep");
        fs::remove_file(path).unwrap();
    }
}
