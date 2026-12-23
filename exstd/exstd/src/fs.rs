// The file system on System.IO: the operations that tokio::fs (exstd/extokio) runs, and the types
// vrc-get-vpm converts from (`From<std::fs::FileType>` etc.).
// .NET reports the errors by exceptions, which `IoTasks.Try` turns into `Err(io::Error)`. The
// error kinds that the exception type does not tell are checked here.

use crate::path::Path;
use excore::convert::AsRef;
use excore::io::{self, Error, ErrorKind};

#[derive(Copy, Clone)]
pub struct FileType {
    is_file: bool,
    is_dir: bool,
}

impl FileType {
    pub fn is_file(&self) -> bool {
        self.is_file
    }

    pub fn is_dir(&self) -> bool {
        self.is_dir
    }
}

#[derive(Clone)]
pub struct Metadata {
    file_type: FileType,
}

impl Metadata {
    pub fn file_type(&self) -> FileType {
        self.file_type
    }

    pub fn is_file(&self) -> bool {
        self.file_type.is_file
    }

    pub fn is_dir(&self) -> bool {
        self.file_type.is_dir
    }
}

/// A `FileStream` that other opens, renames and deletes are not blocked by (like Rust on Windows).
/// Opened by OpenOptions only: the methods are those of tokio::fs::File (the same C# type).
#[cfg_attr(r2cs, r2cs_cs_type = "System.IO.FileStream", r2cs_disposable)]
pub struct File {
    _private: (),
}

#[derive(Clone)]
pub struct OpenOptions {
    read: bool,
    write: bool,
    truncate: bool,
    create: bool,
    create_new: bool,
}

impl OpenOptions {
    pub fn new() -> Self {
        OpenOptions {
            read: false,
            write: false,
            truncate: false,
            create: false,
            create_new: false,
        }
    }

    pub fn read(&mut self, read: bool) -> &mut Self {
        self.read = read;
        self
    }

    pub fn write(&mut self, write: bool) -> &mut Self {
        self.write = write;
        self
    }

    pub fn truncate(&mut self, truncate: bool) -> &mut Self {
        self.truncate = truncate;
        self
    }

    pub fn create(&mut self, create: bool) -> &mut Self {
        self.create = create;
        self
    }

    pub fn create_new(&mut self, create_new: bool) -> &mut Self {
        self.create_new = create_new;
        self
    }

    pub fn open<P: AsRef<Path>>(&self, path: P) -> io::Result<File> {
        let path = path.as_ref().to_string_lossy();
        // System.IO.FileMode
        let mode = if self.create_new {
            1 // CreateNew
        } else if self.create && self.truncate {
            2 // Create
        } else if self.create {
            4 // OpenOrCreate
        } else if self.truncate {
            5 // Truncate
        } else {
            3 // Open
        };
        // System.IO.FileAccess
        let access = match (self.read, self.write) {
            (true, true) => 3,
            (false, true) => 2,
            _ => 1,
        };
        match net::open(&path, mode, access) {
            Ok(file) => Ok(file),
            // the exception type does not tell this, and HResult differs between runtimes
            Err(_) if self.create_new && net::exists(&path) => {
                Err(Error::new(ErrorKind::AlreadyExists, "File exists"))
            }
            Err(error) => Err(error),
        }
    }
}

pub fn metadata<P: AsRef<Path>>(path: P) -> io::Result<Metadata> {
    let path = path.as_ref().to_string_lossy();
    let (is_file, is_dir) = (net::is_file(&path), net::is_dir(&path));
    if !is_file && !is_dir {
        return Err(Error::new(ErrorKind::NotFound, "No such file or directory"));
    }
    Ok(Metadata {
        file_type: FileType { is_file, is_dir },
    })
}

pub fn create_dir_all<P: AsRef<Path>>(path: P) -> io::Result<()> {
    net::create_dir_all(&path.as_ref().to_string_lossy())
}

pub fn write<P: AsRef<Path>, C: AsRef<[u8]>>(path: P, contents: C) -> io::Result<()> {
    net::write(&path.as_ref().to_string_lossy(), contents.as_ref())
}

pub fn remove_file<P: AsRef<Path>>(path: P) -> io::Result<()> {
    let path = path.as_ref().to_string_lossy();
    // File.Delete does nothing for a missing file
    if !net::is_file(&path) {
        return Err(if net::is_dir(&path) {
            Error::new(ErrorKind::IsADirectory, "Is a directory")
        } else {
            Error::new(ErrorKind::NotFound, "No such file or directory")
        });
    }
    net::delete_file(&path)
}

