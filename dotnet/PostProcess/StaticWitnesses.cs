using Mono.Cecil;
using Mono.Cecil.Cil;
using Mono.Cecil.Rocks;

namespace PostProcess;

// Makes the methods of the witness structs that are never a type argument static methods of the
// class the struct is in, and removes the struct.
//
// A witness (a struct without fields that implements the interface of a trait) is passed as a
// type argument where the code is generic over the impl. Once Inline has made the calls of the
// concrete ones direct (Devirtualize.cs: `default(W).m_F(..)` is `ldloca V; dup; initobj W;
// <arguments>; call W::m_F`), many are only called so: the struct is then only where its methods
// are, and costs its rows (TypeDef, NestedClass, ClassLayout, InterfaceImpl), the stubs of the
// methods of the interface that are not reached, and the address pushed at each call.
//
// Taken: a struct without fields or other members than instance methods, in a
// class without type parameters, outside the --keep-public namespaces, that the module mentions
// only as the type of a local, in `initobj`, and as the type of the method of a `call` whose
// `this` is the address of such a local (or the `this` of a method of the struct itself). Not
// those in a type argument, a signature, a field, a `constrained.`, or a `ldftn`.
//
// The type parameters of a generic witness become the first type parameters of its methods
// (`W<A, B>::m_F<C>` is `Name<A, B, C>`).
//
// The methods are named `<the name Rename gives the struct>_<method>` (`Display_for_Error_Fmt`),
// which Rename keeps. The stubs (StubUnreached.cs) go with the struct: nothing calls them.
// Runs after Inline and before TreeShake, which removes the interfaces left without a use.
sealed class StaticWitnesses(IReadOnlyCollection<string> keepPublic) : IPass
{
    public string Name => "static-witnesses";

