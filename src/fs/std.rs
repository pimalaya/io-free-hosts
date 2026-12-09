//! # Filesystem std
//!
//! [`FsHostStd`], the blocking fs module of an application's catalogue,
//! answering io-free's filesystem requests.
//!
//! Each request opens what it needs and closes it before answering, except
//! the files the application holds ([`FsHostStd::hold`]): closing any
//! descriptor of a file drops its POSIX fcntl locks, so a locked file is
//! held here and every request reaching it goes through its descriptor.

use std::{
    borrow::Cow,
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    time::UNIX_EPOCH,
};

use io_free::{
    app::{self, Serve},
    buffer::HostBuffers,
    fs::{
        Fs, FsError, FsIo, FsYield,
        dir::{FsDirCreate, FsDirEntry, FsDirRead, FsDirRemove, FsDirRemoveParams, FsDirSync},
        file::{
            FsFileCopy, FsFileRead, FsFileReadRange, FsFileReadRangeParams, FsFileRemove,
            FsFileSync, FsFileTruncate, FsFileWrite, FsFileWriteMode, FsFileWriteParams,
            FsFileWriteRange, FsFileWriteRangeParams,
        },
        path::{FsKind, FsMeta, FsPath, FsPathCanonicalize, FsPathMeta, FsPathPair, FsPathRename},
    },
    pump::Answer,
    slot,
    vocab::Yields,
};
use log::trace;

/// Answers the filesystem requests of an application's coroutines with
/// [`std::fs`], holding the files the application keeps open.
///
/// A missing path or parent fails as [`FsError::NotFound`], a taken one as
/// [`FsError::AlreadyExists`], a refusal as [`FsError::PermissionDenied`],
/// anything else as [`FsError::Failed`].
#[derive(Debug, Default)]
pub struct FsHostStd {
    held: Vec<FsHeld>,
}

impl FsHostStd {
    /// Creates a host holding no file.
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens the existing file at `path` for reading and writing and keeps
    /// it open until [`Self::release`], giving its descriptor to lock.
    ///
    /// Every request on a path leading to the file, however spelled, goes
    /// through this descriptor. Once `path` no longer leads to it (renamed,
    /// removed or replaced behind the host), requests on `path` fail as
    /// [`FsError::Replaced`]. A rename by this host carries `path` along,
    /// and a removal by this host forgets the file.
    pub fn hold(&mut self, path: &str) -> Result<&File, FsError> {
        if let Some(i) = self.held_position(path)? {
            return Ok(&self.held[i].file);
        }

        trace!("hold file {path}");
        let file = OpenOptions::new().read(true).write(true).open(path);
        let file = file.map_err(fs_error)?;
        let id = FsId::of_file(&file).map_err(fs_error)?;
        let i = self.held.len();
        let path = path.to_owned();
        self.held.push(FsHeld { id, path, file });
        Ok(&self.held[i].file)
    }

    /// Closes the file held at `path`, else the held file `path` leads to;
    /// returns whether one was.
    pub fn release(&mut self, path: &str) -> bool {
        trace!("release file {path}");

        let id = FsId::of_path(path).ok();
        let same = |held: &FsHeld| id.as_ref() == Some(&held.id);
        let named = |held: &FsHeld| held.path == path;

        let i = self.held.iter().position(|held| named(held) && same(held));
        let i = i.or_else(|| self.held.iter().position(named));
        let i = i.or_else(|| self.held.iter().position(same));

        match i {
            Some(i) => {
                self.held.swap_remove(i);
                true
            }
            None => false,
        }
    }

