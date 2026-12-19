namespace r2CsRuntime.Tests;

internal static class TestTasks
{
    // a test that waits longer than this has hung
    public static T Run<T>(Func<RustTask<T>> body) => SingleThreadContext.Run(body, TimeSpan.FromSeconds(30));
}
