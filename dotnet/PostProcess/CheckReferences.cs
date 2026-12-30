using Mono.Cecil;
using Mono.Cecil.Cil;

namespace PostProcess;

// Fails if the module still refers to a type, method or field of its own that a pass removed. Cecil
// writes such a reference with the token the definition had, which is out of range or another
// definition: the method fails only when it runs, and neither ILVerify nor a test that does not
// call it finds that. Always runs, after the other passes.
sealed class CheckReferences : IPass
{
    public string Name => "check-references";

    readonly HashSet<TypeDefinition> _types = [];
    readonly HashSet<IMemberDefinition> _members = [];
    readonly SortedSet<string> _errors = [];
    string _where = "";

    public string Run(ModuleDefinition module)
    {
        foreach (var type in module.GetTypes())
        {
            _types.Add(type);
            _members.UnionWith(type.Methods);
            _members.UnionWith(type.Fields);
        }
        foreach (var type in _types)
        {
            _where = type.FullName;
            Type(type.BaseType);
            foreach (var implemented in type.Interfaces) Type(implemented.InterfaceType);
            Parameters(type);
            Attributes(type);
            foreach (var field in type.Fields)
            {
                Type(field.FieldType);
                Attributes(field);
            }
            foreach (var property in type.Properties)
            {
                Type(property.PropertyType);
                foreach (var accessor in new[] { property.GetMethod, property.SetMethod }) if (accessor != null) Member(accessor);
            }
            foreach (var method in type.Methods) Method(method);
        }
        if (_errors.Count != 0) throw new InvalidOperationException("references to removed definitions:\n" + string.Join("\n", _errors));
        return $"{_types.Count} types and {_members.Count} members refer to none removed";
    }

    void Method(MethodDefinition method)
    {
        _where = method.FullName;
        Type(method.ReturnType);
        foreach (var parameter in method.Parameters) Type(parameter.ParameterType);
        Parameters(method);
        Attributes(method);
        foreach (var overridden in method.Overrides) Member(overridden);
        if (!method.HasBody) return;
        foreach (var variable in method.Body.Variables) Type(variable.VariableType);
        foreach (var handler in method.Body.ExceptionHandlers) Type(handler.CatchType);
        foreach (var instruction in method.Body.Instructions)
        {
            switch (instruction.Operand)
            {
                case TypeReference type: Type(type); break;
                case MemberReference member: Member(member); break;
            }
        }
    }

    void Parameters(IGenericParameterProvider provider)
    {
        foreach (var parameter in provider.GenericParameters)
        foreach (var constraint in parameter.Constraints)
            Type(constraint.ConstraintType);
    }

    void Attributes(ICustomAttributeProvider provider)
    {
        foreach (var attribute in provider.CustomAttributes) Member(attribute.Constructor);
    }

    void Member(MemberReference member)
    {
        if (member is IMemberDefinition definition and (MethodDefinition or FieldDefinition))
        {
            if (!_members.Contains(definition)) _errors.Add($"{member.FullName} in {_where}");
            return;
        }
        if (member is GenericInstanceMethod instance)
        {
            foreach (var argument in instance.GenericArguments) Type(argument);
            Member(instance.ElementMethod);
            return;
        }
        Type(member.DeclaringType);
        if (member is MethodReference method)
        {
            Type(method.ReturnType);
            foreach (var parameter in method.Parameters) Type(parameter.ParameterType);
        }
        else if (member is FieldReference field) Type(field.FieldType);
    }

    void Type(TypeReference? type)
    {
        switch (type)
        {
            case null or GenericParameter:
                return;
            case TypeDefinition definition:
                if (!_types.Contains(definition)) _errors.Add($"{definition.FullName} in {_where}");
                return;
            case GenericInstanceType instance:
                foreach (var argument in instance.GenericArguments) Type(argument);
                break;
            case IModifierType modifier:
                Type(modifier.ModifierType);
                break;
        }
        if (type is TypeSpecification specification) Type(specification.ElementType);
    }
}
