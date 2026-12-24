using Mono.Cecil;
using Mono.Cecil.Cil;

namespace PostProcess;

// Makes the body of `IAsyncStateMachine.SetStateMachine` of the state machines that the C# compiler
// writes for the async methods of RustTask (the builder `r2CsRuntime.RustTaskBuilder<T>`) `throw null`.
//
// The compiler's body passes the state machine to the builder (`<>t__builder.SetStateMachine(sm)`).
// A builder of .NET calls it when it boxes the state machine at the first suspension, to tell the
// boxed copy where it is. RustTaskBuilder boxes it in `Start` and keeps the box in the RustTask,
// so it never calls it, and its SetStateMachine only throws. Only a builder calls the method, so it
// is not reached; StubUnreached keeps it, as it implements an interface method. The state machines
// of the builders of .NET (`async Task`, `async void` written by hand) keep theirs: Mono's builders
// call it.
sealed class StubSetStateMachine : IPass
{
    public string Name => "stub-set-state-machine";

    public string Run(ModuleDefinition module)
    {
        var stubbed = 0;
        var bytes = 0;
        foreach (var type in module.GetTypes())
        {
            if (!type.Interfaces.Any(i => i.InterfaceType.FullName == "System.Runtime.CompilerServices.IAsyncStateMachine")) continue;
            if (!type.Fields.Any(f => !f.IsStatic && f.FieldType.GetElementType().FullName == "r2CsRuntime.RustTaskBuilder`1")) continue;
            var method = type.Methods.SingleOrDefault(m => m.Name.EndsWith("SetStateMachine") && m.Parameters.Count == 1);
            if (method is not { HasBody: true }) continue;
            var body = method.Body;
            bytes += body.CodeSize - 2;
            body.Instructions.Clear();
            body.Variables.Clear();
            body.ExceptionHandlers.Clear();
            var il = body.GetILProcessor();
            il.Emit(OpCodes.Ldnull);
            il.Emit(OpCodes.Throw);
            stubbed++;
        }
        return $"{stubbed} methods stubbed ({bytes} bytes of IL)";
    }
}
