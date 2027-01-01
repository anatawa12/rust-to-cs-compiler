using Mono.Cecil;
using Mono.Cecil.Cil;
using Mono.Cecil.Rocks;

namespace PostProcess;

// Inlines the methods that cost more as methods than as their bodies at the calls, for the size:
//
// - a method called at one place: its body goes there (the arguments into new locals), and the
//   method goes (its row, header, signature and the reference to it).
// - a small method (`ldarg.0; ldfld f; ret`, a forwarding call) at all its calls, when its body
//   is a straight line that loads its arguments first, each once and in order: then the arguments
//   the call left on the stack are what the body loads, and the body without those loads replaces
//   the call. Done when that is no longer than the call (5 bytes) or the method is called at one
//   place.
//
// Only methods that are not virtual, not a constructor, an accessor of a
// property or event, or in the kept namespaces or named by --keep-method (what the tests call). The body of the method keeps its sequence
// points, so the pdb still gives its lines, under the caller. The members it uses are made
// internal when the caller is in another type. A call by `callvirt` loses its null check (the
// transpiled code does not call a method on null).
//
// The locals of a body inlined in a loop are not zeroed again at each iteration; the C# compiler
// writes a local before it reads it, but the witnesses (`default(W)`, see DropWitnessInit), whose
// value has no content. Runs before TreeShake and DropWitnessInit.
sealed class Inline(List<string> keepPublic, List<string> keepMethods) : IPass
{
    public string Name => "inline";

    const int CallSize = 5;

    sealed class Site(MethodDefinition caller, Instruction instruction)
    {
        public MethodDefinition Caller = caller;
        public Instruction Instruction = instruction;
    }

    readonly Dictionary<MethodDefinition, List<Site>> _sites = [];
    readonly HashSet<MethodDefinition> _otherRefs = [];
    readonly Dictionary<MethodDefinition, List<Site>> _sitesIn = [];

    public string Run(ModuleDefinition module)
    {
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
        {
            if (!method.HasBody) continue;
            AttachSequencePoints(method);
            method.Body.SimplifyMacros();
        }
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
            if (method.HasBody) Collect(method, method.Body.Instructions);

        int once = 0, small = 0, smallSites = 0, devirtualizedCalls = 0, devirtualizedMethods = 0;
        bool changed;
        do
        {
            changed = false;
            devirtualizedCalls += DevirtualizeCalls(module);
            var devirtualized = Devirtualize.DeadSlots(module, type => IsKept(type));
            devirtualizedMethods += devirtualized.Count;
            if (devirtualized.Count > 0) changed = true;
            foreach (var (callee, sites) in _sites.ToList())
            {
                if (sites.Count == 0 || !_sites.ContainsKey(callee) || !CanInline(callee)) continue;
                if (sites.Any(site => site.Caller == callee)) continue;
                var cost = DirectCost(callee);
                if (cost >= 0 && (cost <= CallSize || sites.Count == 1) && sites.All(site => site.Instruction.OpCode.Code is Code.Call or Code.Callvirt))
                {
                    smallSites += sites.Count;
                    foreach (var site in sites.ToList()) InlineDirect(site, callee);
                    small++;
                    Remove(callee);
                    changed = true;
                }
                else if (sites.Count == 1 && sites[0].Instruction.OpCode.Code is Code.Call or Code.Callvirt && InlineGeneral(sites[0], callee))
                {
                    once++;
                    Remove(callee);
                    changed = true;
                }
            }
        } while (changed);

        if (Environment.GetEnvironmentVariable("R2CS_INLINE_DEBUG") != null) Report();
        foreach (var type in module.GetTypes())
        foreach (var method in type.Methods)
            if (method.HasBody) method.Body.OptimizeMacros();
        return $"{once} methods called at one place and {small} small methods ({smallSites} calls) inlined, {devirtualizedCalls} calls of witnesses made direct and {devirtualizedMethods} of their methods not virtual";
    }

