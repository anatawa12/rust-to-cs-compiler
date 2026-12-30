use crate::ffi::{OsStr, OsString};
use excore::fmt;
use exalloc::borrow::ToOwned;
use excore::convert::AsRef;
use std::ops::Deref;

fn is_sep_byte(byte: u8) -> bool {
    byte == b'/' || (cfg!(windows) && byte == b'\\')
}

/// The length of the prefix of a path of Windows: `C:`, or the two names of `\\server\share`,
/// `\\?\C:` and `\\.\COM1`, which are read the same way. 0 if there is none.
fn prefix_len(path: &[u8]) -> usize {
    if !cfg!(windows) || path.len() < 2 {
        return 0;
    }
    if path[1] == b':' && path[0].is_ascii_alphabetic() {
        return 2;
    }
    if !is_sep_byte(path[0]) || !is_sep_byte(path[1]) {
        return 0;
    }
    let mut names = 0;
    let mut index = 2;
    while index < path.len() {
        if is_sep_byte(path[index]) {
            if is_sep_byte(path[index - 1]) {
                return 0; // an empty name
            }
            names += 1;
            if names == 2 {
                return index;
            }
        }
        index += 1;
    }
    if names == 1 && !is_sep_byte(path[path.len() - 1]) {
        path.len()
    } else {
        0
    }
}

#[derive(Copy)]
pub enum Component<'a> {
    Prefix(PrefixComponent<'a>),
    RootDir,
    CurDir,
    ParentDir,
    Normal(&'a OsStr),
}

impl Clone for Component<'_> {
    fn clone(&self) -> Self {
        *self
    }
}

// the text tells the kinds apart: `Normal` is never one of the others
impl PartialEq for Component<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.as_os_str() == other.as_os_str()
    }
}

impl<'a> Component<'a> {
    pub fn as_os_str(&self) -> &OsStr {
        match self {
            Component::Prefix(s) => s.as_os_str(),
            Component::RootDir => OsStr::new("/"),
            Component::CurDir => OsStr::new("."),
            Component::ParentDir => OsStr::new(".."),
            &Component::Normal(s) => s,
        }
    }
}

#[derive(Copy)]
pub struct PrefixComponent<'a> {
    raw: &'a OsStr,
}

impl<'a> PrefixComponent<'a> {
    pub fn as_os_str(&self) -> &OsStr {
        self.raw
    }
}

impl Clone for PrefixComponent<'_> {
    fn clone(&self) -> Self {
        *self
    }
}

pub struct StripPrefixError(());

pub struct Path {
    inner: OsStr,
}

/// R2CS Native
impl Path {
    #[cfg_attr(r2cs, r2cs_native)]
    #[allow(clippy::unconditional_recursion)]
    fn from_inner(s: &OsStr) -> &Path {
        Self::from_inner(s)
    }
}

impl Path {
    pub fn new<S: AsRef<OsStr> + ?Sized>(s: &S) -> &Path {
        Path::from_inner(s.as_ref())
    }

    pub fn to_str(&self) -> Option<&str> {
        self.inner.to_str()
    }

    pub fn to_string_lossy(&self) -> Box<str> {
        self.inner.to_string_lossy()
    }

    pub fn to_path_buf(&self) -> PathBuf {
        PathBuf {
            inner: ToOwned::to_owned(&self.inner),
        }
    }

    pub fn as_os_str(&self) -> &OsStr {
        &self.inner
    }

    fn bytes(&self) -> &[u8] {
        self.inner.as_encoded_bytes()
    }