    /// Writes the whole file, as its mode says.
    fn file_write(&self, params: &FsFileWriteParams) -> Result<(), FsError> {
        let FsFileWriteParams {
            path,
            bytes,
            mode,
            private,
        } = params;

        trace!("write file {path} ({} bytes, {mode:?})", bytes.len());

        if let Some(mut file) = self.held(path)? {
            if *mode == FsFileWriteMode::CreateNew {
                return Err(FsError::AlreadyExists);
            }

            file.set_len(0).map_err(fs_error)?;
            file.seek(SeekFrom::Start(0)).map_err(fs_error)?;
            return file.write_all(bytes).map_err(fs_error);
        }

        let mut options = OpenOptions::new();
        options.write(true);

        match mode {
            FsFileWriteMode::Create => options.create(true).truncate(true),
            FsFileWriteMode::CreateNew => options.create_new(true),
            FsFileWriteMode::Truncate => options.truncate(true),
        };

        #[cfg(unix)]
        if *private {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        #[cfg(not(unix))]
        let _ = private;

        let mut file = options.open(path).map_err(fs_error)?;
        file.write_all(bytes).map_err(fs_error)
    }

    /// Reads at most `len` bytes from `offset`.
    fn file_read_range(&self, params: &FsFileReadRangeParams) -> Result<Vec<u8>, FsError> {
        let FsFileReadRangeParams { path, offset, len } = params;
        trace!("read file {path} ({len} bytes at {offset})");

        let file = self.open(path, OpenOptions::new().read(true))?;
        let mut file = file.get();
        let left = file.metadata().map_err(fs_error)?.len();
        let left = left.saturating_sub(*offset);
        let capacity = usize::try_from(left).unwrap_or(usize::MAX).min(*len);
        let mut bytes = Vec::with_capacity(capacity);

        file.seek(SeekFrom::Start(*offset)).map_err(fs_error)?;
        file.take(*len as u64)
            .read_to_end(&mut bytes)
            .map_err(fs_error)?;

        Ok(bytes)
    }

    /// Writes bytes from `offset` into an existing file, restoring its
    /// length when a write from its end fails.
    fn file_write_range(&self, params: &FsFileWriteRangeParams) -> Result<(), FsError> {
        let FsFileWriteRangeParams {
            path,
            offset,
            bytes,
        } = params;

        trace!("write file {path} ({} bytes at {offset})", bytes.len());

        let file = self.open(path, OpenOptions::new().read(true).write(true))?;
        let mut file = file.get();
        let len = file.metadata().map_err(fs_error)?.len();
        file.seek(SeekFrom::Start(*offset)).map_err(fs_error)?;

        if let Err(err) = file.write_all(bytes) {
            if *offset >= len {
                let _ = file.set_len(len);
            }

            return Err(fs_error(err));
        }

        Ok(())
    }

    /// Removes a file or the symbolic link itself, forgetting the held
    /// file it was.
    fn file_remove(&mut self, path: &str) -> Result<(), FsError> {
        trace!("remove file {path}");

        let held = self.held_named(path)?;
        fs::remove_file(path).map_err(fs_error)?;

        if let Some(i) = held {
            self.held.swap_remove(i);
        }

        Ok(())
    }

    /// Copies a file and its permissions, giving the bytes copied.
    ///
    /// Two paths to one file are refused as [`io::ErrorKind::InvalidInput`]:
    /// opening the target would empty the source.
    fn file_copy(&self, from: &str, to: &str) -> Result<u64, FsError> {
        trace!("copy file {from} to {to}");

        let held_source = self.held(from)?;
        let held_target = self.held(to)?;
        let source = FsId::of_path(from).map_err(fs_error)?;
        let target = FsId::of_path(to).ok();

        if target.as_ref() == Some(&source) {
            let err = "Cannot copy a file onto itself";
            let err = io::Error::new(io::ErrorKind::InvalidInput, err);
            return Err(FsError::failed(err));
        }

        if held_source.is_none() && held_target.is_none() {
            return fs::copy(from, to).map_err(fs_error);
        }

        let source = match held_source {
            Some(file) => FsFile::Held(file),
            None => FsFile::Own(File::open(from).map_err(fs_error)?),
        };

        let mut source = source.get();
        source.seek(SeekFrom::Start(0)).map_err(fs_error)?;
        let permissions = source.metadata().map_err(fs_error)?.permissions();

        let target = match held_target {
            Some(mut file) => {
                file.set_len(0).map_err(fs_error)?;
                file.seek(SeekFrom::Start(0)).map_err(fs_error)?;
                FsFile::Held(file)
            }
            None => {
                let mut options = OpenOptions::new();
                let file = options.write(true).create(true).truncate(true).open(to);
                FsFile::Own(file.map_err(fs_error)?)
            }
        };

        let mut target = target.get();
        target.set_permissions(permissions).map_err(fs_error)?;
        io::copy(&mut source, &mut target).map_err(fs_error)
    }

    /// Flushes a file to stable storage; outside Unix, a file it may not
    /// write is answered done.
    fn file_sync(&self, path: &str) -> Result<(), FsError> {
        trace!("sync file {path}");

        if let Some(file) = self.held(path)? {
            return file.sync_all().map_err(fs_error);
        }

        #[cfg(unix)]
        let file = File::open(path);

        #[cfg(not(unix))]
        let file = match OpenOptions::new().write(true).open(path) {
            Err(err) if err.kind() == io::ErrorKind::PermissionDenied => return Ok(()),
            file => file,
        };

        file.and_then(|file| file.sync_all()).map_err(fs_error)
    }

    /// Lists a directory, a symbolic link's kind read from its target.
    ///
    /// A name that is not UTF-8 has its invalid sequences replaced by
    /// U+FFFD.
    fn dir_read(&self, path: &str) -> Result<Vec<FsDirEntry>, FsError> {
        trace!("read dir {path}");

        let mut entries = Vec::new();

        for entry in fs::read_dir(path).map_err(fs_error)? {
            let entry = entry.map_err(fs_error)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let (kind, link) = entry_kind(&entry);
            entries.push(FsDirEntry { name, kind, link });
        }

        Ok(entries)
    }

    /// Removes a directory, forgetting the held files a recursive removal
    /// took with it.
    fn dir_remove(&mut self, params: &FsDirRemoveParams) -> Result<(), FsError> {
        let FsDirRemoveParams { path, recursive } = params;
        trace!("remove dir {path} (recursive: {recursive})");

        if !*recursive {
            return fs::remove_dir(path).map_err(fs_error);
        }

        let mut inside = vec![false; self.held.len()];
        let link = fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink());

        if !self.held.is_empty() && !link {
            self.held_inside(Path::new(path), &mut inside);
        }

        fs::remove_dir_all(path).map_err(fs_error)?;

        let mut inside = inside.into_iter();
        self.held.retain(|_| !inside.next().unwrap_or(false));
        Ok(())
    }