    void Report()
    {
        var reasons = new Dictionary<string, int>();
        foreach (var (callee, sites) in _sites)
        {
            if (sites.Count != 1) continue;
            var site = sites[0];
            string reason;
            if (_otherRefs.Contains(callee)) reason = "other reference";
            else if (callee.IsVirtual) reason = "virtual";
            else if (callee.IsConstructor) reason = "constructor";
            else if ((callee.SemanticsAttributes & ~(MethodSemanticsAttributes.Getter | MethodSemanticsAttributes.Setter)) != 0) reason = "accessor";
            else if (!callee.HasBody) reason = "no body";
            else if (IsKept(callee)) reason = "kept";
            else if (!CanInline(callee)) reason = "other";
            else if (site.Instruction.Previous is { OpCode.OpCodeType: OpCodeType.Prefix }) reason = "prefix";
            else if (StackDepths(site.Caller) is not { } depths) reason = "stack unknown";
            else reason = depths.TryGetValue(site.Instruction, out var d) && d != Arity(callee) ? "stack not empty" : "?";
            reasons[reason] = reasons.GetValueOrDefault(reason) + 1;
        }
        foreach (var (reason, count) in reasons.OrderByDescending(x => x.Value)) Console.WriteLine($"inline: not inlined, called at one place: {reason} {count}");
    }

    // the sequence points by instruction, not offset (the offsets change as the bodies do)
    internal static void AttachSequencePoints(MethodDefinition method)
    {
        if (!method.DebugInformation.HasSequencePoints) return;
        var byOffset = method.Body.Instructions.ToDictionary(x => x.Offset);
        var points = method.DebugInformation.SequencePoints;
        var attached = points.Select(point => byOffset.TryGetValue(point.Offset, out var instruction) ? Copy(point, instruction) : null).ToList();
        points.Clear();
        foreach (var point in attached) if (point != null) points.Add(point);
    }

    internal static SequencePoint Copy(SequencePoint point, Instruction instruction) => new(instruction, point.Document)
    {
        StartLine = point.StartLine, StartColumn = point.StartColumn, EndLine = point.EndLine, EndColumn = point.EndColumn,
    };

    void Collect(MethodDefinition caller, IEnumerable<Instruction> instructions)
    {
        foreach (var instruction in instructions)
        {
            if (instruction.Operand is not MethodReference reference) continue;
            MethodDefinition? callee;
            try { callee = reference.Resolve(); } catch { continue; }
            if (callee == null || callee.Module != caller.Module) continue;
            if (instruction.OpCode.Code is Code.Call or Code.Callvirt)
            {
                var site = new Site(caller, instruction);
                if (!_sites.TryGetValue(callee, out var list)) _sites[callee] = list = [];
                list.Add(site);
                if (!_sitesIn.TryGetValue(caller, out var inList)) _sitesIn[caller] = inList = [];
                inList.Add(site);
            }
            else
            {
                _otherRefs.Add(callee);
            }
        }
    }

    bool CanInline(MethodDefinition callee)
    {
        if (_otherRefs.Contains(callee)) return false;
        if (!callee.HasBody || callee.IsVirtual || callee.IsAbstract || callee.IsConstructor) return false;
        if ((callee.SemanticsAttributes & ~(MethodSemanticsAttributes.Getter | MethodSemanticsAttributes.Setter)) != 0) return false;
        if (callee.IsPInvokeImpl || callee.IsInternalCall || callee.IsRuntime) return false;
        if (callee.DeclaringType.Module.EntryPoint == callee) return false;
        if (IsKept(callee)) return false;
        if (callee.Body.Instructions.Any(x => x.OpCode.Code is Code.Tail or Code.Jmp or Code.Localloc or Code.Arglist or Code.Calli)) return false;
        // the body of a stub (StubUnreached) is not worth it, and keeps the method in its place
        if (callee.Body.Instructions.Count == 2 && callee.Body.Instructions[0].OpCode.Code == Code.Ldnull) return false;
        return true;
    }

    bool IsKept(MethodDefinition method) =>
        // also the internal ones, which the tests see (InternalsVisibleTo)
        IsKept(method.DeclaringType) || keepMethods.Contains(method.DeclaringType.FullName + "::" + method.Name);

    bool IsKept(TypeDefinition type)
    {
        while (type.DeclaringType != null) type = type.DeclaringType;
        return keepPublic.Contains(type.Namespace);
    }

