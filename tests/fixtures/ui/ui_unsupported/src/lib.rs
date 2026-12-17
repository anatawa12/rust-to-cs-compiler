//! Code that the transpiler reports instead of converting it silently into something else.

pub fn c_string() -> usize {
    let s = c"abc"; //~ ERROR r2cs_unsupported_c_string
    s.count_bytes()
}

pub fn inner_trait() -> i32 {
    trait Inner { //~ ERROR r2cs_unsupported_inner_item
        fn value(&self) -> i32;
    }
    impl Inner for i32 {
        fn value(&self) -> i32 {
            *self
        }
    }
    1.value()
}

pub fn tuple_parameter((a, b): (i32, i32)) -> i32 { //~ ERROR r2cs_unsupported_parameter_pattern
    a + b
}

pub fn loop_value(n: i32) -> i32 {
    1 + loop { //~ ERROR r2cs_unsupported_loop_expr
        break n;
    }
}

pub fn continue_in_expression(values: &[Option<i32>]) -> i32 {
    let mut sum = 0;
    for value in values {
        sum += match value {
            Some(v) => *v,
            None => continue, //~ ERROR r2cs_unsupported_continue_expr
        };
    }
    sum
}