    /// Renames `from` to `to`, carrying a held file along and forgetting
    /// the one replaced.
    ///
    /// A directory renamed over a file fails as [`FsError::Failed`].
    fn path_rename(&mut self, from: &str, to: &str) -> Result<(), FsError> {
        trace!("rename {from} to {to}");

        let moved = self.held_named(from)?;
        let replaced = self.held_named(to)?.filter(|i| moved != Some(*i));

        if let Err(err) = fs::rename(from, to) {
            let dir = || fs::metadata(from).is_ok_and(|meta| meta.is_dir());
            let file = || fs::metadata(to).is_ok_and(|meta| !meta.is_dir());

            return match err.kind() {
                io::ErrorKind::NotADirectory if dir() && file() => Err(FsError::failed(err)),
                _ => Err(fs_error(err)),
            };
        }

        if let Some(i) = moved {
            self.held[i].path = to.to_owned();
        }

        if let Some(i) = replaced {
            self.held.swap_remove(i);
        }

        Ok(())
    }

    /// Resolves `path` to its absolute form, a non-UTF-8 result failing.
    fn path_canonicalize(&self, path: &str) -> Result<String, FsError> {
        trace!("canonicalize {path}");

        let canonical = fs::canonicalize(path).map_err(fs_error)?;

        canonical.into_os_string().into_string().map_err(|_| {
            let err = "Canonical path is not valid UTF-8";
            FsError::failed(io::Error::new(io::ErrorKind::InvalidData, err))
        })
    }

    /// The file at `path`: the held one it leads to, or one opened with
    /// `options`.
    fn open(&self, path: impl AsRef<Path>, options: &OpenOptions) -> Result<FsFile<'_>, FsError> {
        let path = path.as_ref();

