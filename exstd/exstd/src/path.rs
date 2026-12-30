use crate::ffi::{OsStr, OsString};
use excore::fmt;
use exalloc::borrow::ToOwned;
use excore::convert::AsRef;
use std::ops::Deref;

// `Path` and `PathBuf` are the C# `string`. The functions with `r2cs_cs` do not run in Rust. The
// offsets below are those of the `string`, in UTF-16.

#[cfg_attr(r2cs, r2cs_cs = "{_path}.Length")]
fn length(_path: &str) -> i32 {
    unimplemented!()
}

#[cfg_attr(r2cs, r2cs_cs = "{_path}.Substring({_start}, {_end} - {_start})")]
fn part(_path: &str, _start: i32, _end: i32) -> &str {
    unimplemented!()
}

#[cfg_attr(r2cs, r2cs_cs = "{_path}[{_index}] == {_c}")]
fn is_char_at(_path: &str, _index: i32, _c: u8) -> bool {
    unimplemented!()
}

#[cfg_attr(r2cs, r2cs_cs = "({_path}[{_index}] | 0x20) is >= 'a' and <= 'z'")]
fn is_letter_at(_path: &str, _index: i32) -> bool {
    unimplemented!()
}

fn is_sep_at(path: &str, index: i32) -> bool {
    is_char_at(path, index, b'/') || (cfg!(windows) && is_char_at(path, index, b'\\'))
}

/// The length of the prefix of a path of Windows: `C:`, or the two names of `\\server\share`,
/// `\\?\C:` and `\\.\COM1`, which are read the same way. 0 if there is none.
fn prefix_len(path: &str) -> i32 {
    let length = length(path);
    if !cfg!(windows) || length < 2 {
        return 0;
    }
    if is_char_at(path, 1, b':') && is_letter_at(path, 0) {
        return 2;
    }
    if !is_sep_at(path, 0) || !is_sep_at(path, 1) {
        return 0;
    }
    let mut names = 0;
    let mut index = 2;
    while index < length {
        if is_sep_at(path, index) {
            if is_sep_at(path, index - 1) {
                return 0; // an empty name
            }
            names += 1;
            if names == 2 {
                return index;
            }
        }
        index += 1;
    }
    if names == 1 && !is_sep_at(path, length - 1) {
        length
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

#[cfg_attr(r2cs, r2cs_cs_type = "string")]
pub struct Path(OsStr);

#[cfg_attr(r2cs, r2cs_cs = "{_s}")]
fn path_of(_s: &str) -> &Path {
    unimplemented!()
}

#[cfg_attr(r2cs, r2cs_cs = "{_s}")]
fn path_buf_of(_s: String) -> PathBuf {
    unimplemented!()
}

impl Path {
    pub fn new<S: AsRef<OsStr> + ?Sized>(s: &S) -> &Path {
        path_of(s.as_ref().text())
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    fn text(&self) -> &str {
        unimplemented!()
    }

    pub fn to_str(&self) -> Option<&str> {
        Some(self.text())
    }

    pub fn to_string_lossy(&self) -> &str {
        self.text()
    }

    pub fn to_path_buf(&self) -> PathBuf {
        path_buf_of(self.text().to_string())
    }

    pub fn as_os_str(&self) -> &OsStr {
        OsStr::new(self.text())
    }

    #[cfg_attr(
        r2cs,
        r2cs_cs = "System.IO.File.Exists({self}) || System.IO.Directory.Exists({self})"
    )]
    pub fn exists(&self) -> bool {
        unimplemented!()
    }

    pub fn components(&self) -> Components<'_> {
        let path = self.text();
        Components {
            path,
            prefix: prefix_len(path),
            root_read: false,
            position: 0,
        }
    }

    /// The last component, with the ends of the component before it and of itself
    fn last_component(&self) -> Option<(Component<'_>, i32, i32)> {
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
            self.has_root() && prefix_len(self.text()) > 0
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
            Some((_, before, _)) => Some(path_of(part(self.text(), 0, before))),
        }
    }

    pub fn extension(&self) -> Option<&OsStr> {
        let name = self.file_name()?.text();
        let stem = file_stem_len(name);
        if stem == length(name) {
            None
        } else {
            Some(OsStr::new(part(name, stem + 1, length(name))))
        }
    }

    pub fn file_stem(&self) -> Option<&OsStr> {
        let name = self.file_name()?.text();
        Some(OsStr::new(part(name, 0, file_stem_len(name))))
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
                Some(next) => {
                    let start = rest.position - length(next.as_os_str().text());
                    path_of(part(rest.path, start, length(rest.path)))
                }
                None => path_of(""),
            }),
            None => Err(StripPrefixError(())),
        }
    }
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
fn file_stem_len(name: &str) -> i32 {
    let mut index = length(name);
    while index > 1 {
        index -= 1;
        if is_char_at(name, index, b'.') {
            return index;
        }
    }
    length(name)
}

impl PartialEq for Path {
    fn eq(&self, other: &Self) -> bool {
        self.text() == other.text()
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
            excore::hash::Hash::hash(component.as_os_str(), state);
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
        value.as_path()
    }
}

#[cfg_attr(r2cs, r2cs_cs_type = "string")]
pub struct PathBuf(OsString);

impl PathBuf {
    pub fn as_path(&self) -> &Path {
        path_of(self.text())
    }

