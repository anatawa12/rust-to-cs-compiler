//! Closures: async closures, and closures with some of their parameters typed.
//!
//! An `async_test_*` fn is a test that returns a future: r2CsFixture.Tests runs it to the end,
//! and in Rust the `#[test]` of the same name in `tests` blocks on it.

// Only some parameters typed: the transpiler types all of them
#[cfg_attr(test, test)]
pub fn test_partially_typed_closure() {
    let add = |a: i32, b| a + b;
    assert!(add(1, 2) == 3);
    let pick = |flag, a: &str, b: &str| if flag { a.as_bytes().len() } else { b.as_bytes().len() };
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

async fn small(x: i32) -> Result<i32, String> {
    std::future::ready(()).await;
    if x > 100 { Err(format!("large {x}")) } else { Ok(x) }
}

async fn check(x: i32) -> Result<(), String> {
    small(x).await?;
    Ok(())
}

// a function that returns a future, not an async fn
fn returned(x: i32) -> impl Future<Output = Result<i32, String>> {
    async move {
        let y = small(x).await?;
        Ok(y + 1)
    }
}

fn boxed_len(x: i32) -> impl Future<Output = Result<usize, usize>> {
    async move { small(x).await.map(|x| x as usize).map_err(|e| e.as_bytes().len()) }
}

async fn joined(a: i32, b: i32) -> Result<i32, String> {
    let (a, b) = futures::try_join!(small(a), returned(b))?;
    Ok(a + b)
}

// a task as a value gives the `Result`
async fn as_value(x: i32) -> bool {
    let task = small(x);
    task.await.is_ok()
}

async fn condition(a: bool, x: i32) -> bool {
    a && small(x).await.map(|x| x == 1).unwrap_or(false)
}

async fn matched(x: i32) -> String {
    match small(x).await {
        Ok(x) => x.to_string(),
        Err(e) => match check(1).await {
            Ok(()) => e,
            Err(_) => "unreachable".to_string(),
        },
    }
}

async fn both_arms(x: i32) -> Result<i32, String> {
    let y = match small(x).await {
        Ok(x) => small(x * 2).await?,
        Err(e) if small(1).await.is_ok() && e.as_bytes().len() == 9 => small(8).await?,
        Err(e) => return Err(e),
    };
    Ok(y + 1)
}

async fn mapped_task(x: i32) -> Result<usize, String> {
    use futures::TryFutureExt;
    let y = small(x).map_ok(|x| x + 1).await?;
    small(y).map_ok(|x| x.to_string().as_bytes().len()).await
}

async fn in_block(x: i32) -> Result<i32, String> {
    let result: Result<i32, String> = async {
        check(x).await?;
        Ok(small(x).await? * 2)
    }
    .await;
    match result {
        Ok(x) => Ok(x),
        Err(e) => Err(format!("block {e}")),
    }
}

pub async fn async_test_throwing() {
    assert!(joined(1, 2).await == Ok(4));
    assert!(joined(101, 2).await == Err("large 101".to_string()));
    assert!(joined(1, 102).await == Err("large 102".to_string()));
    assert!(boxed_len(3).await == Ok(3) && boxed_len(300).await == Err(9));
    assert!(as_value(1).await && !as_value(101).await);
    assert!(condition(true, 1).await && !condition(true, 101).await && !condition(false, 1).await);
    assert!(matched(1).await == "1" && matched(101).await == "large 101");
    assert!(both_arms(2).await == Ok(5) && both_arms(101).await == Ok(9));
    assert!(both_arms(60).await.is_err() && both_arms(1000).await == Err("large 1000".to_string()));
    assert!(mapped_task(9).await == Ok(2));
    assert!(mapped_task(100).await == Err("large 101".to_string()) && mapped_task(101).await.is_err());
    assert!(in_block(2).await == Ok(4));
    assert!(in_block(200).await == Err("block large 200".to_string()));
    let results = futures::future::join_all([1, 101].into_iter().map(small)).await;
    assert!(results[0] == Ok(1) && results[1].is_err());
}

#[cfg(test)]
mod tests {
    #[test]
    fn async_test_throwing() {
        futures::executor::block_on(super::async_test_throwing());
    }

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
