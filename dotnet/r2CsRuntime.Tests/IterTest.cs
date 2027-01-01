using System.Collections.Generic;
using VrcGetVpm;
using static r2CsRuntime.Helpers;
using Opt = VrcGetVpm.crt_Core.mod_Option;
using Res = VrcGetVpm.crt_Core.mod_Result;
using Vec = VrcGetVpm.crt_Alloc.mod_Vec;
#if R2CS_CS_LISTS
using CollectResultVec = VrcGetVpm.crt_Core.mod_Result.Impl_Core_Iter_Traits_Collect_FromIterator_Result_T_E_for_Result_V_E<int, string, System.Collections.Generic.List<int>, VrcGetVpm.crt_Alloc.mod_Vec.Impl_Core_Iter_Traits_Collect_FromIterator_T_for_Vec_T<int>>;
#else
using CollectResultVec = VrcGetVpm.crt_Core.mod_Result.Impl_Core_Iter_Traits_Collect_FromIterator_Result_T_E_for_Result_V_E<int, string, VrcGetVpm.crt_Alloc.mod_Vec.s_Vec<int>, VrcGetVpm.crt_Alloc.mod_Vec.Impl_Core_Iter_Traits_Collect_FromIterator_T_for_Vec_T<int>>;
#endif
#if R2CS_CS_LISTS
using CollectOptionVec = VrcGetVpm.crt_Core.mod_Option.Impl_Core_Iter_Traits_Collect_FromIterator_Option_T_for_Option_V<int, System.Collections.Generic.List<int>, VrcGetVpm.crt_Alloc.mod_Vec.Impl_Core_Iter_Traits_Collect_FromIterator_T_for_Vec_T<int>>;
#else
using CollectOptionVec = VrcGetVpm.crt_Core.mod_Option.Impl_Core_Iter_Traits_Collect_FromIterator_Option_T_for_Option_V<int, VrcGetVpm.crt_Alloc.mod_Vec.s_Vec<int>, VrcGetVpm.crt_Alloc.mod_Vec.Impl_Core_Iter_Traits_Collect_FromIterator_T_for_Vec_T<int>>;
#endif

namespace r2CsRuntime.Tests;

public class IterTest
{
    private static IEnumerator<int> Range(int count) => Enumerable.Range(0, count).GetEnumerator();
    private static Opt.s_Option<T> Some<T>(T value) => Opt.s_Option<T>.Some(value);
    private static Opt.s_Option<T> None<T>() => Opt.s_Option<T>.None;
    private static Res.s_Result<T, string> Ok<T>(T value) => Res.s_Result<T, string>.v_Ok.ctor(value);
    private static Res.s_Result<T, string> Err<T>(string error) => Res.s_Result<T, string>.v_Err.ctor(error);

    private static List<T> ToList<T>(IEnumerator<T> iterator)
    {
        var list = new List<T>();
        foreach (var item in iterator) list.Add(item);
        return list;
    }

    [Fact]
    public void MapFilterFilterMapAreLazy()
    {
        var calls = 0;
        var iter = Range(10).m_Map(x => { calls++; return x * 2; }).m_Filter(x => x % 4 == 0);
        Assert.Equal(0, calls);
        Assert.Equal(new[] { 0, 4, 8, 12, 16 }, ToList(iter));
        Assert.Equal(10, calls);
        Assert.Equal(new[] { 1, 3 }, ToList(Range(4).m_FilterMap(x => x % 2 == 1 ? Some(x) : None<int>())));
    }

    [Fact]
    public void ConsumersLeaveIteratorAdvanced()
    {
        var iter = Range(10);
        Assert.Equal(3, iter.m_Find(x => x == 3).m_Unwrap());
        Assert.Equal(4, iter.m_Next().m_Unwrap());
        Assert.True(iter.m_Any(x => x == 6));
        Assert.Equal((usize)0, iter.m_Position(x => x == 7).m_Unwrap());
        Assert.False(iter.m_All(x => x < 9));
        Assert.False(iter.m_Next().has);
    }

    [Fact]
    public void ChainFlatMapFlatten()
    {
        Assert.Equal(new[] { 0, 1, 0, 1, 2 }, ToList(Range(2).m_Chain(Range(3))));
        Assert.Equal(new[] { 0, 0, 1 }, ToList(Range(3).m_FlatMap(x => Range(x))));
        // Option is IntoIterator
        Assert.Equal(new[] { 1 }, ToList(Range(3).m_FlatMap(x => x == 1 ? Some(x) : None<int>())));
        var options = new List<Opt.s_Option<int>> { Some(1), None<int>(), Some(3) }.GetEnumerator();
        Assert.Equal(new[] { 1, 3 }, ToList(((IEnumerator<Opt.s_Option<int>>)options).m_Flatten()));
    }

    [Fact]
    public void MaxByKeyReturnsLastMax()
    {
        var items = new List<(int key, string name)> { (1, "a"), (3, "b"), (2, "c"), (3, "d") }.m_Iter();
        Assert.Equal("d", items.m_MaxByKey<(int key, string name), int, I32Ord>(x => x.key).m_Unwrap().Item2);
        Assert.False(Range(0).m_MaxByKey<int, int, I32Ord>(x => x).has);
    }

