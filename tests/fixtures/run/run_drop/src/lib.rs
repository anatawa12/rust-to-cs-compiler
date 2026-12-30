//! Drop: values with `impl Drop`, values of a `r2cs_disposable` trait and structs holding them are
//! released (C# `Dispose`) where Rust drops them.
//!
//! A `Tracker` appends its id to the log digits when dropped, so the log shows the order.

use std::cell::Cell;
use std::pin::pin;

pub struct Tracker<'a> {
    id: u32,
    log: &'a Cell<u32>,
}

impl<'a> Tracker<'a> {
    fn new(id: u32, log: &'a Cell<u32>) -> Self {
        Tracker { id, log }
    }

    fn id(&self) -> u32 {
        self.id
    }
}

impl Drop for Tracker<'_> {
    fn drop(&mut self) {
        mark(self.log, self.id);
    }
}

fn mark(log: &Cell<u32>, digit: u32) {
    log.set(log.get() * 10 + digit);
}

fn consume(tracker: Tracker) {
    let _ = tracker.id();
}

/// Holds trackers without `impl Drop`: they are dropped in the field order.
struct Pair<'a> {
    first: Tracker<'a>,
    second: Tracker<'a>,
}

#[cfg_attr(r2cs, r2cs_disposable)]
pub trait Resource {
    fn resource_id(&self) -> u32;
}

impl Resource for Tracker<'_> {
    fn resource_id(&self) -> u32 {
        self.id
    }
}

/// `R` is released because `Resource` is `r2cs_disposable`.
fn use_resource<R: Resource>(resource: R) -> u32 {
    resource.resource_id()
}

fn make(id: u32, log: &Cell<u32>) -> Tracker<'_> {
    let tracker = Tracker::new(id, log);
    tracker
}

fn check(fail: bool) -> Result<(), ()> {
    if fail { Err(()) } else { Ok(()) }
}

fn maybe_consume(flag: bool, log: &Cell<u32>) {
    let tracker = Tracker::new(1, log);
    if flag {
        consume(tracker);
    }
    mark(log, 5);
}

fn consume_after_check(fail: bool, log: &Cell<u32>) -> Result<(), ()> {
    let tracker = Tracker::new(1, log);
    check(fail)?;
    consume(tracker);
    mark(log, 5);
    Ok(())
}

fn id_of_temporary(log: &Cell<u32>) -> u32 {
    Tracker::new(1, log).id()
}

#[cfg_attr(test, test)]
pub fn test_scope_end() {
    let log = Cell::new(0);
    {
        let _first = Tracker::new(1, &log);
        let _second = Tracker::new(2, &log);
        mark(&log, 5);
    }
    assert!(log.get() == 521);
}

#[cfg_attr(test, test)]
pub fn test_moved() {
    let log = Cell::new(0);
    let tracker = Tracker::new(1, &log);
    consume(tracker);
    mark(&log, 5);
    assert!(log.get() == 15);

    let log = Cell::new(0);
    {
        let tracker = make(1, &log);
        mark(&log, 5);
        let _ = tracker.id();
    }
    assert!(log.get() == 51);
}

#[cfg_attr(test, test)]
pub fn test_conditionally_moved() {
    let log = Cell::new(0);
    maybe_consume(true, &log);
    assert!(log.get() == 15);

    let log = Cell::new(0);
    maybe_consume(false, &log);
    assert!(log.get() == 51);

    let log = Cell::new(0);
    assert!(consume_after_check(true, &log).is_err());
    assert!(log.get() == 1);

    let log = Cell::new(0);
    assert!(consume_after_check(false, &log).is_ok());
    assert!(log.get() == 15);
}

#[cfg_attr(test, test)]
pub fn test_explicit_drop() {
    let log = Cell::new(0);
    {
        let tracker = Tracker::new(1, &log);
        drop(tracker);
        mark(&log, 5);
    }
    assert!(log.get() == 15);
}