    // `constrained. W callvirt` of a witness struct W to `call`; the site moves to the method of W
    int DevirtualizeCalls(ModuleDefinition module)
    {
        var count = 0;
        foreach (var (slot, sites) in _sites.ToList())
        {
            if (!slot.IsAbstract) continue;
            foreach (var site in sites.ToList())
            {
                var call = site.Instruction;
                if (Devirtualize.Target(call, module) is not { } target) continue;
                var prefix = call.Previous;
                if (!Devirtualize.CanDropPrefix(site.Caller, prefix, IsAt)) continue;
                var implementation = target.Resolve();
                // an explicit implementation is private
                if (implementation.IsPrivate && implementation.DeclaringType != site.Caller.DeclaringType) implementation.IsAssembly = true;
                site.Caller.Body.Instructions.Remove(prefix);
                call.OpCode = OpCodes.Call;
                call.Operand = target;
                sites.Remove(site);
                if (!_sites.TryGetValue(implementation, out var list)) _sites[implementation] = list = [];
                list.Add(site);
                count++;
            }
        }
        // `box W; dup; ldvirtftn I::m` to `box W; ldftn W::m`
        foreach (var type in module.GetTypes())
        foreach (var caller in type.Methods)
        {
            if (!caller.HasBody) continue;
            foreach (var load in caller.Body.Instructions.Where(i => i.OpCode.Code == Code.Ldvirtftn).ToList())
            {
                if (Devirtualize.Target(load, module) is not { } target) continue;
                var dup = load.Previous;
                if (!Devirtualize.CanDropPrefix(caller, dup, IsAt)) continue;
                var implementation = target.Resolve();
                if (implementation.IsPrivate && implementation.DeclaringType != caller.DeclaringType) implementation.IsAssembly = true;
                caller.Body.Instructions.Remove(dup);
                load.OpCode = OpCodes.Ldftn;
                load.Operand = target;
                _otherRefs.Add(implementation);
                count++;
            }
        }
        return count;
    }

    // for a straight line that loads its arguments first (each once, in order) and does not use
    // them again: the bytes of the rest without the `ret`, or -1
    static int DirectCost(MethodDefinition callee)
    {
        var body = callee.Body;
        if (body.HasExceptionHandlers) return -1;
        var instructions = body.Instructions;
        var count = Arity(callee);
        if (instructions.Count < count + 1) return -1;
        for (var i = 0; i < count; i++)
            if (instructions[i].OpCode.Code != Code.Ldarg || ArgIndex(callee, (ParameterDefinition)instructions[i].Operand) != i)
                return -1;
        var size = 0;
        for (var i = count; i < instructions.Count; i++)
        {
            var instruction = instructions[i];
            var last = i == instructions.Count - 1;
            if (instruction.OpCode.Code == Code.Ret) { if (!last) return -1; continue; }
            if (last) return -1;
            if (instruction.Operand is ParameterDefinition or Instruction or Instruction[]) return -1;
            if (instruction.OpCode.FlowControl is FlowControl.Branch or FlowControl.Cond_Branch or FlowControl.Throw) return -1;
            size += Size(instruction);
        }
        return size;
    }

    static int Arity(MethodDefinition method) => method.Parameters.Count + (method.HasThis ? 1 : 0);

    static int ArgIndex(MethodDefinition method, ParameterDefinition parameter) =>
        parameter == method.Body.ThisParameter ? 0 : parameter.Index + (method.HasThis ? 1 : 0);

    // the size of the instruction in its short form, as OptimizeMacros writes it
    static int Size(Instruction instruction)
    {
        switch (instruction.Operand)
        {
            case VariableDefinition variable:
                return variable.Index < 4 && instruction.OpCode.Code is Code.Ldloc or Code.Stloc ? 1 : variable.Index < 256 ? 2 : 4;
            case int value when instruction.OpCode.Code == Code.Ldc_I4:
                return value is >= -1 and <= 8 ? 1 : value is >= -128 and <= 127 ? 2 : 5;
            default:
                return instruction.GetSize();
        }
    }

    void InlineDirect(Site site, MethodDefinition callee)
    {
        var caller = site.Caller;
        var body = callee.Body.Instructions;
        var start = Arity(callee);
        var sub = new Substitution(callee, (MethodReference)site.Instruction.Operand, caller.Module);
        var locals = CopyLocals(callee, caller, sub);
        var clones = new List<Instruction>();
        for (var i = start; i < body.Count - 1; i++) clones.Add(Clone(body[i], null, locals, sub));
        Splice(site, callee, clones, body.Skip(start).Take(clones.Count).ToList());
    }