    pub fn components(&self) -> Components<'_> {
        let path = self.bytes();
        Components {
            path,
            prefix: prefix_len(path),
            root_read: false,
            position: 0,
        }
    }

    /// The last component, with the ends of the component before it and of itself
    fn last_component(&self) -> Option<(Component<'_>, usize, usize)> {
        let mut components = self.components();
        let mut last = None;
        let mut before = 0;
        while let Some(component) = components.next() {
            last = Some((component, before, components.position));
            before = components.position;
        }
        last
    }

    pub fn has_root(&self) -> bool {
        self.components().has_root()
    }

    pub fn is_absolute(&self) -> bool {
        if cfg!(windows) {
            self.has_root() && prefix_len(self.bytes()) > 0
        } else {
            self.has_root()
        }
    }

    pub fn join<P: AsRef<Path>>(&self, path: P) -> PathBuf {
        let mut buf = self.to_path_buf();
        buf.push(path);
        buf
    }

    pub fn with_extension<S: AsRef<OsStr>>(&self, extension: S) -> PathBuf {
        let mut buf = self.to_path_buf();
        buf.set_extension(extension);
        buf
    }

    pub fn file_name(&self) -> Option<&OsStr> {
        match self.last_component() {
            Some((Component::Normal(name), _, _)) => Some(name),
            _ => None,
        }
    }

    pub fn parent(&self) -> Option<&Path> {
        match self.last_component() {
            None | Some((Component::Prefix(_) | Component::RootDir, _, _)) => None,
            Some((_, before, _)) => Some(path_of(&self.bytes()[..before])),
        }
    }

    pub fn extension(&self) -> Option<&OsStr> {
        let name = self.file_name()?.as_encoded_bytes();
        let stem = file_stem_len(name);
        if stem == name.len() {
            None
        } else {
            Some(OsStr::from_encoded_bytes_unchecked(&name[stem + 1..]))
        }
    }

    pub fn file_stem(&self) -> Option<&OsStr> {
        let name = self.file_name()?.as_encoded_bytes();
        Some(OsStr::from_encoded_bytes_unchecked(&name[..file_stem_len(name)]))
    }

    pub fn starts_with<P: AsRef<Path>>(&self, base: P) -> bool {
        iter_after(self, base.as_ref()).is_some()
    }

    pub fn strip_prefix<P>(&self, base: P) -> Result<&Path, StripPrefixError>
    where
        P: AsRef<Path>,
    {
        match iter_after(self, base.as_ref()) {
            Some(mut rest) => Ok(match rest.next() {
                Some(next) => path_of(&rest.path[rest.position - next.as_os_str().len()..]),
                None => path_of(&[]),
            }),
            None => Err(StripPrefixError(())),
        }
    }
}

fn path_of(bytes: &[u8]) -> &Path {
    Path::from_inner(OsStr::from_encoded_bytes_unchecked(bytes))
}

/// The components of `path` after those of `prefix`, if `path` starts with them
fn iter_after<'a>(path: &'a Path, prefix: &Path) -> Option<Components<'a>> {
    let mut iter = path.components();
    let mut prefix = prefix.components();
    while let Some(expected) = prefix.next() {
        match iter.next() {
            Some(component) if component == expected => (),
            _ => return None,
        }
    }
    Some(iter)
}

/// The length of a file name up to its last `.`, except one at the start
fn file_stem_len(name: &[u8]) -> usize {
    let mut index = name.len();
    while index > 1 {
        index -= 1;
        if name[index] == b'.' {
            return index;
        }
    }
    name.len()
}

impl PartialEq for Path {
    fn eq(&self, other: &Self) -> bool {
        self.inner == other.inner
            || match iter_after(self, other) {
                Some(mut rest) => rest.next().is_none(),
                None => false,
            }
    }
}

impl Eq for Path {}

impl PartialEq for PathBuf {
    fn eq(&self, other: &Self) -> bool {
        self.as_path() == other.as_path()
    }
}

impl Eq for PathBuf {}

// `impl_cmp!` of std
impl PartialEq<Path> for PathBuf {
    fn eq(&self, other: &Path) -> bool {
        self.as_path() == other
    }
}

impl PartialEq<PathBuf> for Path {
    fn eq(&self, other: &PathBuf) -> bool {
        self == other.as_path()
    }
}

impl<'a> PartialEq<&'a Path> for PathBuf {
    fn eq(&self, other: &&'a Path) -> bool {
        self.as_path() == *other
    }
}

impl<'a> PartialEq<PathBuf> for &'a Path {
    fn eq(&self, other: &PathBuf) -> bool {
        *self == other.as_path()
    }
}