        match self.held(path)? {
            Some(file) => Ok(FsFile::Held(file)),
            None => options.open(path).map(FsFile::Own).map_err(fs_error),
        }
    }

    /// The held file a request on `path` goes through, as
    /// [`Self::held_position`] finds it.
    fn held(&self, path: impl AsRef<Path>) -> Result<Option<&File>, FsError> {
        let i = self.held_position(path)?;
        Ok(i.map(|i| &self.held[i].file))
    }

    /// Where the held file a request on `path` goes through is: the one
    /// held at that path, else the one `path` leads to.
    ///
    /// A held path no longer leading to its file fails as
    /// [`FsError::Replaced`].
    fn held_position(&self, path: impl AsRef<Path>) -> Result<Option<usize>, FsError> {
        let path = path.as_ref();

        if self.held.is_empty() {
            return Ok(None);
        }

        let id = FsId::of_path(path).ok();
        let same = |held: &FsHeld| id.as_ref() == Some(&held.id);
        let named = |held: &FsHeld| OsStr::new(&held.path) == path.as_os_str();

        if !self.held.iter().any(named) {
            return Ok(self.held.iter().position(same));
        }

        match self.held.iter().position(|held| named(held) && same(held)) {
            Some(i) => Ok(Some(i)),
            None => Err(FsError::Replaced),
        }
    }

    /// Where the held file `path` names is, as [`Self::held_position`]
    /// finds it, its last component not followed: a symbolic link names no
    /// held file, since removing or replacing it leaves its target.
    fn held_named(&self, path: &str) -> Result<Option<usize>, FsError> {
        let Some(i) = self.held_position(path)? else {
            return Ok(None);
        };

        let link = fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink());
        Ok((!link).then_some(i))
    }

    /// Marks in `inside` the held files found under `dir`, symbolic links
    /// not followed, as a recursive removal does not follow them.
    fn held_inside(&self, dir: &Path, inside: &mut [bool]) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };

        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };

            if file_type.is_dir() {
                self.held_inside(&entry.path(), inside);
            } else if file_type.is_file()
                && let Ok(id) = FsId::of_path(entry.path())
            {
                for (held, inside) in self.held.iter().zip(inside.iter_mut()) {
                    *inside |= held.id == id;
                }
            }
        }
    }
}

/// Built from nothing, holding no file.
impl app::Module<'_> for FsHostStd {
    type Vocab = Fs;
    type View = ();

    fn new((): ()) -> Self {
        Self::default()
    }
}

/// Serves io-free's filesystem group.
impl<V: FsIo> Serve<Fs, V> for FsHostStd {
    fn serve<B: HostBuffers>(&mut self, ask: FsYield, answer: Answer<'_, V, B>) {
        match ask {
            FsYield::FileRead(path) => {
                trace!("read file {path}");

                let file = fs_path_to_std(&path)
                    .and_then(|path| self.open(path, OpenOptions::new().read(true)));
                let reply = file.and_then(|file| {
                    let mut file = file.get();
                    let mut bytes = Vec::new();
                    file.seek(SeekFrom::Start(0)).map_err(fs_error)?;
                    file.read_to_end(&mut bytes).map_err(fs_error)?;
                    Ok(bytes)
                });

                answer.reply(<V as Yields<FsFileRead>>::reply(reply));
            }
            FsYield::FileWrite(params) => {
                let reply = self.file_write(&params);
                answer.reply(<V as Yields<FsFileWrite>>::reply(reply));
            }
            FsYield::FileReadRange(params) => {
                let reply = self.file_read_range(&params);
                answer.reply(<V as Yields<FsFileReadRange>>::reply(reply));
            }
            FsYield::FileWriteRange(params) => {
                let reply = self.file_write_range(&params);
                answer.reply(<V as Yields<FsFileWriteRange>>::reply(reply));
            }
            FsYield::FileTruncate(params) => {
                trace!("truncate file {} to {}", params.path, params.len);

                let file = self.open(&params.path, OpenOptions::new().write(true));
                let reply = file.and_then(|file| file.get().set_len(params.len).map_err(fs_error));

                answer.reply(<V as Yields<FsFileTruncate>>::reply(reply));
            }
            FsYield::FileRemove(path) => {
                let reply = self.file_remove(&path);
                answer.reply(<V as Yields<FsFileRemove>>::reply(reply));
            }
            FsYield::FileCopy(FsPathPair { from, to }) => {
                let reply = self.file_copy(&from, &to);
                answer.reply(<V as Yields<FsFileCopy>>::reply(reply));
            }
            FsYield::FileSync(path) => {
                let reply = self.file_sync(&path);
                answer.reply(<V as Yields<FsFileSync>>::reply(reply));
            }
            FsYield::DirRead(path) => {
                let reply = self.dir_read(&path);
                answer.reply(<V as Yields<FsDirRead>>::reply(reply));
            }
            FsYield::DirCreate(path) => {
                trace!("create dir {path}");
                let reply = fs::create_dir_all(&path).map_err(fs_error);
                answer.reply(<V as Yields<FsDirCreate>>::reply(reply));
            }
            FsYield::DirRemove(params) => {
                let reply = self.dir_remove(&params);
                answer.reply(<V as Yields<FsDirRemove>>::reply(reply));
            }
            FsYield::DirSync(path) => {
                trace!("sync dir {path}");
                let reply = sync_dir(&path).map_err(fs_error);
                answer.reply(<V as Yields<FsDirSync>>::reply(reply));
            }
            FsYield::PathRename(FsPathPair { from, to }) => {
                let reply = self.path_rename(&from, &to);
                answer.reply(<V as Yields<FsPathRename>>::reply(reply));
            }
            FsYield::PathMeta(path) => {
                trace!("stat {path}");

                let reply = fs_path_to_std(&path).and_then(|path| {
                    let meta = fs::metadata(path).map_err(fs_error)?;
                    Ok(fs_meta(&meta))
                });

                answer.reply(<V as Yields<FsPathMeta>>::reply(reply));
            }
            FsYield::PathCanonicalize(path) => {
                let reply = self.path_canonicalize(&path);
                answer.reply(<V as Yields<FsPathCanonicalize>>::reply(reply));
            }
        }
    }
}