    public string Run(ModuleDefinition module)
    {
        var candidates = new HashSet<TypeDefinition>();
        foreach (var type in module.GetTypes())
        {
            if (!type.IsValueType || type.IsEnum || type.HasFields || type.HasNestedTypes || type.HasProperties || type.HasEvents) continue;
            if (type.DeclaringType == null || type.DeclaringType.HasGenericParameters || type.DeclaringType.IsInterface) continue;
            if (type.Methods.Any(m => m.IsStatic || m.IsConstructor || !m.HasBody || m.HasPInvokeInfo)) continue;
            var top = type;
            while (top.DeclaringType != null) top = top.DeclaringType;
            if (keepPublic.Contains(top.Namespace)) continue;
            candidates.Add(type);
        }

        var bad = new HashSet<TypeDefinition>();
        // the candidate the type is (an instance of)
        TypeDefinition? Candidate(TypeReference? reference)
        {
            if (reference is GenericInstanceType instance) reference = instance.ElementType;
            if (reference == null || reference is GenericParameter || reference is TypeSpecification) return null;
            TypeDefinition? definition;
            try { definition = reference.Resolve(); }
            catch (AssemblyResolutionException) { return null; }
            return definition != null && candidates.Contains(definition) ? definition : null;
        }
        // any mention of the type, also inside another type
        void Mention(TypeReference? reference)
        {
            switch (reference)
            {
                case null or GenericParameter:
                    break;
                case GenericInstanceType instance:
                    Mention(instance.ElementType);
                    foreach (var argument in instance.GenericArguments) Mention(argument);
                    break;
                case TypeSpecification specification:
                    Mention(specification.ElementType);
                    break;
                default:
                    if (Candidate(reference) is { } definition) bad.Add(definition);
                    break;
            }
        }
        // the type arguments of a use of a witness itself
        void Arguments(TypeReference? reference)
        {
            if (reference is GenericInstanceType instance) foreach (var argument in instance.GenericArguments) Mention(argument);
        }
        void Signature(IMethodSignature signature)
        {
            Mention(signature.ReturnType);
            foreach (var parameter in signature.Parameters) Mention(parameter.ParameterType);
        }
        void Constraints(IGenericParameterProvider provider)
        {
            foreach (var parameter in provider.GenericParameters)
            foreach (var constraint in parameter.Constraints) Mention(constraint.ConstraintType);
        }

        // the uses to rewrite, by method
        var plans = new Dictionary<MethodDefinition, List<(TypeDefinition Witness, List<Instruction> Remove)>>();
        foreach (var type in module.GetTypes())
        {
            Mention(type.BaseType);
            // the interfaces of a witness may name itself only in their arguments, which is a use
            foreach (var implemented in type.Interfaces) Mention(implemented.InterfaceType);
            Constraints(type);
            foreach (var field in type.Fields) Mention(field.FieldType);
            foreach (var method in type.Methods)
            {
                Signature(method);
                Constraints(method);
                foreach (var overridden in method.Overrides)
                {
                    Mention(overridden.DeclaringType);
                    if (overridden is GenericInstanceMethod generic) foreach (var argument in generic.GenericArguments) Mention(argument);
                }
                if (!method.HasBody) continue;
                Body(method);
            }
        }

        void Body(MethodDefinition method)
        {
            var body = method.Body;
            var self = candidates.Contains(method.DeclaringType) ? method.DeclaringType : null;
            // the witnesses this method touches (also by a local variable that no instruction uses)
            var touched = new HashSet<TypeDefinition>();
            foreach (var variable in body.Variables)
            {
                if (Candidate(variable.VariableType) is not { } local)
                {
                    Mention(variable.VariableType);
                    continue;
                }
                Arguments(variable.VariableType);
                touched.Add(local);
            }
            foreach (var handler in body.ExceptionHandlers) Mention(handler.CatchType);

            if (self != null) touched.Add(self);
            foreach (var instruction in body.Instructions)
            {
                switch (instruction.Operand)
                {
                    case VariableDefinition variable when Candidate(variable.VariableType) is { } witness:
                        touched.Add(witness);
                        break;
                    case TypeReference type:
                        if (instruction.OpCode.Code == Code.Initobj && Candidate(type) is { } initialized)
                        {
                            touched.Add(initialized);
                            Arguments(type);
                        }
                        else Mention(type);
                        break;
                    case MethodReference reference:
                        if (reference is GenericInstanceMethod generic) foreach (var argument in generic.GenericArguments) Mention(argument);
                        Signature(reference);
                        if (Candidate(reference.DeclaringType) is { } called)
                        {
                            if (instruction.OpCode.Code == Code.Call) touched.Add(called);
                            else bad.Add(called);
                            Arguments(reference.DeclaringType);
                        }
                        else Mention(reference.DeclaringType);
                        break;
                    case FieldReference field:
                        Mention(field.DeclaringType);
                        Mention(field.FieldType);
                        break;
                    case CallSite site:
                        Signature(site);
                        break;
                }
            }
            if (touched.Count == 0) return;

            var stacks = FoldCompletedAwaits.Stacks(method);
            if (stacks == null)
            {
                bad.UnionWith(touched);
                return;
            }
            // the pushes of the address of a witness (of a local, or `this`), and what pops each
            bool IsThis(Instruction instruction) => self != null && instruction.OpCode.Code is Code.Ldarg_0
                || instruction.OpCode.Code is Code.Ldarg or Code.Ldarg_S && instruction.Operand == body.ThisParameter;
            TypeDefinition? Pushed(Instruction instruction)
            {
                if (instruction.OpCode.Code is Code.Ldloca or Code.Ldloca_S && instruction.Operand is VariableDefinition variable) return Candidate(variable.VariableType);
                return self != null && IsThis(instruction) ? self : null;
            }
            var users = new Dictionary<Instruction, List<Instruction>>();
            foreach (var instruction in body.Instructions)
            {
                if (Pushed(instruction) != null) users.TryAdd(instruction, []);
                // any other use of a witness local, or of `this`
                else if (instruction.Operand is VariableDefinition variable && Candidate(variable.VariableType) is { } witness) bad.Add(witness);
                else if (self != null && instruction.OpCode.Code is Code.Ldarga or Code.Ldarga_S or Code.Starg or Code.Starg_S && instruction.Operand == body.ThisParameter) bad.Add(self);
            }
            foreach (var instruction in body.Instructions)
            {
                if (!stacks.TryGetValue(instruction, out var stack)) continue;
                var pops = Inline.Pops(method, instruction, stack.Length);
                for (var i = Math.Max(0, stack.Length - Math.Max(pops, 0)); i < stack.Length; i++)
                    if (stack[i] is { } push && users.TryGetValue(push, out var list)) list.Add(instruction);
            }
            var removals = new Dictionary<TypeDefinition, List<Instruction>>();
            foreach (var (push, list) in users)
            {
                var witness = Pushed(push)!;
                if (!stacks.ContainsKey(push))
                {
                    // unreachable code
                    bad.Add(witness);
                    continue;
                }
                if (!removals.TryGetValue(witness, out var remove)) removals[witness] = remove = [];
                remove.Add(push);
                foreach (var user in list)
                {
                    switch (user.OpCode.Code)
                    {
                        case Code.Dup:
                            remove.Add(user);
                            break;
                        case Code.Initobj when Candidate((TypeReference)user.Operand) == witness:
                            remove.Add(user);
                            break;
                        case Code.Call when user.Operand is MethodReference reference && Candidate(reference.DeclaringType) == witness
                            && stacks[user] is var stack && stack.Length >= reference.Parameters.Count + 1 && stack[stack.Length - reference.Parameters.Count - 1] == push:
                            break;
                        default:
                            bad.Add(witness);
                            break;
                    }
                }
            }
            // every call of a method of a witness has such a `this`
            foreach (var instruction in body.Instructions)
                if (instruction.OpCode.Code == Code.Call && instruction.Operand is MethodReference reference && Candidate(reference.DeclaringType) is { } witness
                    && !(stacks.TryGetValue(instruction, out var stack) && stack.Length >= reference.Parameters.Count + 1
                         && stack[stack.Length - reference.Parameters.Count - 1] is { } push && users.ContainsKey(push) && Pushed(push) == witness))
                    bad.Add(witness);
            // a `dup` of the address must be for the `initobj`: both go, or neither
            foreach (var (witness, remove) in removals)
                if (remove.Count(i => i.OpCode.Code == Code.Dup) != remove.Count(i => i.OpCode.Code == Code.Initobj)) bad.Add(witness);
            plans[method] = removals.Select(x => (x.Key, x.Value)).ToList();
        }

        var made = candidates.Where(c => !bad.Contains(c)).ToList();
        var good = made.ToHashSet();
        int bytes = 0, methods = 0, stubs = 0;
        foreach (var (method, plan) in plans)
        {
            var remove = plan.Where(p => good.Contains(p.Witness)).SelectMany(p => p.Remove).ToHashSet();
            var body = method.Body;
            var locals = body.Variables.Where(v => Candidate(v.VariableType) is { } w && good.Contains(w)).ToList();
            if (remove.Count == 0 && locals.Count == 0) continue;
            var before = body.Instructions.Sum(i => i.GetSize());
            body.SimplifyMacros();
            var referenced = DropWitnessInit.Referenced(method);
            // from the end: one that is pointed at takes the place of the next
            foreach (var instruction in body.Instructions.Where(remove.Contains).Reverse().ToList())
            {
                if (!referenced.Contains(instruction))
                {
                    body.Instructions.Remove(instruction);
                    continue;
                }
                var next = instruction.Next;
                if (next == null || referenced.Contains(next))
                {
                    instruction.OpCode = OpCodes.Nop;
                    instruction.Operand = null;
                    continue;
                }
                instruction.OpCode = next.OpCode;
                instruction.Operand = next.Operand;
                body.Instructions.Remove(next);
            }
            if (method.DebugInformation.Scope is { } scope) DropScope(scope, locals);
            foreach (var local in locals) body.Variables.Remove(local);
            body.OptimizeMacros();
            bytes += before - body.Instructions.Sum(i => i.GetSize());
        }

        // the calls of the methods of the generic ones: the type arguments of the witness come
        // first in those of the method
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
        {
            if (!method.HasBody) continue;
            foreach (var instruction in method.Body.Instructions)
            {
                if (instruction.Operand is not MethodReference reference || reference.DeclaringType is not GenericInstanceType instance) continue;
                if (Candidate(instance) is not { } witness || !good.Contains(witness)) continue;
                var definition = reference.Resolve();
                var call = new GenericInstanceMethod(definition);
                foreach (var argument in instance.GenericArguments) call.GenericArguments.Add(argument);
                if (reference is GenericInstanceMethod generic) foreach (var argument in generic.GenericArguments) call.GenericArguments.Add(argument);
                instruction.Operand = call;
            }
        }
        foreach (var witness in made.Where(w => w.HasGenericParameters))
        foreach (var method in witness.Methods)
            TakeTypeParameters(module, witness, method);

        foreach (var witness in made)
        {
            var target = witness.DeclaringType;
            var blocks = 0;
            var prefix = Rename.TypeName(witness, [], ref blocks);
            if (prefix.IndexOf('`') is >= 0 and var tick) prefix = prefix[..tick];
            foreach (var method in witness.Methods.ToList())
            {
                if (method.Body.Instructions.Count == 2 && method.Body.Instructions[0].OpCode.Code == Code.Ldnull && method.Body.Instructions[1].OpCode.Code == Code.Throw
                    && !Called(module, method))
                {
                    stubs++;
                    continue;
                }
                method.Body.SimplifyMacros();
                witness.Methods.Remove(method);
                var bare = method.Name.Contains('.') ? method.Name[(method.Name.LastIndexOf('.') + 1)..] : method.Name;
                if (bare.StartsWith("m_")) bare = bare[2..];
                var name = $"{prefix}_{bare}";
                for (var i = 2; target.Methods.Any(m => m.Name == name); i++) name = $"{prefix}_{bare}{i}";
                method.Name = name;
                method.Overrides.Clear();
                method.Attributes = (method.Attributes & ~(MethodAttributes.Virtual | MethodAttributes.NewSlot | MethodAttributes.Final | MethodAttributes.Abstract | MethodAttributes.MemberAccessMask))
                    | MethodAttributes.Static | MethodAttributes.Assembly;
                method.HasThis = false;
                target.Methods.Add(method);
                method.Body.OptimizeMacros();
                methods++;
            }
            target.NestedTypes.Remove(witness);
        }
        return $"{made.Count} witnesses that are never a type argument removed: {methods} methods made static, {stubs} stubs removed ({bytes} bytes of IL at the calls)";
    }

