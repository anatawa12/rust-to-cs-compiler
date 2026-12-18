//! Drops the transpiler cannot dispose where Rust drops them
//! (src/codegen/body/transformer/drop_scopes.rs).
//! Each `//~ ERROR` annotation names the error the transpiler reports on that line.

pub struct Resource;

impl Drop for Resource {
    fn drop(&mut self) {}
}

fn make() -> Resource {
    Resource
}

fn id(_: &Resource) -> u32 {
    0
}

// a binding of a tuple or an enum holding a value to dispose

pub fn tuple_holder() -> u32 {
    let pair = (make(), 1); //~ ERROR r2cs_unsupported_drop_in_holder
    pair.1
}

pub fn option_holder() -> bool {
    let resource = Some(make()); //~ ERROR r2cs_unsupported_drop_in_holder
    resource.is_some()
}

pub fn destructured_holder() -> u32 {
    let (resource, n) = (make(), 1);
    id(&resource) + n
}

// an assignment drops the old value

pub fn assign() -> u32 {
    let mut resource = make();
    resource = make(); //~ ERROR r2cs_unsupported_drop_on_assign
    id(&resource)
}

pub fn deferred_init(flag: bool) -> u32 {
    let resource; //~ ERROR r2cs_unsupported_drop_on_assign
    if flag {
        resource = make(); //~ ERROR r2cs_unsupported_drop_on_assign
    } else {
        resource = Resource; //~ ERROR r2cs_unsupported_drop_on_assign
    }
    id(&resource)
}

// a temporary living to the end of the block or the loop body

pub fn extended_temporary() -> u32 {
    let resource = &make(); //~ ERROR r2cs_unsupported_drop_extended_temporary
    id(resource)
}

pub fn pinned_binding() -> u32 {
    let resource = std::pin::pin!(make()); //~ ERROR r2cs_unsupported_drop_pinned_binding
    id(&resource)
}

pub fn temporary_in_while_let() {
    // the temporaries of `while let` live through the body
    while let 1 = id(&make()) {} //~ ERROR r2cs_unsupported_drop_temporary
}
