//! Iterator methods of the runtime (dotnet/r2CsRuntime/Core/Iter.cs).

#[cfg_attr(test, test)]
pub fn test_sum_and_product() {
    let values = vec![1u32, 2, 3, 4];
    assert!(values.iter().sum::<u32>() == 10, "sum of references");
    assert!(values.iter().map(|x| *x as usize).sum::<usize>() == 10, "sum of mapped values");
    assert!(values.iter().product::<u32>() == 24, "product");
    let empty: Vec<i64> = Vec::new();
    assert!(empty.iter().sum::<i64>() == 0, "empty sum");
    assert!(empty.iter().product::<i64>() == 1, "empty product");
    let bytes = vec![200u8, 100];
    assert!(bytes.iter().map(|x| x / 2).sum::<u8>() == 150, "u8");
    let floats = vec![0.5f64, 0.25];
    assert!(floats.iter().sum::<f64>() == 0.75, "f64");
}

// leaves the loop over the borrowed iterator early: the iterator goes on after
fn first_even(iter: &mut impl Iterator<Item = u32>) -> Option<u32> {
    for x in iter {
        if x % 2 == 0 {
            return Some(x);
        }
    }
    None
}

#[cfg_attr(test, test)]
pub fn test_for_over_borrowed_iterator() {
    let mut iter = vec![1, 2, 3, 4, 5].into_iter();
    assert!(first_even(&mut iter) == Some(2));
    assert!(first_even(&mut iter) == Some(4));
    let mut rest = 0;
    for x in &mut iter {
        rest += x;
    }
    assert!(rest == 5);
    let mut iter = vec![1, 2, 3].into_iter();
    for x in iter.by_ref() {
        if x == 2 {
            break;
        }
    }
    assert!(iter.next() == Some(3));
}

// `DoubleEndedIterator` / `ExactSizeIterator` of the iterators of slices and `Vec`s
#[cfg_attr(test, test)]
pub fn test_slice_iter_both_ends() {
    let values = vec![1, 2, 3, 4];
    let mut iter = values.iter();
    assert!(iter.len() == 4);
    assert!(iter.next_back() == Some(&4));
    assert!(iter.next() == Some(&1));
    assert!(iter.len() == 2);
    assert!(iter.next_back() == Some(&3));
    assert!(iter.next_back() == Some(&2));
    assert!(iter.next_back() == None);
    assert!(iter.next() == None);
    let slice = vec![values[1], values[2]];
    let mut iter = slice.iter();
    assert!(iter.next_back() == Some(&3));
    assert!(iter.len() == 1);
}

// The adapters take from the iterator only what is asked of them, so the rest can be read after
#[cfg_attr(test, test)]
pub fn test_adapters_stop_early() {
    let values = vec![1, 2, 3, 4, 5, 6, 7, 8];
    let mut iter = values.iter();
    assert!(iter.by_ref().map(|x| x * 10).next() == Some(10));
    assert!(iter.by_ref().filter(|x| *x % 2 == 1).next() == Some(&3));
    let mapped = iter.by_ref().filter_map(|x| if *x > 4 { Some(x * 2) } else { None });
    assert!(mapped.take(1).collect::<Vec<_>>() == vec![10]);
    assert!(iter.next() == Some(&6));

    // `collect` to a `Result` stops at the first error
    let mut results = vec![Ok(1), Err("a"), Ok(2), Err("b")].into_iter();
    let collected: Result<Vec<i32>, &str> = results.by_ref().collect();
    assert!(collected == Err("a"));
    assert!(results.next() == Some(Ok(2)));
    let mut options = vec![Some(1), None, Some(3)].into_iter();
    let collected: Option<Vec<i32>> = options.by_ref().collect();
    assert!(collected.is_none());
    assert!(options.next() == Some(Some(3)));

    // an adapter goes on where it stopped
    let mut chained = values.iter().take(2).chain(values.iter().skip(6)).enumerate();
    assert!(chained.next() == Some((0, &1)));
    assert!(chained.by_ref().map(|(i, x)| i as i32 * x).sum::<i32>() == 2 + 14 + 24);
    assert!(chained.next().is_none());
    let mut calls = 0;
    let mut nested = values.iter().flat_map(|x| {
        calls += 1;
        vec![*x, *x]
    });
    assert!(nested.next() == Some(1) && nested.next() == Some(1) && nested.next() == Some(2));
    drop(nested);
    assert!(calls == 2);
}