    // The type parameters of the witness become the first type parameters of the method, in its
    // signature and its body
    static void TakeTypeParameters(ModuleDefinition module, TypeDefinition witness, MethodDefinition method)
    {
        var instance = new GenericInstanceType(witness);
        for (var i = 0; i < witness.GenericParameters.Count; i++)
        {
            var parameter = new GenericParameter(witness.GenericParameters[i].Name, method) { Attributes = witness.GenericParameters[i].Attributes };
            method.GenericParameters.Insert(i, parameter);
            instance.GenericArguments.Add(parameter);
        }
        var sub = new Inline.Substitution(method, new MethodReference(method.Name, method.ReturnType, instance) { HasThis = true }, module);
        for (var i = 0; i < witness.GenericParameters.Count; i++)
            foreach (var constraint in witness.GenericParameters[i].Constraints)
                method.GenericParameters[i].Constraints.Add(new GenericParameterConstraint(sub.Type(constraint.ConstraintType)));
        for (var i = witness.GenericParameters.Count; i < method.GenericParameters.Count; i++)
            foreach (var constraint in method.GenericParameters[i].Constraints)
                constraint.ConstraintType = sub.Type(constraint.ConstraintType);
        method.ReturnType = sub.Type(method.ReturnType);
        foreach (var parameter in method.Parameters) parameter.ParameterType = sub.Type(parameter.ParameterType);
        var body = method.Body;
        foreach (var variable in body.Variables) variable.VariableType = sub.Type(variable.VariableType);
        foreach (var handler in body.ExceptionHandlers)
            if (handler.CatchType != null) handler.CatchType = sub.Type(handler.CatchType);
        foreach (var instruction in body.Instructions)
            instruction.Operand = instruction.Operand switch
            {
                TypeReference type => sub.Type(type),
                FieldReference field => sub.Field(field),
                MethodReference reference => sub.Method(reference),
                _ => instruction.Operand,
            };
    }

    static bool Called(ModuleDefinition module, MethodDefinition method)
    {
        foreach (var type in module.GetTypes())
        foreach (var caller in type.Methods)
        {
            if (!caller.HasBody) continue;
            foreach (var instruction in caller.Body.Instructions)
                if (instruction.Operand is MethodReference reference && (reference == method || reference is GenericInstanceMethod generic && generic.ElementMethod == method))
                    return true;
        }
        return false;
    }

    internal static void DropScope(ScopeDebugInformation scope, List<VariableDefinition> locals)
    {
        for (var i = scope.Variables.Count - 1; i >= 0; i--)
            if (locals.Any(l => l.Index == scope.Variables[i].Index)) scope.Variables.RemoveAt(i);
        foreach (var inner in scope.Scopes) DropScope(inner, locals);
    }
}
