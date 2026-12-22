//! `alloc::collections::VecDeque`: a ring buffer on a `Vec` of the slots.

use excore::fmt;

pub struct VecDeque<T> {
    /// The slots: those from `head` (wrapping around) for `len` elements are `Some`.
    buf: Vec<Option<T>>,
    head: usize,
    len: usize,
}

impl<T> VecDeque<T> {
    pub const fn new() -> VecDeque<T> {
        VecDeque {
            buf: Vec::new(),
            head: 0,
            len: 0,
        }
    }

    pub fn with_capacity(capacity: usize) -> VecDeque<T> {
        let mut deque = VecDeque::new();
        deque.reserve(capacity);
        deque
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn clear(&mut self) {
        self.buf = Vec::new();
        self.head = 0;
        self.len = 0;
    }

    pub fn reserve(&mut self, additional: usize) {
        let required = self.len + additional;
        if required <= self.buf.len() {
            return;
        }
        let mut capacity = if self.buf.is_empty() { 4 } else { self.buf.len() };
        while capacity < required {
            capacity *= 2;
        }
        // the elements move to the start of the new slots
        let mut buf = Vec::with_capacity(capacity);
        for i in 0..self.len {
            let index = self.physical(i);
            buf.push(self.buf[index].take());
        }
        while buf.len() < capacity {
            buf.push(None);
        }
        self.buf = buf;
        self.head = 0;
    }

    /// The slot of the `index`-th element.
    fn physical(&self, index: usize) -> usize {
        (self.head + index) % self.buf.len()
    }

    pub fn push_back(&mut self, value: T) {
        self.reserve(1);
        let index = self.physical(self.len);
        self.buf[index] = Some(value);
        self.len += 1;
    }

    pub fn push_front(&mut self, value: T) {
        self.reserve(1);
        self.head = (self.head + self.buf.len() - 1) % self.buf.len();
        let index = self.head;
        self.buf[index] = Some(value);
        self.len += 1;
    }

    pub fn pop_front(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let index = self.head;
        let value = self.buf[index].take();
        self.head = (self.head + 1) % self.buf.len();
        self.len -= 1;
        value
    }

    pub fn pop_back(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let index = self.physical(self.len - 1);
        self.len -= 1;
        self.buf[index].take()
    }

    pub fn front(&self) -> Option<&T> {
        self.get(0)
    }

    pub fn back(&self) -> Option<&T> {
        if self.len == 0 {
            None
        } else {
            self.get(self.len - 1)
        }
    }

    pub fn get(&self, index: usize) -> Option<&T> {
        if index < self.len {
            self.buf[self.physical(index)].as_ref()
        } else {
            None
        }
    }

    pub fn iter(&self) -> Iter<'_, T> {
        Iter {
            deque: self,
            index: 0,
        }
    }

    pub fn retain<F: FnMut(&T) -> bool>(&mut self, mut f: F) {
        let mut kept = VecDeque::with_capacity(self.len);
        while let Some(value) = self.pop_front() {
            if f(&value) {
                kept.push_back(value);
            }
        }
        self.buf = kept.buf;
        self.head = kept.head;
        self.len = kept.len;
    }
}

pub struct Iter<'a, T> {
    deque: &'a VecDeque<T>,
    index: usize,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<&'a T> {
        let item = self.deque.get(self.index)?;
        self.index += 1;
        Some(item)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rest = self.deque.len - self.index;
        (rest, Some(rest))
    }
}

pub struct IntoIter<T> {
    deque: VecDeque<T>,
}

impl<T> Iterator for IntoIter<T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.deque.pop_front()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.deque.len, Some(self.deque.len))
    }
}

impl<T> IntoIterator for VecDeque<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;

    fn into_iter(self) -> IntoIter<T> {
        IntoIter { deque: self }
    }
}

impl<'a, T> IntoIterator for &'a VecDeque<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

impl<T> FromIterator<T> for VecDeque<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> VecDeque<T> {
        let mut deque = VecDeque::new();
        deque.extend(iter);
        deque
    }
}

impl<T> Extend<T> for VecDeque<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        for value in iter {
            self.push_back(value);
        }
    }
}

impl<'a, T: 'a + Copy> Extend<&'a T> for VecDeque<T> {
    fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
        for value in iter {
            self.push_back(*value);
        }
    }
}

impl<T> Default for VecDeque<T> {
    fn default() -> VecDeque<T> {
        VecDeque::new()
    }
}

impl<T: fmt::Debug> fmt::Debug for VecDeque<T> {
    // `debug_list` of the real one (without the `{:#?}` form)
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[")?;
        for (index, value) in self.iter().enumerate() {
            if index != 0 {
                f.write_str(", ")?;
            }
            fmt::Debug::fmt(value, f)?;
        }
        f.write_str("]")
    }
}