/// The module `app!` reads.
pub type Module<'a> = FsHostStd;

/// Its slot.
pub type Slot = slot::Fs;

/// A file held open: what it is, the path it was held at, and its
/// descriptor.
#[derive(Debug)]
struct FsHeld {
    id: FsId,
    path: String,
    file: File,
}

/// What a file is, whatever path leads to it: its device and inode.
#[cfg(unix)]
#[derive(Debug, Eq, PartialEq)]
struct FsId {
    dev: u64,
    ino: u64,
}

/// What a file is, whatever path leads to it: its volume and file index,
/// read through a handle of its own.
#[cfg(not(unix))]
#[derive(Debug, Eq, PartialEq)]
struct FsId(same_file::Handle);

#[cfg(unix)]
impl FsId {
    /// What `path` leads to, symbolic links followed, read without
    /// opening it.
    fn of_path(path: impl AsRef<Path>) -> io::Result<Self> {
        fs::metadata(path).map(|meta| Self::of_meta(&meta))
    }

    fn of_file(file: &File) -> io::Result<Self> {
        file.metadata().map(|meta| Self::of_meta(&meta))
    }

    fn of_meta(meta: &fs::Metadata) -> Self {
        use std::os::unix::fs::MetadataExt;

        Self {
            dev: meta.dev(),
            ino: meta.ino(),
        }
    }
}

#[cfg(not(unix))]
impl FsId {
    /// What `path` leads to, symbolic links followed, read through a
    /// handle opened and closed for it, which takes no lock away there.
    fn of_path(path: impl AsRef<Path>) -> io::Result<Self> {
        same_file::Handle::from_path(path).map(Self)
    }

    fn of_file(file: &File) -> io::Result<Self> {
        same_file::Handle::from_file(file.try_clone()?).map(Self)
    }
}

/// A file a request goes through: one the application holds, or one opened
/// for the request alone and closed with it.
enum FsFile<'a> {
    Held(&'a File),
    Own(File),
}

impl FsFile<'_> {
    fn get(&self) -> &File {
        match self {
            Self::Held(file) => file,
            Self::Own(file) => file,
        }
    }
}

/// The kind of a directory entry, links followed, and whether it is a link.
///
/// A dangling link is `Missing` and a link; an entry gone since the listing
/// is `Missing` and no link.
fn entry_kind(entry: &fs::DirEntry) -> (FsKind, bool) {
    let file_type = match entry.file_type() {
        Ok(file_type) => file_type,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return (FsKind::Missing, false),
        Err(_) => return (FsKind::Other, false),
    };

    if !file_type.is_symlink() {
        return (kind(file_type), false);
    }

    let path = entry.path();

    match fs::metadata(&path) {
        Ok(meta) => (kind(meta.file_type()), true),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            (FsKind::Missing, fs::symlink_metadata(&path).is_ok())
        }
        Err(_) => (FsKind::Other, true),
    }
}