    bool InlineGeneral(Site site, MethodDefinition callee)
    {
        var caller = site.Caller;
        var call = site.Instruction;
        if (call.Previous is { OpCode.OpCodeType: OpCodeType.Prefix }) return false;
        var depth = StackDepths(caller);
        if (depth == null || !depth.TryGetValue(call, out var before) || before < Arity(callee)) return false;
        if (before != Arity(callee) && !CanInlineOnStack(callee)) return false;

        var calleeBody = callee.Body;
        var sub = new Substitution(callee, (MethodReference)call.Operand, caller.Module);
        var locals = CopyLocals(callee, caller, sub);
        var args = new Dictionary<ParameterDefinition, VariableDefinition>();
        var parameters = new List<ParameterDefinition>();
        if (callee.HasThis) parameters.Add(calleeBody.ThisParameter);
        parameters.AddRange(callee.Parameters);
        foreach (var parameter in parameters)
        {
            var type = parameter == calleeBody.ThisParameter ? ThisType(callee) : parameter.ParameterType;
            var variable = new VariableDefinition(sub.Type(type));
            caller.Body.Variables.Add(variable);
            caller.Body.InitLocals = true;
            args[parameter] = variable;
        }

        // the stores of the arguments, last first
        var clones = new List<Instruction>();
        var originals = new List<Instruction?>();
        for (var i = parameters.Count - 1; i >= 0; i--)
        {
            clones.Add(Instruction.Create(OpCodes.Stloc, args[parameters[i]]));
            originals.Add(null);
        }

        var end = Instruction.Create(OpCodes.Nop);
        var map = new Dictionary<Instruction, Instruction>();
        var instructions = calleeBody.Instructions;
        var lastRet = instructions.Count > 0 && instructions[^1].OpCode.Code == Code.Ret ? instructions[^1] : null;
        foreach (var instruction in instructions)
        {
            if (instruction == lastRet) { map[instruction] = end; continue; }
            var clone = instruction.OpCode.Code == Code.Ret ? Instruction.Create(OpCodes.Br, end) : Clone(instruction, args, locals, sub);
            map[instruction] = clone;
            clones.Add(clone);
            originals.Add(instruction);
        }
        foreach (var clone in clones)
        {
            if (clone.Operand is Instruction target && map.TryGetValue(target, out var mapped)) clone.Operand = mapped;
            else if (clone.Operand is Instruction[] targets) clone.Operand = targets.Select(x => map[x]).ToArray();
        }
        var endReferenced = clones.Any(x => x.Operand == end || x.Operand is Instruction[] targets && targets.Contains(end));
        if (endReferenced || calleeBody.HasExceptionHandlers) { clones.Add(end); originals.Add(lastRet); }

        // the handlers of the body are inside the region of the call, so before its handlers
        var handlers = calleeBody.ExceptionHandlers.Select(handler => new ExceptionHandler(handler.HandlerType)
        {
            TryStart = map[handler.TryStart],
            TryEnd = handler.TryEnd == null ? end : map[handler.TryEnd],
            HandlerStart = map[handler.HandlerStart],
            HandlerEnd = handler.HandlerEnd == null ? end : map[handler.HandlerEnd],
            FilterStart = handler.FilterStart == null ? null : map[handler.FilterStart],
            CatchType = handler.CatchType == null ? null : sub.Type(handler.CatchType),
        }).ToList();
        for (var i = handlers.Count - 1; i >= 0; i--) caller.Body.ExceptionHandlers.Insert(0, handlers[i]);

        Splice(site, callee, clones, originals);
        return true;
    }

    // a body that can go where the stack holds more than the arguments: no handlers (whose regions
    // start on an empty stack), and no instruction after an unconditional branch that an earlier
    // branch does not go to, whose stack the CLI takes as empty (ECMA-335 III.1.7.5): so the
    // branches go forward only, and the code after a branch, `ret` or `throw` is a target of one
    static bool CanInlineOnStack(MethodDefinition callee)
    {
        var body = callee.Body;
        if (body.HasExceptionHandlers) return false;
        var instructions = body.Instructions;
        var index = new Dictionary<Instruction, int>();
        for (var i = 0; i < instructions.Count; i++) index[instructions[i]] = i;
        var targeted = new HashSet<Instruction>();
        for (var i = 0; i < instructions.Count; i++)
        {
            var instruction = instructions[i];
            IEnumerable<Instruction> targets = instruction.Operand switch
            {
                Instruction target => [target],
                Instruction[] many => many,
                _ => [],
            };
            foreach (var target in targets)
            {
                if (index[target] <= i) return false;
                targeted.Add(target);
            }
            var unconditional = instruction.OpCode.FlowControl is FlowControl.Branch or FlowControl.Return or FlowControl.Throw;
            if (!unconditional) continue;
            if (i == instructions.Count - 1)
            {
                // the last `ret` becomes the end; a last branch or throw leaves the code after the
                // call without a stack
                if (instruction.OpCode.Code != Code.Ret) return false;
            }
            else if (!targeted.Contains(instructions[i + 1]))
            {
                return false;
            }
        }
        return true;
    }