// consistent with PartialEq: paths with the same components (`a/b` and `a//b/`) hash the same
impl excore::hash::Hash for Path {
    fn hash<H: excore::hash::Hasher>(&self, state: &mut H) {
        for component in self.components() {
            component.as_os_str().hash(state);
        }
    }
}

impl excore::hash::Hash for PathBuf {
    fn hash<H: excore::hash::Hasher>(&self, state: &mut H) {
        excore::hash::Hash::hash(self.as_path(), state)
    }
}

impl excore::borrow::Borrow<Path> for PathBuf {
    fn borrow(&self) -> &Path {
        self.as_path()
    }
}

impl<'a> From<&'a PathBuf> for &'a Path {
    fn from(value: &'a PathBuf) -> &'a Path {
        Path::new(value.inner.as_os_str())
    }
}

pub struct PathBuf {
    inner: OsString,
}

impl PathBuf {
    pub fn as_path(&self) -> &Path {
        Path::new(&self.inner)
    }

    pub fn new() -> Self {
        Self { inner: OsString::new() }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            inner: OsString::with_capacity(capacity),
        }
    }

    #[cfg_attr(r2cs, r2cs_native)]
    pub fn into_boxed_path(self) -> Box<Path> {
        unimplemented!()
    }

    pub fn into_os_string(self) -> OsString {
        self.inner
    }

    pub fn into_string(self) -> Result<String, PathBuf> {
        self.inner.into_string().map_err(|inner| PathBuf { inner })
    }

    pub fn push<P: AsRef<Path>>(&mut self, path: P) {
        self._push(path.as_ref())
    }

    fn _push(&mut self, path: &Path) {
        let bytes = self.bytes();
        let prefix = prefix_len(bytes);
        // `C:` alone takes no separator: `C:a` is relative to the current directory of the drive
        let need_sep = !bytes.is_empty()
            && !is_sep_byte(bytes[bytes.len() - 1])
            && !(prefix == 2 && bytes.len() == 2);

        if prefix_len(path.bytes()) > 0 {
            self.inner.clear();
        } else if path.has_root() {
            // on Windows, `\a` keeps the drive
            self.inner.truncate(prefix);
        } else if need_sep {
            self.inner
                .push(OsStr::new(if cfg!(windows) { "\\" } else { "/" }));
        }

        self.inner.push(&path.inner);
    }

    pub fn pop(&mut self) -> bool {
        match self.parent().map(|p| p.bytes().len()) {
            Some(len) => {
                self.inner.truncate(len);
                true
            }
            None => false,
        }
    }

    pub fn add_extension<S: AsRef<OsStr>>(&mut self, extension: S) -> bool {
        self._add_extension(extension.as_ref())
    }

    fn _add_extension(&mut self, extension: &OsStr) -> bool {
        match self.last_component() {
            Some((Component::Normal(_), _, end)) => {
                if !extension.is_empty() {
                    self.replace_after(end, extension);
                }
                true
            }
            _ => false,
        }
    }

    pub fn set_extension<S: AsRef<OsStr>>(&mut self, extension: S) -> bool {
        self._set_extension(extension.as_ref())
    }

    fn _set_extension(&mut self, extension: &OsStr) -> bool {
        match self.last_component() {
            Some((Component::Normal(name), _, end)) => {
                let stem = file_stem_len(name.as_encoded_bytes());
                self.replace_after(end - name.len() + stem, extension);
                true
            }
            _ => false,
        }
    }

    /// Replaces what is after `end` with `.` and the extension, or with nothing if that is empty
    fn replace_after(&mut self, end: usize, extension: &OsStr) {
        validate_extension(extension);
        self.inner.truncate(end);
        if !extension.is_empty() {
            self.inner.push(OsStr::new("."));
            self.inner.push(extension);
        }
    }
}

fn validate_extension(extension: &OsStr) {
    for &b in extension.as_encoded_bytes() {
        if is_sep_byte(b) {
            panic!("extension cannot contain path separators");
        }
    }
}