#[cfg(unix)]
fn sync_dir(path: &str) -> io::Result<()> {
    File::open(path)?.sync_all()
}

#[cfg(not(unix))]
fn sync_dir(_path: &str) -> io::Result<()> {
    Ok(())
}

fn kind(file_type: fs::FileType) -> FsKind {
    if file_type.is_file() {
        FsKind::File
    } else if file_type.is_dir() {
        FsKind::Dir
    } else {
        FsKind::Other
    }
}

fn fs_meta(meta: &fs::Metadata) -> FsMeta {
    let modified = meta.modified().ok();
    let modified = modified.and_then(|time| time.duration_since(UNIX_EPOCH).ok());

    #[cfg(unix)]
    let inode = std::os::unix::fs::MetadataExt::ino(meta);
    #[cfg(not(unix))]
    let inode = 0;

    FsMeta {
        kind: kind(meta.file_type()),
        len: meta.len(),
        modified,
        inode,
    }
}

/// The group's error for `err`, kept whole when the group names no kind
/// for it. `ENOTDIR` is a missing path.
fn fs_error(err: io::Error) -> FsError {
    match err.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => FsError::NotFound,
        io::ErrorKind::AlreadyExists => FsError::AlreadyExists,
        io::ErrorKind::PermissionDenied => FsError::PermissionDenied,
        _ => FsError::failed(err),
    }
}

/// The [`FsPath`] spelling `path` exactly: its bytes on Unix, its WTF-8 on
/// Windows. An application hands a path given on its command line this
/// way, never through lossy text.
#[cfg(unix)]
pub fn fs_path_from_std(path: &Path) -> FsPath {
    use std::os::unix::ffi::OsStrExt;

    FsPath(path.as_os_str().as_bytes().to_vec())
}

/// The [`FsPath`] spelling `path` exactly: its bytes on Unix, its WTF-8 on
/// Windows. An application hands a path given on its command line this
/// way, never through lossy text.
#[cfg(windows)]
pub fn fs_path_from_std(path: &Path) -> FsPath {
    use std::os::windows::ffi::OsStrExt;

    FsPath(wtf8_encode(path.as_os_str().encode_wide()))
}

/// The [`FsPath`] spelling `path`, as text on a platform whose paths are.
#[cfg(not(any(unix, windows)))]
pub fn fs_path_from_std(path: &Path) -> FsPath {
    FsPath::from(path.to_string_lossy().into_owned())
}

/// The path `path` spells on this platform, as [`fs_path_from_std`] gives
/// it.
#[cfg(unix)]
pub fn fs_path_to_std(path: &FsPath) -> Result<Cow<'_, Path>, FsError> {
    use std::os::unix::ffi::OsStrExt;

    Ok(Cow::Borrowed(Path::new(OsStr::from_bytes(&path.0))))
}

/// The path `path` spells on this platform, as [`fs_path_from_std`] gives
/// it: bytes that are not WTF-8 fail.
#[cfg(windows)]
pub fn fs_path_to_std(path: &FsPath) -> Result<Cow<'_, Path>, FsError> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};

    if let Some(text) = path.to_str() {
        return Ok(Cow::Borrowed(Path::new(text)));
    }

    match wtf8_decode(&path.0) {
        Some(wide) => Ok(Cow::Owned(PathBuf::from(OsString::from_wide(&wide)))),
        None => Err(fs_path_invalid()),
    }
}

/// The path `path` spells on this platform: text only.
#[cfg(not(any(unix, windows)))]
pub fn fs_path_to_std(path: &FsPath) -> Result<Cow<'_, Path>, FsError> {
    match path.to_str() {
        Some(text) => Ok(Cow::Borrowed(Path::new(text))),
        None => Err(fs_path_invalid()),
    }
}

/// The failure of a path this platform cannot spell.
#[cfg(not(unix))]
fn fs_path_invalid() -> FsError {
    let err = "Path is not valid on this platform";
    FsError::failed(io::Error::new(io::ErrorKind::InvalidInput, err))
}

