//! Closures: async closures, and closures with some of their parameters typed.
//!
//! An `async_test_*` fn is a test that returns a future: r2CsFixture.Tests runs it to the end,
//! and in Rust the `#[test]` of the same name in `tests` blocks on it.

// Only some parameters typed: the transpiler types all of them
#[cfg_attr(test, test)]
pub fn test_partially_typed_closure() {
    let add = |a: i32, b| a + b;
    assert!(add(1, 2) == 3);
    let pick = |flag, a: &str, b: &str| if flag { a.len() } else { b.len() };
    assert!(pick(true, "abc", "de") == 3);
    assert!(pick(false, "abc", "de") == 2);
}

async fn double(x: i32) -> i32 {
    x * 2
}

// `async |x| ..` returns the future of its body
pub async fn async_test_async_closure() {
    let offset = 10;
    let f = async |x: i32| double(x).await + offset;
    assert!(f(1).await == 12);

    let results = futures::future::join_all([1, 2, 3].iter().map(async |x| double(*x).await)).await;
    assert!(results == vec![2, 4, 6]);
}

// An async closure that returns early, and borrows the parts of a pair by a pattern, as
// vrc-get-vpm's `update_cache` (a `ref mut` binding to an `i32` would be a copy in C#)
pub async fn async_test_async_closure_return() {
    let mut pairs = vec![
        ("one".to_string(), vec![1]),
        ("two".to_string(), vec![2, 3]),
    ];
    let found = futures::future::join_all(pairs.iter_mut().map(async |(name, values)| {
        if values.len() == 1 {
            return None;
        }
        name.push('!');
        values.push(4);
        Some(double(values.len() as i32).await)
    }))
    .await;
    assert!(found == vec![None, Some(6)]);
    assert!(pairs[0].0 == "one");
    assert!(pairs[1].0 == "two!");
    assert!(pairs[1].1 == vec![2, 3, 4]);
}

// `r2cs_impl_cs_type`: the `impl AsyncRead` these return is a NetworkBody in C#, not the interface
// of AsyncRead, and `read_to_end` is the overload for it. The `impl Future` of the method of the
// trait stays a task.
#[cfg_attr(r2cs, r2cs_impl_cs_type = "r2CsRuntime.NetworkBody")]
#[cfg_attr(
    r2cs,
    r2cs_cs = "new r2CsRuntime.NetworkBody(new System.IO.MemoryStream({bytes}.ToArray()))"
)]
fn body(bytes: &[u8]) -> impl futures::io::AsyncRead + Unpin + use<> {
    futures::io::Cursor::new(bytes.to_vec())
}

trait Source {
    #[cfg_attr(r2cs, r2cs_impl_cs_type = "r2CsRuntime.NetworkBody")]
    fn open(
        &self,
    ) -> impl Future<Output = std::io::Result<impl futures::io::AsyncRead + Unpin>>;
}

struct Bytes(Vec<u8>);

impl Source for Bytes {
    #[cfg_attr(r2cs, r2cs_impl_cs_type = "r2CsRuntime.NetworkBody")]
    async fn open(&self) -> std::io::Result<impl futures::io::AsyncRead + Unpin> {
        Ok(body(&self.0))
    }
}

async fn read_all(source: &impl Source) -> std::io::Result<Vec<u8>> {
    use futures::io::AsyncReadExt;
    let mut stream = source.open().await?;
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).await?;
    Ok(bytes)
}

pub async fn async_test_impl_cs_type() {
    use futures::io::AsyncReadExt;
    let mut bytes = vec![1u8];
    let mut stream = body(&[2, 3]);
    assert!(stream.read_to_end(&mut bytes).await.unwrap() == 2);
    assert!(bytes == vec![1, 2, 3]);
    assert!(read_all(&Bytes(vec![4, 5])).await.unwrap() == vec![4, 5]);
}

#[cfg(test)]
mod tests {
    #[test]
    fn async_test_impl_cs_type() {
        futures::executor::block_on(super::async_test_impl_cs_type());
    }

    #[test]
    fn async_test_async_closure() {
        futures::executor::block_on(super::async_test_async_closure());
    }

    #[test]
    fn async_test_async_closure_return() {
        futures::executor::block_on(super::async_test_async_closure_return());
    }
}