    static TypeReference ThisType(MethodDefinition method)
    {
        TypeReference type = method.DeclaringType;
        if (method.DeclaringType.HasGenericParameters)
        {
            var instance = new GenericInstanceType(method.DeclaringType);
            foreach (var parameter in method.DeclaringType.GenericParameters) instance.GenericArguments.Add(parameter);
            type = instance;
        }
        return method.DeclaringType.IsValueType ? new ByReferenceType(type) : type;
    }

    static Dictionary<VariableDefinition, VariableDefinition> CopyLocals(MethodDefinition callee, MethodDefinition caller, Substitution sub)
    {
        var locals = new Dictionary<VariableDefinition, VariableDefinition>();
        foreach (var variable in callee.Body.Variables)
        {
            var copy = new VariableDefinition(sub.Type(variable.VariableType));
            caller.Body.Variables.Add(copy);
            locals[variable] = copy;
        }
        if (callee.Body.Variables.Count != 0) caller.Body.InitLocals = true;
        return locals;
    }

    static Instruction Clone(Instruction instruction, Dictionary<ParameterDefinition, VariableDefinition>? args, Dictionary<VariableDefinition, VariableDefinition> locals, Substitution sub)
    {
        var opcode = instruction.OpCode;
        var operand = instruction.Operand;
        switch (operand)
        {
            case ParameterDefinition parameter when args != null:
                operand = args[parameter];
                opcode = opcode.Code switch
                {
                    Code.Ldarg => OpCodes.Ldloc,
                    Code.Ldarga => OpCodes.Ldloca,
                    Code.Starg => OpCodes.Stloc,
                    _ => throw new InvalidOperationException(opcode.ToString()),
                };
                break;
            case VariableDefinition variable:
                operand = locals[variable];
                break;
            case TypeReference type:
                operand = sub.Type(type);
                break;
            case FieldReference field:
                operand = sub.Field(field);
                break;
            case MethodReference method:
                operand = sub.Method(method);
                break;
            case CallSite:
                if (sub.IsGeneric) throw new InvalidOperationException("calli in a generic body");
                break;
        }
        var clone = Instruction.Create(OpCodes.Nop);
        clone.OpCode = opcode;
        clone.Operand = operand;
        return clone;
    }

    // replaces the call with the clones, moves the sequence points of the originals onto them,
    // makes the members the clones use visible to the caller, and moves the sites in the callee
    void Splice(Site site, MethodDefinition callee, List<Instruction> clones, List<Instruction?> originals)
    {
        var caller = site.Caller;
        var call = site.Instruction;
        var il = caller.Body.GetILProcessor();
        if (clones.Count == 0)
        {
            call.OpCode = OpCodes.Nop;
            call.Operand = null;
        }
        else
        {
            // the first clone takes the place of the call, which branches and handlers point at
            var first = clones[0];
            call.OpCode = first.OpCode;
            call.Operand = first.Operand;
            foreach (var clone in clones)
            {
                if (clone.Operand == first) clone.Operand = call;
                else if (clone.Operand is Instruction[] targets) clone.Operand = targets.Select(x => x == first ? call : x).ToArray();
            }
            foreach (var handler in caller.Body.ExceptionHandlers)
            {
                if (handler.TryStart == first) handler.TryStart = call;
                if (handler.TryEnd == first) handler.TryEnd = call;
                if (handler.HandlerStart == first) handler.HandlerStart = call;
                if (handler.HandlerEnd == first) handler.HandlerEnd = call;
                if (handler.FilterStart == first) handler.FilterStart = call;
            }
            clones[0] = call;
            var previous = call;
            for (var i = 1; i < clones.Count; i++)
            {
                il.InsertAfter(previous, clones[i]);
                previous = clones[i];
            }
        }

        if (callee.DebugInformation.HasSequencePoints)
        {
            var points = callee.DebugInformation.SequencePoints.ToDictionary(point => point.Offset >= 0 ? FindByPoint(callee, point) : null!, point => point);
            var callerPoints = caller.DebugInformation.SequencePoints;
            var hasCallPoint = callerPoints.Any(point => IsAt(point, call));
            for (var i = 0; i < clones.Count && i < originals.Count; i++)
            {
                if (originals[i] is { } original && points.TryGetValue(original, out var point))
                {
                    if (clones[i] == call && hasCallPoint) continue;
                    callerPoints.Add(Copy(point, clones[i]));
                }
            }
        }

        if (callee.DeclaringType != caller.DeclaringType)
            foreach (var clone in clones) Widen(clone.Operand);

        // the calls in the inlined body are now in the caller too (the callee, which may have more
        // places to go to, keeps its own until it is removed)
        if (_sitesIn.TryGetValue(callee, out var inner))
        {
            var cloneOf = new Dictionary<Instruction, Instruction>();
            for (var i = 0; i < clones.Count && i < originals.Count; i++)
                if (originals[i] is { } original) cloneOf[original] = clones[i];
            if (!_sitesIn.TryGetValue(caller, out var callerSites)) _sitesIn[caller] = callerSites = [];
            foreach (var innerSite in inner)
            {
                var copy = new Site(caller, cloneOf[innerSite.Instruction]);
                callerSites.Add(copy);
                _sites[Resolve((MethodReference)innerSite.Instruction.Operand)!].Add(copy);
            }
        }
        if (_sites.TryGetValue(callee, out var sites)) sites.Remove(site);
        if (_sitesIn.TryGetValue(caller, out var callerList)) callerList.Remove(site);
    }