impl<T: ?Sized + AsRef<OsStr>> From<&T> for PathBuf {
    fn from(value: &T) -> Self {
        Self::from(OsString::from(value))
    }
}

impl From<PathBuf> for Box<Path> {
    fn from(value: PathBuf) -> Box<Path> {
        value.into_boxed_path()
    }
}

impl From<String> for PathBuf {
    fn from(value: String) -> Self {
        Self::from(OsString::from(value))
    }
}

impl From<OsString> for PathBuf {
    fn from(value: OsString) -> Self {
        Self { inner: value }
    }
}

impl Deref for PathBuf {
    type Target = Path;

    fn deref(&self) -> &Path {
        Path::new(&self.inner)
    }
}

impl ToOwned for Path {
    type Owned = PathBuf;

    fn to_owned(&self) -> PathBuf {
        self.to_path_buf()
    }
}

impl AsRef<OsStr> for Path {
    fn as_ref(&self) -> &OsStr {
        &self.inner
    }
}

impl AsRef<OsStr> for PathBuf {
    fn as_ref(&self) -> &OsStr {
        self.inner.as_os_str()
    }
}

impl AsRef<Path> for Path {
    fn as_ref(&self) -> &Path {
        self
    }
}

impl AsRef<Path> for OsStr {
    fn as_ref(&self) -> &Path {
        Path::new(self)
    }
}

impl AsRef<Path> for OsString {
    fn as_ref(&self) -> &Path {
        Path::new(self)
    }
}

impl AsRef<Path> for str {
    fn as_ref(&self) -> &Path {
        Path::new(self)
    }
}

impl AsRef<Path> for String {
    fn as_ref(&self) -> &Path {
        Path::new(self)
    }
}

impl AsRef<Path> for PathBuf {
    fn as_ref(&self) -> &Path {
        self
    }
}

impl Clone for PathBuf {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

/// The components from the start. This one is not a `DoubleEndedIterator`.
#[cfg_attr(r2cs, r2cs_no_trait_first)]
pub struct Components<'a> {
    path: &'a [u8],
    /// The length of the prefix
    prefix: usize,
    /// The root (or `.`) at the start was looked for
    root_read: bool,
    /// The end of the last component
    position: usize,
}

impl Components<'_> {
    fn is_sep_at(&self, index: usize) -> bool {
        index < self.path.len() && is_sep_byte(self.path[index])
    }

    fn has_root(&self) -> bool {
        // the prefixes but `C:` have a root even if no separator follows
        self.prefix > 2 || self.is_sep_at(self.prefix)
    }
}

impl<'a> Iterator for Components<'a> {
    type Item = Component<'a>;

    fn next(&mut self) -> Option<Component<'a>> {
        if self.position < self.prefix {
            self.position = self.prefix;
            return Some(Component::Prefix(PrefixComponent {
                raw: OsStr::from_encoded_bytes_unchecked(&self.path[..self.prefix]),
            }));
        }
        let at_start = !self.root_read;
        self.root_read = true;
        if at_start && self.has_root() {
            if self.is_sep_at(self.position) {
                self.position += 1;
            }
            return Some(Component::RootDir);
        }
        loop {
            while self.is_sep_at(self.position) {
                self.position += 1;
            }
            let start = self.position;
            if start == self.path.len() {
                return None;
            }
            while self.position < self.path.len() && !is_sep_byte(self.path[self.position]) {
                self.position += 1;
            }
            let name = &self.path[start..self.position];
            if name == b"." {
                // only the one that starts a path counts
                if start == 0 {
                    return Some(Component::CurDir);
                }
            } else if name == b".." {
                return Some(Component::ParentDir);
            } else {
                return Some(Component::Normal(OsStr::from_encoded_bytes_unchecked(name)));
            }
        }
    }
}

// `Path::display`: the path, lossily
pub struct Display<'a> {
    path: &'a Path,
}

impl Path {
    pub fn display(&self) -> Display<'_> {
        Display { path: self }
    }
}

impl fmt::Display for Display<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.path.to_string_lossy())
    }
}

impl fmt::Debug for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, f)
    }
}

impl fmt::Debug for PathBuf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}