#[cfg_attr(test, test)]
pub fn test_temporary() {
    let log = Cell::new(0);
    Tracker::new(1, &log).id();
    mark(&log, 5);
    let id = Tracker::new(2, &log).id();
    mark(&log, id + 5);
    assert!(log.get() == 1527);

    let log = Cell::new(0);
    let id = id_of_temporary(&log);
    assert!(id == 1);
    assert!(log.get() == 1);
}

#[cfg_attr(test, test)]
pub fn test_fields() {
    let log = Cell::new(0);
    {
        let _pair = Pair {
            first: Tracker::new(1, &log),
            second: Tracker::new(2, &log),
        };
        mark(&log, 5);
    }
    assert!(log.get() == 512);
}

/// An `impl Trait` of a trait method (an opaque type the caller sees as `impl Resource`).
pub trait Factory {
    fn create<'a>(&self, id: u32, log: &'a Cell<u32>) -> impl Resource + 'a;
}

struct TrackerFactory;

impl Factory for TrackerFactory {
    fn create<'a>(&self, id: u32, log: &'a Cell<u32>) -> impl Resource + 'a {
        Tracker::new(id, log)
    }
}

fn use_created<F: Factory>(factory: &F, log: &Cell<u32>) -> u32 {
    let resource = factory.create(1, log);
    mark(log, 5);
    resource.resource_id()
}

#[cfg_attr(test, test)]
pub fn test_impl_trait_of_trait_method() {
    let log = Cell::new(0);
    let id = use_created(&TrackerFactory, &log);
    assert!(id == 1);
    assert!(log.get() == 51);
}

#[cfg_attr(test, test)]
pub fn test_pin() {
    let log = Cell::new(0);
    {
        let tracker = Tracker::new(1, &log);
        // `pin!` moves the tracker into a temporary dropped at the end of the statement
        let id = pin!(tracker).id();
        mark(&log, id + 4);
    }
    assert!(log.get() == 15);
}

#[cfg_attr(test, test)]
pub fn test_disposable_trait() {
    let log = Cell::new(0);
    let id = use_resource(Tracker::new(3, &log));
    mark(&log, id);
    assert!(log.get() == 33);
}

#[cfg_attr(test, test)]
pub fn test_match_binding() {
    let log = Cell::new(0);
    match Some(Tracker::new(1, &log)) {
        Some(tracker) => mark(&log, tracker.id() + 4),
        None => {}
    }
    mark(&log, 7);
    assert!(log.get() == 517);
}

fn is_first(tracker: &Tracker) -> bool {
    tracker.id == 1
}

fn returned_id(log: &Cell<u32>) -> u32 {
    return Tracker::new(1, log).id() + 1;
}

#[cfg_attr(test, test)]
pub fn test_if_condition() {
    // dropped right after the condition
    let log = Cell::new(0);
    if is_first(&Tracker::new(1, &log)) {
        mark(&log, 5);
    } else {
        mark(&log, 6);
    }
    assert!(log.get() == 15);
}

#[cfg_attr(test, test)]
pub fn test_if_let() {
    // live through the then branch, dropped before the else branch
    let log = Cell::new(0);
    if let 1 = Tracker::new(1, &log).id() {
        mark(&log, 5);
    } else {
        mark(&log, 6);
    }
    assert!(log.get() == 51);

    let log = Cell::new(0);
    if let 2 = Tracker::new(1, &log).id() {
        mark(&log, 5);
    } else {
        mark(&log, 6);
    }
    assert!(log.get() == 16);
}

#[cfg_attr(test, test)]
pub fn test_while_condition() {
    // dropped on each evaluation
    let log = Cell::new(0);
    let mut n = 0;
    while Tracker::new(n + 1, &log).id() < 3 {
        mark(&log, 5);
        n += 1;
    }
    assert!(log.get() == 15253);
}