/// The WTF-8 of UTF-16 `units`: UTF-8, a lone surrogate written as the
/// three bytes of its code point.
#[cfg(any(windows, test))]
fn wtf8_encode(units: impl Iterator<Item = u16>) -> Vec<u8> {
    let mut bytes = Vec::new();

    for unit in char::decode_utf16(units) {
        match unit {
            Ok(c) => bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
            Err(err) => {
                let unit = err.unpaired_surrogate();
                bytes.push(0xE0 | (unit >> 12) as u8);
                bytes.push(0x80 | ((unit >> 6) & 0x3F) as u8);
                bytes.push(0x80 | (unit & 0x3F) as u8);
            }
        }
    }

    bytes
}

/// The UTF-16 units of WTF-8 `bytes`, `None` when they are not WTF-8.
#[cfg(any(windows, test))]
fn wtf8_decode(bytes: &[u8]) -> Option<Vec<u16>> {
    let mut wide = Vec::with_capacity(bytes.len());
    let mut rest = bytes;

    while let Some((&lead, tail)) = rest.split_first() {
        let (len, init, min) = match lead {
            0x00..=0x7F => (1, u32::from(lead), 0),
            0xC2..=0xDF => (2, u32::from(lead & 0x1F), 0x80),
            0xE0..=0xEF => (3, u32::from(lead & 0x0F), 0x800),
            0xF0..=0xF4 => (4, u32::from(lead & 0x07), 0x10000),
            _ => return None,
        };

        let continuation = tail.get(..len - 1)?;
        let mut point = init;

        for &byte in continuation {
            if byte & 0xC0 != 0x80 {
                return None;
            }

            point = (point << 6) | u32::from(byte & 0x3F);
        }

        if point < min || point > 0x10FFFF {
            return None;
        }

        match point.checked_sub(0x10000) {
            Some(above) => {
                wide.push(0xD800 | (above >> 10) as u16);
                wide.push(0xDC00 | (above & 0x3FF) as u16);
            }
            None => wide.push(point as u16),
        }

        rest = &tail[len - 1..];
    }

    Some(wide)
}

#[cfg(all(test, unix))]
mod tests {
    use std::{fs, os::unix::fs::symlink};

    use io_free::fs::path::FsKind;
    use tempfile::tempdir;

    use crate::fs::std::entry_kind;

    /// A link to nothing is a missing link, while a link renamed between
    /// the listing and the reading of its kind is a missing entry, not a
    /// link: io-maildir lists again on the latter, and skips the former.
    #[test]
    fn a_link_renamed_after_the_listing_is_no_link() {
        let dir = tempdir().unwrap();
        let dangling = dir.path().join("dangling");
        let renamed = dir.path().join("renamed");
        symlink(dir.path().join("gone"), &dangling).unwrap();
        symlink(dir.path(), &renamed).unwrap();

        let mut entries: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(Result::unwrap)
            .collect();
        entries.sort_by_key(fs::DirEntry::file_name);

        fs::rename(&renamed, dir.path().join("elsewhere")).unwrap();

        let listed = entries[1].file_type().unwrap();
        assert!(listed.is_symlink(), "the listing keeps the entry's type");

        assert_eq!(entry_kind(&entries[0]), (FsKind::Missing, true));
        assert_eq!(entry_kind(&entries[1]), (FsKind::Missing, false));
    }
}

#[cfg(test)]
mod wtf8 {
    use crate::fs::std::{wtf8_decode, wtf8_encode};

    /// A lone surrogate survives the trip through WTF-8, a pair stays a
    /// pair, and bytes that are not WTF-8 decode to nothing.
    #[test]
    fn utf16_units_round_trip_through_wtf8() {
        let units = [0x61, 0xD800, 0x62, 0xD83D, 0xDE00, 0xDC00];
        let bytes = wtf8_encode(units.into_iter());

        assert_eq!(
            bytes,
            b"a\xED\xA0\x80b\xF0\x9F\x98\x80\xED\xB0\x80".to_vec()
        );
        assert_eq!(wtf8_decode(&bytes), Some(units.to_vec()));
        assert_eq!(wtf8_decode("é/x".as_bytes()), Some(vec![0xE9, 0x2F, 0x78]));

        for invalid in [
            &b"\xFF"[..],
            b"\xC0\x80",
            b"\xE0\x80\x80",
            b"\xED\xA0",
            b"\xF4\x90\x80\x80",
        ] {
            assert_eq!(wtf8_decode(invalid), None, "{invalid:?}");
        }
    }
}
