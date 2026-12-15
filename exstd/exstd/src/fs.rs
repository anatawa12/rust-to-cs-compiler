// Only the types vrc-get-vpm converts from (`From<std::fs::FileType>` etc.).
// The file system itself is accessed by the hand-written IO in dotnet/r2CsNative.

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