/// Fails if `id` is 9.
fn try_make(id: u32, log: &Cell<u32>) -> Result<Tracker<'_>, u32> {
    if id == 9 { Err(id) } else { Ok(Tracker::new(id, log)) }
}

impl Tracker<'_> {
    fn try_id(&self, log: &Cell<u32>) -> Result<u32, u32> {
        mark(log, 6);
        if self.id > 7 { Err(self.id) } else { Ok(self.id) }
    }
}

fn try_consume(tracker: Tracker, other: u32, log: &Cell<u32>) -> Result<u32, u32> {
    mark(log, 6);
    if other > 7 { Err(other) } else { Ok(tracker.id()) }
}

// the receiver is a temporary of the statement: dropped after the calls on it
fn id_of_tried(id: u32, log: &Cell<u32>) -> Option<u32> {
    let id = try_make(id, log).ok()?.try_id(log).ok()?;
    mark(log, 5);
    Some(id)
}

// the argument that throws after the value is made
fn consume_tried(id: u32, other: u32, log: &Cell<u32>) -> u32 {
    match try_consume(Tracker::new(id, log), try_make(other, log).map(|t| t.id()).unwrap_or(8), log) {
        Ok(id) => id,
        Err(e) => e * 10,
    }
}

fn let_tried(id: u32, log: &Cell<u32>) -> Result<u32, String> {
    let first = try_make(1, log).map_err(|e| e.to_string())?;
    let second = try_make(id, log).map_err(|e| e.to_string())?;
    Ok(first.id() + second.id())
}

// the binding of the value lives to the end of the arm
fn match_tried(id: u32, log: &Cell<u32>) -> u32 {
    let id = match try_make(id, log) {
        Ok(tracker) => {
            let other = try_make(tracker.id() + 1, log).map(|t| t.id()).unwrap_or(0);
            mark(log, 5);
            other
        }
        Err(e) => {
            mark(log, 6);
            e
        }
    };
    mark(log, 7);
    id
}

#[cfg_attr(test, test)]
pub fn test_throwing_calls() {
    let log = Cell::new(0);
    assert!(match_tried(1, &log) == 2);
    assert!(log.get() == 2517);
    log.set(0);
    assert!(match_tried(9, &log) == 9);
    assert!(log.get() == 67);

    let log = Cell::new(0);
    assert!(id_of_tried(1, &log) == Some(1));
    assert!(log.get() == 615);
    log.set(0);
    assert!(id_of_tried(8, &log).is_none());
    assert!(log.get() == 68);
    log.set(0);
    assert!(id_of_tried(9, &log).is_none());
    assert!(log.get() == 0);

    assert!(consume_tried(1, 2, &log) == 1);
    assert!(log.get() == 261);
    log.set(0);
    assert!(consume_tried(1, 9, &log) == 80);
    assert!(log.get() == 61);
    log.set(0);

    assert!(let_tried(2, &log) == Ok(3));
    assert!(log.get() == 21);
    log.set(0);
    assert!(let_tried(9, &log).is_err());
    assert!(log.get() == 1);
}

#[cfg_attr(test, test)]
pub fn test_closure_body() {
    let log = Cell::new(0);
    let next = |id| Tracker::new(id, &log).id() + 4;
    let id = next(1);
    mark(&log, id);
    assert!(log.get() == 15);
}

#[cfg_attr(test, test)]
pub fn test_returned_value() {
    let log = Cell::new(0);
    let id = returned_id(&log);
    mark(&log, id);
    assert!(log.get() == 12);
}

#[cfg_attr(test, test)]
pub fn test_pinned_binding() {
    let log = Cell::new(0);
    {
        // the temporary of `pin!` lives to the end of the block, as the binding
        let pinned = pin!(Tracker::new(1, &log));
        let _other = Tracker::new(2, &log);
        assert!(pinned.id() == 1);
        assert!(log.get() == 0);
    }
    // dropped in the reverse order of declaration
    assert!(log.get() == 21);
}