    [Fact]
    public void CollectResultStopsAtFirstErr()
    {
        var consumed = 0;
        var ok = default(CollectResultVec).m_FromIter(Range(3).m_Map(x => Ok(x)));
#if R2CS_CS_LISTS
        Assert.Equal(new[] { 0, 1, 2 }, ToList(Assert.IsType<Res.s_Result<List<int>, string>.v_Ok>(ok.Value).f_0.m_Iter()));
#else
        Assert.Equal(new[] { 0, 1, 2 }, ToList(Assert.IsType<Res.s_Result<Vec.s_Vec<int>, string>.v_Ok>(ok.Value).f_0.m_Iter()));
#endif

        var results = new List<Res.s_Result<int, string>> { Ok(1), Err<int>("e1"), Ok(2), Err<int>("e2") }.m_Iter()
            .m_Map(x => { consumed++; return x; });
        var err = default(CollectResultVec).m_FromIter(results);
#if R2CS_CS_LISTS
        Assert.Equal("e1", Assert.IsType<Res.s_Result<List<int>, string>.v_Err>(err.Value).f_0);
#else
        Assert.Equal("e1", Assert.IsType<Res.s_Result<Vec.s_Vec<int>, string>.v_Err>(err.Value).f_0);
#endif
        Assert.Equal(2, consumed);
    }

    [Fact]
    public void CollectOption()
    {
        var some = default(CollectOptionVec).m_FromIter(Range(2).m_Map(Some));
        Assert.Equal(2u, (uint)some.m_Unwrap().m_Len());
        var none = default(CollectOptionVec).m_FromIter(Range(3).m_Map(x => x == 1 ? None<int>() : Some(x)));
        Assert.False(none.has);
    }

    [Fact]
    public void Itertools()
    {
        var groups = new List<string> { "aa", "b", "cc" }.m_Iter().m_IntoGroupMapBy<string, usize, string, UsizeHash, UsizeEq>(x => (usize)x.Length);
#if R2CS_CS_LISTS
        Assert.Equal(2u, (uint)default(crt_Std.mod_Collections.mod_Hash.mod_Map.Impl_Core_Ops_Index_Index_Ref_Q_for_HashMap_K_V<usize, usize, List<string>, UsizeEq, UsizeHash, crt_Core.mod_Borrow.Impl_Core_Borrow_Borrow_T_for_T<usize>, UsizeEq, UsizeHash>).m_Index(groups, (usize)2).m_Len());
#else
        Assert.Equal(2u, (uint)default(crt_Std.mod_Collections.mod_Hash.mod_Map.Impl_Core_Ops_Index_Index_Ref_Q_for_HashMap_K_V<usize, usize, crt_Alloc.mod_Vec.s_Vec<string>, UsizeEq, UsizeHash, crt_Core.mod_Borrow.Impl_Core_Borrow_Borrow_T_for_T<usize>, UsizeEq, UsizeHash>).m_Index(groups, (usize)2).m_Len());
#endif
#if R2CS_CS_LISTS
        Assert.Equal(1u, (uint)default(crt_Std.mod_Collections.mod_Hash.mod_Map.Impl_Core_Ops_Index_Index_Ref_Q_for_HashMap_K_V<usize, usize, List<string>, UsizeEq, UsizeHash, crt_Core.mod_Borrow.Impl_Core_Borrow_Borrow_T_for_T<usize>, UsizeEq, UsizeHash>).m_Index(groups, (usize)1).m_Len());
#else
        Assert.Equal(1u, (uint)default(crt_Std.mod_Collections.mod_Hash.mod_Map.Impl_Core_Ops_Index_Index_Ref_Q_for_HashMap_K_V<usize, usize, crt_Alloc.mod_Vec.s_Vec<string>, UsizeEq, UsizeHash, crt_Core.mod_Borrow.Impl_Core_Borrow_Borrow_T_for_T<usize>, UsizeEq, UsizeHash>).m_Index(groups, (usize)1).m_Len());
#endif

        var mapped = ToList(new List<Res.s_Result<int, string>> { Ok(1), Err<int>("e") }.m_Iter().m_MapOk(x => x + 1));
        Assert.Equal(2, Assert.IsType<Res.s_Result<int, string>.v_Ok>(mapped[0].Value).f_0);
        Assert.IsType<Res.s_Result<int, string>.v_Err>(mapped[1].Value);

        var flattened = ToList(new List<Res.s_Result<Opt.s_Option<int>, string>> { Ok(Some(1)), Ok(None<int>()), Err<Opt.s_Option<int>>("e") }.m_Iter().m_FlattenOk());
        Assert.Equal(2, flattened.Count);
        Assert.Equal(1, Assert.IsType<Res.s_Result<int, string>.v_Ok>(flattened[0].Value).f_0);
    }
}