    static Instruction FindByPoint(MethodDefinition method, SequencePoint point) =>
        method.Body.Instructions.First(x => IsAt(point, x));

    // a sequence point made by AttachSequencePoints, of this instruction
    internal static bool IsAt(SequencePoint point, Instruction instruction) => InstructionOf(point) == instruction;

    // the instruction of a sequence point made by AttachSequencePoints
    internal static Instruction? InstructionOf(SequencePoint point)
    {
        // SequencePoint keeps the instruction it was made with; its Offset reads the instruction's
        var field = typeof(SequencePoint).GetField("offset", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance)!;
        var offset = (InstructionOffset)field.GetValue(point)!;
        var resolved = typeof(InstructionOffset).GetField("instruction", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance)!;
        return (Instruction?)resolved.GetValue(offset);
    }

    static void Widen(object? operand)
    {
        switch (operand)
        {
            case MethodReference method:
                if (Resolve(method) is { } methodDef && (methodDef.IsPrivate || methodDef.IsFamily || methodDef.IsFamilyAndAssembly))
                    methodDef.Attributes = methodDef.Attributes & ~MethodAttributes.MemberAccessMask | MethodAttributes.Assembly;
                Widen(method.DeclaringType);
                if (method is GenericInstanceMethod generic) foreach (var argument in generic.GenericArguments) Widen(argument);
                break;
            case FieldReference field:
                if (Resolve(field) is { } fieldDef && (fieldDef.IsPrivate || fieldDef.IsFamily || fieldDef.IsFamilyAndAssembly))
                    fieldDef.Attributes = fieldDef.Attributes & ~FieldAttributes.FieldAccessMask | FieldAttributes.Assembly;
                Widen(field.DeclaringType);
                break;
            case TypeReference type:
                WidenType(type);
                break;
        }
    }

    static void WidenType(TypeReference type)
    {
        switch (type)
        {
            case GenericInstanceType instance:
                WidenType(instance.ElementType);
                foreach (var argument in instance.GenericArguments) WidenType(argument);
                return;
            case TypeSpecification specification:
                WidenType(specification.ElementType);
                return;
            case GenericParameter:
                return;
        }
        TypeDefinition? definition;
        try { definition = type.Resolve(); } catch { return; }
        for (var t = definition; t is { IsNested: true }; t = t.DeclaringType)
            if (t.IsNestedPrivate || t.IsNestedFamily || t.IsNestedFamilyAndAssembly)
                t.Attributes = t.Attributes & ~TypeAttributes.VisibilityMask | TypeAttributes.NestedAssembly;
    }

    static MethodDefinition? Resolve(MethodReference method) { try { return method.Resolve(); } catch { return null; } }
    static FieldDefinition? Resolve(FieldReference field) { try { return field.Resolve(); } catch { return null; } }

    void Remove(MethodDefinition callee)
    {
        _sites.Remove(callee);
        if (_sitesIn.Remove(callee, out var inner))
            foreach (var site in inner)
                if (Resolve((MethodReference)site.Instruction.Operand) is { } called && _sites.TryGetValue(called, out var sites))
                    sites.Remove(site);
        var type = callee.DeclaringType;
        // an accessor goes with its property when the property has no other accessor
        foreach (var property in type.Properties.ToList())
        {
            if (property.GetMethod == callee) property.GetMethod = null;
            if (property.SetMethod == callee) property.SetMethod = null;
            if (property.GetMethod == null && property.SetMethod == null && !property.HasOtherMethods) type.Properties.Remove(property);
        }
        type.Methods.Remove(callee);
    }

