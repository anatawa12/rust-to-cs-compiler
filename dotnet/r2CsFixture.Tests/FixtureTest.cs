using System.Reflection;
using VrcGetVpm;

namespace r2CsFixture.Tests;

// Runs every `pub fn test_*` of the crates under tests/fixtures/run/, transpiled into Generated/ by
// run-test.sh. The same functions pass `cargo test` in Rust (tests/run.rs), so a failure here is a
// difference of the C# output from Rust. A failed assert! is a PanicException.
// An `async_test_*` fn returns a future (a RustTask), which is run to the end on this thread.
public class FixtureTest
{
    private const string FixturePrefix = "crt_Run";

    private static IEnumerable<MethodInfo> TestMethods() =>
        typeof(FixtureTest).Assembly.GetTypes()
            .Where(type => type.Namespace == "VrcGetVpm" && OuterMost(type).Name.StartsWith(FixturePrefix))
            .SelectMany(type => type.GetMethods(BindingFlags.Public | BindingFlags.Static | BindingFlags.DeclaredOnly))
            .Where(method => (method.Name.StartsWith("m_Test") || method.Name.StartsWith("m_AsyncTest"))
                             && method.GetParameters().Length == 0);

    private static Type OuterMost(Type type) => type.DeclaringType is { } outer ? OuterMost(outer) : type;

    public static IEnumerable<object[]> Tests() =>
        TestMethods().Select(method => new object[] { $"{method.DeclaringType!.FullName}.{method.Name}" });

    [Fact]
    public void FixturesAreGenerated() => Assert.NotEmpty(TestMethods());

    [Theory]
    [MemberData(nameof(Tests))]
    public void Run(string name)
    {
        var method = TestMethods().Single(m => $"{m.DeclaringType!.FullName}.{m.Name}" == name);
        try
        {
            if (method.Name.StartsWith("m_AsyncTest"))
                r2CsRuntime.SingleThreadContext.Run(() => (r2CsRuntime.RustTask<ValueTuple>)method.Invoke(null, null)!);
            else
                method.Invoke(null, null);
        }
        catch (TargetInvocationException e) when (e.InnerException is { } inner)
        {
            System.Runtime.ExceptionServices.ExceptionDispatchInfo.Capture(inner).Throw();
        }
    }
}
