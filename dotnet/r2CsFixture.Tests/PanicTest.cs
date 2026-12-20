using r2CsRuntime;
using VrcGetVpm;

namespace r2CsFixture.Tests;

// The messages of panic!, unreachable! and assert! in tests/fixtures/run/run_panic/, which are the
// same as the should_panic(expected) there.
public class PanicTest
{
    public static IEnumerable<object[]> Cases() =>
    [
        [nameof(crt_RunPanic.m_PanicWithoutMessage), "explicit panic"],
        [nameof(crt_RunPanic.m_PanicWithFormat), "too large: 5"],
        [nameof(crt_RunPanic.m_PanicDisplay), "value: 7"],
        [nameof(crt_RunPanic.m_PanicUnreachable), "internal error: entered unreachable code"],
        [nameof(crt_RunPanic.m_PanicUnreachableWithFormat), "internal error: entered unreachable code: value is 1"],
        [nameof(crt_RunPanic.m_PanicAssert), "assertion failed: pick(0) == 11"],
        [nameof(crt_RunPanic.m_PanicAssertWithFormat), "pick(0) is 10, not {11}"],
    ];

    [Theory]
    [MemberData(nameof(Cases))]
    public void Message(string method, string expected)
    {
        var action = typeof(crt_RunPanic).GetMethod(method)!.CreateDelegate<Action>();
        var exception = Assert.Throws<PanicException>(action);
        Assert.Equal(expected, exception.Message);
    }

    [Fact]
    public void AllPanicFunctionsAreChecked()
    {
        var checkedMethods = Cases().Select(c => (string)c[0]).ToHashSet();
        var panicMethods = typeof(crt_RunPanic).GetMethods()
            .Where(m => m.Name.StartsWith("m_Panic"))
            .Select(m => m.Name);
        Assert.Subset(checkedMethods, panicMethods.ToHashSet());
    }
}
