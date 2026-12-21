using VrcGetVpm;
using Mem = VrcGetVpm.crt_Core.mod_Mem;
using Option = VrcGetVpm.crt_Core.mod_Option.s_Option<int>;
using Vec = VrcGetVpm.crt_Alloc.mod_Vec.s_Vec<int>;

namespace r2CsRuntime.Tests;

public class MemTest
{
    private class Holder
    {
        public Vec f_vec = Vec.m_New();
        public Option f_opt = Option.v_None.instance;
    }

    [Fact]
    public void ReplaceAndTakeReplaceThePlace()
    {
        var holder = new Holder();
        holder.f_vec.m_Push(1);
        var old = Mem.m_Replace(ref holder.f_vec, Vec.m_New());
        Assert.Equal(1u, (uint)old.m_Len());
        Assert.Equal(0u, (uint)holder.f_vec.m_Len());

        holder.f_vec.m_Push(2);
        var taken = Mem.m_Take<Vec, VrcGetVpm.crt_Alloc.mod_Vec.Impl_Core_Default_Default_for_Vec_T<int>>(ref holder.f_vec);
        Assert.Equal(1u, (uint)taken.m_Len());
        Assert.Equal(0u, (uint)holder.f_vec.m_Len());
        Assert.NotSame(taken, holder.f_vec);
    }

    [Fact]
    public void Swap()
    {
        int a = 1, b = 2;
        Mem.m_Swap(ref a, ref b);
        Assert.Equal((2, 1), (a, b));
    }

    [Fact]
    public void UnitVariantInstanceIsNotShared()
    {
        // `*r = v` is `r.set(v)`: it must not change other places holding None
        var holder = new Holder();
        var other = Option.v_None.instance;
        holder.f_opt.set(Option.v_Some.ctor(3));
        Assert.True(holder.f_opt.m_IsSome());
        Assert.True(other.m_IsNone());
        Assert.True(Option.v_None.instance.m_IsNone());
    }

    [Fact]
    public void OptionTake()
    {
        var opt = Option.v_Some.ctor(5);
        var taken = opt.m_Take();
        Assert.True(opt.m_IsNone());
        Assert.True(taken.Value is Option.v_Some { f_0: 5 });
        Assert.True(opt.m_Take().m_IsNone());
    }
}
