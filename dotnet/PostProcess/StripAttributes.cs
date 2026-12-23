using Mono.Cecil;

namespace PostProcess;

// Removes the custom attributes that only the C# compiler reads (when it compiles against this
// assembly) and that nothing reads at run time. In VPAI's DLL everything but the entry points is
// internal and no other assembly compiles against it, so they are dead weight: the nullable
// annotations alone are a CustomAttribute row on nearly every generic parameter of the witnesses.
//
// Also removed, for their size: the state machine attributes and DebuggerHidden / DebuggerStepThrough
// (about 14 KB, most of it the type name in each AsyncStateMachine). Without them a stack trace
// shows the frame of an async method as `<m_F>d__N.MoveNext()`, not `F(..)`; the debugger steps
// into the compiler's code.
//
// Kept, as the runtime, Unity or a debugger reads them: IsByRefLike, InternalsVisibleTo,
// RuntimeCompatibility, CompilationRelaxations, Debuggable, DefaultMember, AttributeUsage, the
// other Debugger* attributes, Unity's attributes.
sealed class StripAttributes : IPass
{
    static readonly HashSet<string> CompileTimeOnly =
    [
        "System.ObsoleteAttribute",
        "System.ParamArrayAttribute",
        "System.Runtime.CompilerServices.AsyncMethodBuilderAttribute",
        "System.Runtime.CompilerServices.CompilerFeatureRequiredAttribute",
        "System.Runtime.CompilerServices.CompilerGeneratedAttribute",
        "System.Runtime.CompilerServices.EmbeddedAttribute",
        "System.Runtime.CompilerServices.ExtensionAttribute",
        "System.Runtime.CompilerServices.ExtensionMarkerAttribute",
        "System.Runtime.CompilerServices.InterpolatedStringHandlerAttribute",
        "System.Runtime.CompilerServices.InterpolatedStringHandlerArgumentAttribute",
        "System.Runtime.CompilerServices.IsReadOnlyAttribute",
        "System.Runtime.CompilerServices.IsUnmanagedAttribute",
        "System.Runtime.CompilerServices.NativeIntegerAttribute",
        "System.Runtime.CompilerServices.NullableAttribute",
        "System.Runtime.CompilerServices.NullableContextAttribute",
        "System.Runtime.CompilerServices.NullablePublicOnlyAttribute",
        "System.Runtime.CompilerServices.OverloadResolutionPriorityAttribute",
        "System.Runtime.CompilerServices.ParamCollectionAttribute",
        "System.Runtime.CompilerServices.RefSafetyRulesAttribute",
        "System.Runtime.CompilerServices.RequiredMemberAttribute",
        "System.Runtime.CompilerServices.ScopedRefAttribute",
        "System.Runtime.CompilerServices.TupleElementNamesAttribute",
        // the marker of the unions in the generated code (Compat.cs)
        "System.Runtime.CompilerServices.UnionAttribute",
        "Microsoft.CodeAnalysis.EmbeddedAttribute",
        // not compile time only, see above
        "System.Runtime.CompilerServices.AsyncStateMachineAttribute",
        "System.Runtime.CompilerServices.IteratorStateMachineAttribute",
        "System.Diagnostics.DebuggerHiddenAttribute",
        "System.Diagnostics.DebuggerStepThroughAttribute",
    ];

    // the nullable flow attributes (NotNullWhen, MaybeNull, ...)
    const string CodeAnalysisNamespace = "System.Diagnostics.CodeAnalysis";

    public string Name => "strip-attributes";

    readonly Dictionary<string, int> _removed = [];

    public string Run(ModuleDefinition module)
    {
        Strip(module.Assembly);
        Strip(module);
        foreach (var type in module.GetTypes()) StripType(type);
        var total = _removed.Values.Sum();
        var top = string.Join(", ", _removed.OrderByDescending(kv => kv.Value).Take(3).Select(kv => $"{kv.Key} {kv.Value}"));
        return $"{total} attributes removed ({top}, ...)";
    }

    void StripType(TypeDefinition type)
    {
        Strip(type);
        StripGenericParameters(type);
        foreach (var iface in type.Interfaces) Strip(iface);
        foreach (var field in type.Fields) Strip(field);
        foreach (var property in type.Properties) Strip(property);
        foreach (var @event in type.Events) Strip(@event);
        foreach (var method in type.Methods)
        {
            Strip(method);
            Strip(method.MethodReturnType);
            StripGenericParameters(method);
            foreach (var parameter in method.Parameters) Strip(parameter);
        }
    }

    void StripGenericParameters(IGenericParameterProvider provider)
    {
        if (!provider.HasGenericParameters) return;
        foreach (var parameter in provider.GenericParameters)
        {
            Strip(parameter);
            foreach (var constraint in parameter.Constraints) Strip(constraint);
        }
    }

    void Strip(ICustomAttributeProvider provider)
    {
        if (!provider.HasCustomAttributes) return;
        var attributes = provider.CustomAttributes;
        for (var i = attributes.Count - 1; i >= 0; i--)
        {
            var type = attributes[i].AttributeType;
            if (!CompileTimeOnly.Contains(type.FullName) && type.Namespace != CodeAnalysisNamespace) continue;
            attributes.RemoveAt(i);
            _removed[type.Name] = _removed.GetValueOrDefault(type.Name) + 1;
        }
    }
}