    pub fn new() -> Self {
        path_buf_of(String::new())
    }

    pub fn with_capacity(_capacity: usize) -> Self {
        PathBuf::new()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    pub fn into_boxed_path(self) -> Box<Path> {
        unimplemented!()
    }

    pub fn into_os_string(self) -> OsString {
        OsString::from(self.text())
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    pub fn into_string(self) -> Result<String, PathBuf> {
        unimplemented!()
    }

    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    fn text(&self) -> &str {
        unimplemented!()
    }

    // `&mut self` is a `ref string` in C#
    #[cfg_attr(r2cs, r2cs_cs = "{self} = {_path}")]
    fn set(&mut self, _path: String) {
        unimplemented!()
    }

    pub fn push<P: AsRef<Path>>(&mut self, path: P) {
        self._push(path.as_ref())
    }

    fn _push(&mut self, path: &Path) {
        self.set(joined(self.text(), path));
    }

    pub fn pop(&mut self) -> bool {
        match self.parent().map(|p| p.text().to_string()) {
            Some(parent) => {
                self.set(parent);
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
                    self.set(extended(self.text(), end, extension));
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
                let name = name.text();
                let end = end - length(name) + file_stem_len(name);
                self.set(extended(self.text(), end, extension));
                true
            }
            _ => false,
        }
    }
}

/// `base.push(path)`
fn joined(base: &str, path: &Path) -> String {
    let prefix = prefix_len(base);
    let length = length(base);
    let added = path.text();
    if prefix_len(added) > 0 {
        added.to_string()
    } else if path.has_root() {
        // on Windows, `\a` keeps the drive
        concat(part(base, 0, prefix), added)
    } else if length == 0
        || is_sep_at(base, length - 1)
        // `C:` alone takes no separator: `C:a` is relative to the current directory of the drive
        || (prefix == 2 && length == 2)
    {
        concat(base, added)
    } else {
        concat(concat(base, if cfg!(windows) { "\\" } else { "/" }).as_str(), added)
    }
}

/// The path up to `end`, with `.` and the extension if that is not empty
fn extended(path: &str, end: i32, extension: &OsStr) -> String {
    let extension = extension.text();
    let mut index = 0;
    while index < length(extension) {
        if is_sep_at(extension, index) {
            panic!("extension cannot contain path separators");
        }
        index += 1;
    }
    let path = part(path, 0, end);
    if extension.is_empty() {
        path.to_string()
    } else {
        concat(concat(path, ".").as_str(), extension)
    }
}

#[cfg_attr(r2cs, r2cs_cs = "{_a} + {_b}")]
fn concat(_a: &str, _b: &str) -> String {
    unimplemented!()
}

impl Default for PathBuf {
    fn default() -> Self {
        PathBuf::new()
    }
}

impl<T: ?Sized + AsRef<OsStr>> From<&T> for PathBuf {
    fn from(value: &T) -> Self {
        Path::new(value).to_path_buf()
    }
}

impl From<PathBuf> for Box<Path> {
    fn from(value: PathBuf) -> Box<Path> {
        value.into_boxed_path()
    }
}

impl From<String> for PathBuf {
    fn from(value: String) -> Self {
        path_buf_of(value)
    }
}

impl From<OsString> for PathBuf {
    fn from(value: OsString) -> Self {
        path_buf_of(value.text().to_string())
    }
}

impl Deref for PathBuf {
    type Target = Path;

    fn deref(&self) -> &Path {
        self.as_path()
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
        self.as_os_str()
    }
}

impl AsRef<OsStr> for PathBuf {
    fn as_ref(&self) -> &OsStr {
        self.as_path().as_os_str()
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
        self.as_path().to_path_buf()
    }
}

/// The components from the start. This one is not a `DoubleEndedIterator`.
#[cfg_attr(r2cs, r2cs_no_trait_first)]
pub struct Components<'a> {
    path: &'a str,
    /// The length of the prefix
    prefix: i32,
    /// The root (or `.`) at the start was looked for
    root_read: bool,
    /// The end of the last component
    position: i32,
}

impl Components<'_> {
    fn is_sep_at(&self, index: i32) -> bool {
        index < length(self.path) && is_sep_at(self.path, index)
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
                raw: OsStr::new(part(self.path, 0, self.prefix)),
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
            if start == length(self.path) {
                return None;
            }
            while self.position < length(self.path) && !is_sep_at(self.path, self.position) {
                self.position += 1;
            }
            let name = part(self.path, start, self.position);
            if name == "." {
                // only the one that starts a path counts
                if start == 0 {
                    return Some(Component::CurDir);
                }
            } else if name == ".." {
                return Some(Component::ParentDir);
            } else {
                return Some(Component::Normal(OsStr::new(name)));
            }
        }
    }
}

// `Path::display`: the path
#[cfg_attr(r2cs, r2cs_cs_type = "string")]
pub struct Display<'a>(&'a Path);

impl Path {
    #[cfg_attr(r2cs, r2cs_cs = "{self}")]
    pub fn display(&self) -> Display<'_> {
        unimplemented!()
    }
}

impl fmt::Display for Display<'_> {
    #[cfg_attr(r2cs, r2cs_cs = "{_f}.Append({self})")]
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        unimplemented!()
    }
}

impl fmt::Debug for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.text(), f)
    }
}

impl fmt::Debug for PathBuf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.text(), f)
    }
}
