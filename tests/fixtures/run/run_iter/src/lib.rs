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
    let slice = &values[1..3];
    let mut iter = slice.iter();
    assert!(iter.next_back() == Some(&3));
    assert!(iter.len() == 1);
}
