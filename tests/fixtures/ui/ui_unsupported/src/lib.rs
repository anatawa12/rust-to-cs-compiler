//! Code that the transpiler reports instead of converting it silently into something else.

pub fn c_string() -> usize {
    let s = c"abc"; //~ ERROR r2cs_unsupported_c_string
    s.count_bytes()
}

pub fn inner_module() -> i32 {
    mod inner { //~ ERROR r2cs_unsupported_inner_item
        pub fn value() -> i32 {
            1
        }
    }
    inner::value()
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
