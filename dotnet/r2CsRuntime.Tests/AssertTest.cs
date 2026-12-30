namespace r2CsRuntime.Tests;

public class AssertTest
{
    [Fact]
    public void PassingAssertDoesNotBuildMessage()
    {
        Asserts.assert(true, () => { Assert.Fail("message must not be built"); return ""; });
    }

    [Fact]
    public void FailingAssertPanicsWithMessage()
    {
        var e = Assert.Throws<PanicException>(() => Asserts.assert(false, () => "add_remote_repo failed"));
        Assert.Equal("add_remote_repo failed", e.Message);
    }

    // `Err(3).unwrap()`
    [Fact]
    public void UnwrapFailedHasTheError()
    {
        Assert.Equal("called `Result::unwrap()` on an `Err` value: 3", TryHelper.UnwrapFailed<int, I32Debug>(3).Message);
    }
}