    // the depth of the evaluation stack before each instruction, or null if it cannot be followed
    internal static Dictionary<Instruction, int>? StackDepths(MethodDefinition method)
    {
        var body = method.Body;
        var depths = new Dictionary<Instruction, int>();
        var work = new Stack<(Instruction, int)>();
        if (body.Instructions.Count == 0) return depths;
        work.Push((body.Instructions[0], 0));
        foreach (var handler in body.ExceptionHandlers)
        {
            work.Push((handler.HandlerStart, handler.HandlerType is ExceptionHandlerType.Catch or ExceptionHandlerType.Filter ? 1 : 0));
            if (handler.FilterStart != null) work.Push((handler.FilterStart, 1));
        }
        while (work.Count != 0)
        {
            var (instruction, depth) = work.Pop();
            while (instruction != null)
            {
                if (depths.TryGetValue(instruction, out var seen))
                {
                    if (seen != depth) return null;
                    break;
                }
                depths[instruction] = depth;
                var pop = Pops(method, instruction, depth);
                if (pop < 0) return null;
                depth = depth - pop + Pushes(instruction);
                if (depth < 0) return null;
                var opcode = instruction.OpCode;
                if (opcode.Code is Code.Leave or Code.Leave_S) depth = 0;
                switch (instruction.Operand)
                {
                    case Instruction target when opcode.FlowControl is FlowControl.Branch or FlowControl.Cond_Branch:
                        work.Push((target, depth));
                        break;
                    case Instruction[] targets:
                        foreach (var target in targets) work.Push((target, depth));
                        break;
                }
                if (opcode.FlowControl is FlowControl.Branch or FlowControl.Return or FlowControl.Throw) break;
                if (opcode.Code is Code.Endfinally or Code.Endfilter) break;
                instruction = instruction.Next;
            }
        }
        return depths;
    }

    internal static int Pops(MethodDefinition method, Instruction instruction, int depth)
    {
        var opcode = instruction.OpCode;
        switch (opcode.Code)
        {
            case Code.Call:
            case Code.Callvirt:
            case Code.Newobj:
            {
                var callee = (MethodReference)instruction.Operand;
                var count = callee.Parameters.Count;
                if (callee.HasThis && opcode.Code != Code.Newobj) count++;
                return count;
            }
            case Code.Calli:
            {
                var site = (CallSite)instruction.Operand;
                return site.Parameters.Count + (site.HasThis ? 1 : 0) + 1;
            }
            case Code.Ret:
                return method.ReturnType.MetadataType == MetadataType.Void ? 0 : 1;
            case Code.Leave:
            case Code.Leave_S:
            case Code.Endfinally:
                return depth;
        }
        return opcode.StackBehaviourPop switch
        {
            StackBehaviour.Pop0 => 0,
            StackBehaviour.Pop1 or StackBehaviour.Popi or StackBehaviour.Popref => 1,
            StackBehaviour.Pop1_pop1 or StackBehaviour.Popi_pop1 or StackBehaviour.Popi_popi or StackBehaviour.Popi_popi8
                or StackBehaviour.Popi_popr4 or StackBehaviour.Popi_popr8 or StackBehaviour.Popref_pop1 or StackBehaviour.Popref_popi => 2,
            StackBehaviour.Popi_popi_popi or StackBehaviour.Popref_popi_popi or StackBehaviour.Popref_popi_popi8
                or StackBehaviour.Popref_popi_popr4 or StackBehaviour.Popref_popi_popr8 or StackBehaviour.Popref_popi_popref
 => 3,
            StackBehaviour.PopAll => depth,
            _ => -1,
        };
    }

    internal static int Pushes(Instruction instruction)
    {
        var opcode = instruction.OpCode;
        switch (opcode.Code)
        {
            case Code.Call:
            case Code.Callvirt:
            {
                var callee = (MethodReference)instruction.Operand;
                return callee.ReturnType.MetadataType == MetadataType.Void ? 0 : 1;
            }
            case Code.Newobj:
                return 1;
            case Code.Calli:
                return ((CallSite)instruction.Operand).ReturnType.MetadataType == MetadataType.Void ? 0 : 1;
        }
        return opcode.StackBehaviourPush switch
        {
            StackBehaviour.Push0 => 0,
            StackBehaviour.Push1 or StackBehaviour.Pushi or StackBehaviour.Pushi8 or StackBehaviour.Pushr4 or StackBehaviour.Pushr8 or StackBehaviour.Pushref => 1,
            StackBehaviour.Push1_push1 => 2,
            _ => 0,
        };
    }

