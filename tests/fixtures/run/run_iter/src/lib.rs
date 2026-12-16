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