pub fn remove_dir<P: AsRef<Path>>(path: P) -> io::Result<()> {
    net::delete_dir(&path.as_ref().to_string_lossy(), false)
}

pub fn remove_dir_all<P: AsRef<Path>>(path: P) -> io::Result<()> {
    net::delete_dir(&path.as_ref().to_string_lossy(), true)
}

/// Replaces the destination file, like on Rust
pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<()> {
    let from = from.as_ref().to_string_lossy();
    let to = to.as_ref().to_string_lossy();
    if !net::is_file(&from) {
        net::move_dir(&from, &to)
    } else if net::is_file(&to) {
        net::replace_file(&from, &to)
    } else {
        net::move_file(&from, &to)
    }
}

mod net {
    use super::File;
    use excore::io;

    #[cfg_attr(r2cs, r2cs_cs = "System.IO.File.Exists({path}.ToString())")]
    pub fn is_file(path: &str) -> bool {
        std::path::Path::new(path).is_file()
    }

    #[cfg_attr(r2cs, r2cs_cs = "System.IO.Directory.Exists({path}.ToString())")]
    pub fn is_dir(path: &str) -> bool {
        std::path::Path::new(path).is_dir()
    }

    pub fn exists(path: &str) -> bool {
        is_file(path) || is_dir(path)
    }

    #[cfg_attr(
        r2cs,
        r2cs_cs = "r2CsRuntime.IoTasks.Try(() => new System.IO.FileStream({path}.ToString(), (System.IO.FileMode){mode}, (System.IO.FileAccess){access}, System.IO.FileShare.ReadWrite | System.IO.FileShare.Delete, bufferSize: 1, useAsync: true))"
    )]
    // No buffering in FileStream: the transpiled code does not always dispose a file when it is
    // dropped, so a buffer could be left unwritten.
    pub fn open(path: &str, mode: i32, access: i32) -> io::Result<File> {
        let _ = (path, mode, access);
        unimplemented!()
    }

    #[cfg_attr(
        r2cs,
        r2cs_cs = "r2CsRuntime.IoTasks.Try(() => {{ System.IO.Directory.CreateDirectory({path}.ToString()); }})"
    )]
    pub fn create_dir_all(path: &str) -> io::Result<()> {
        let _ = path;
        unimplemented!()
    }

    #[cfg_attr(
        r2cs,
        r2cs_cs = "r2CsRuntime.IoTasks.Try(() => System.IO.File.WriteAllBytes({path}.ToString(), {contents}.ToArray()))"
    )]
    pub fn write(path: &str, contents: &[u8]) -> io::Result<()> {
        let _ = (path, contents);
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_cs = "r2CsRuntime.IoTasks.Try(() => System.IO.File.Delete({path}.ToString()))")]
    pub fn delete_file(path: &str) -> io::Result<()> {
        let _ = path;
        unimplemented!()
    }

    #[cfg_attr(
        r2cs,
        r2cs_cs = "r2CsRuntime.IoTasks.Try(() => System.IO.Directory.Delete({path}.ToString(), {recursive}))"
    )]
    pub fn delete_dir(path: &str, recursive: bool) -> io::Result<()> {
        let _ = (path, recursive);
        unimplemented!()
    }

    #[cfg_attr(
        r2cs,
        r2cs_cs = "r2CsRuntime.IoTasks.Try(() => System.IO.Directory.Move({from}.ToString(), {to}.ToString()))"
    )]
    pub fn move_dir(from: &str, to: &str) -> io::Result<()> {
        let _ = (from, to);
        unimplemented!()
    }

    #[cfg_attr(
        r2cs,
        r2cs_cs = "r2CsRuntime.IoTasks.Try(() => System.IO.File.Move({from}.ToString(), {to}.ToString()))"
    )]
    pub fn move_file(from: &str, to: &str) -> io::Result<()> {
        let _ = (from, to);
        unimplemented!()
    }

    #[cfg_attr(
        r2cs,
        r2cs_cs = "r2CsRuntime.IoTasks.Try(() => System.IO.File.Replace({from}.ToString(), {to}.ToString(), null))"
    )]
    pub fn replace_file(from: &str, to: &str) -> io::Result<()> {
        let _ = (from, to);
        unimplemented!()
    }
}