    // the type parameters of the callee (its own and its type's) by the arguments of a call
    internal sealed class Substitution
    {
        readonly ModuleDefinition _module;
        readonly MethodDefinition _callee;
        readonly IList<TypeReference>? _typeArgs;
        readonly IList<TypeReference>? _methodArgs;

        public bool IsGeneric => _typeArgs != null || _methodArgs != null;

        public Substitution(MethodDefinition callee, MethodReference call, ModuleDefinition module)
        {
            _module = module;
            _callee = callee;
            if (call.DeclaringType is GenericInstanceType instance) _typeArgs = instance.GenericArguments;
            if (call is GenericInstanceMethod generic) _methodArgs = generic.GenericArguments;
        }

        public TypeReference Type(TypeReference type)
        {
            var result = IsGeneric ? Substitute(type) : type;
            return result.Module == _module ? result : _module.ImportReference(result);
        }

        TypeReference Substitute(TypeReference type)
        {
            switch (type)
            {
                case GenericParameter parameter:
                    if (parameter.Type == GenericParameterType.Method && _methodArgs != null && parameter.Owner == _callee)
                        return _methodArgs[parameter.Position];
                    if (parameter.Type == GenericParameterType.Type && _typeArgs != null && parameter.Owner == _callee.DeclaringType)
                        return _typeArgs[parameter.Position];
                    return parameter;
                case GenericInstanceType instance:
                {
                    var args = instance.GenericArguments.Select(Substitute).ToList();
                    if (args.SequenceEqual(instance.GenericArguments)) return instance;
                    var copy = new GenericInstanceType(instance.ElementType);
                    foreach (var arg in args) copy.GenericArguments.Add(arg);
                    return copy;
                }
                case ArrayType array:
                {
                    var element = Substitute(array.ElementType);
                    if (element == array.ElementType) return array;
                    var copy = new ArrayType(element, array.Rank);
                    if (!array.IsVector) { copy.Dimensions.Clear(); foreach (var dimension in array.Dimensions) copy.Dimensions.Add(dimension); }
                    return copy;
                }
                case ByReferenceType reference:
                {
                    var element = Substitute(reference.ElementType);
                    return element == reference.ElementType ? reference : new ByReferenceType(element);
                }
                case PointerType pointer:
                {
                    var element = Substitute(pointer.ElementType);
                    return element == pointer.ElementType ? pointer : new PointerType(element);
                }
                case PinnedType pinned:
                {
                    var element = Substitute(pinned.ElementType);
                    return element == pinned.ElementType ? pinned : new PinnedType(element);
                }
                case RequiredModifierType required:
                {
                    var element = Substitute(required.ElementType);
                    return element == required.ElementType ? required : new RequiredModifierType(required.ModifierType, element);
                }
                case OptionalModifierType optional:
                {
                    var element = Substitute(optional.ElementType);
                    return element == optional.ElementType ? optional : new OptionalModifierType(optional.ModifierType, element);
                }
                case TypeSpecification:
                    throw new InvalidOperationException($"type {type} in a generic body");
                default:
                    return type;
            }
        }

        // the signature of a member stays in the terms of its own type parameters; only the type it
        // is a member of, and the arguments of a generic method, change
        public FieldReference Field(FieldReference field)
        {
            if (!IsGeneric) return field.Module == _module ? field : _module.ImportReference(field);
            var declaring = Substitute(field.DeclaringType);
            if (declaring == field.DeclaringType) return field;
            return new FieldReference(field.Name, field.FieldType, declaring);
        }

        public MethodReference Method(MethodReference method)
        {
            if (!IsGeneric) return method.Module == _module ? method : _module.ImportReference(method);
            if (method is GenericInstanceMethod generic)
            {
                var element = Method(generic.ElementMethod);
                var args = generic.GenericArguments.Select(Substitute).ToList();
                if (element == generic.ElementMethod && args.SequenceEqual(generic.GenericArguments)) return generic;
                var copy = new GenericInstanceMethod(element);
                foreach (var arg in args) copy.GenericArguments.Add(arg);
                return copy;
            }
            var declaring = Substitute(method.DeclaringType);
            if (declaring == method.DeclaringType) return method;
            var reference = new MethodReference(method.Name, method.ReturnType, declaring)
            {
                HasThis = method.HasThis, ExplicitThis = method.ExplicitThis, CallingConvention = method.CallingConvention,
            };
            foreach (var parameter in method.Parameters) reference.Parameters.Add(new ParameterDefinition(parameter.ParameterType));
            foreach (var parameter in method.GenericParameters) reference.GenericParameters.Add(new GenericParameter(parameter.Name, reference));
            return reference;
        }
    }
}
