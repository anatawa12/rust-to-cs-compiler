# rust-to-cs-compiler

rust-analyzer の HIR を使って Rust を C# に変換するトランスパイラ。
目標は vrc-get-vpm (submodule `vrc-get/vrc-get-vpm`) を C# に変換して VPMPackageAutoInstaller で使うこと。

- `design/design-v1.md` は古い。方針の参考程度にとどめ、現在の実装 (`src/`) と最近のコミットを優先すること。
- Rust との互換はある程度のもので、bit exact は求めない。ライブラリのバージョンで変わり得る範囲 (浮動小数点数の表記の桁や指数の書き方など) を揃えるのは、ex crate の脱 ex 化などの大きな作業より優先度が低い (禁止ではない)。
- 変換対象は自分たちの Rust コードのみで、unsafe は使わない。Rust の事情が大きいコードは `#[cfg(not(r2cs))]` で外し、C# の手書き実装に任せてよい。

## 構成

- `src/`: トランスパイラ本体 (`src/codegen/`)
- `ra_internal/`: rust-analyzer の内部 API (`hir_ty` など API 境界でない crate) にアクセスしてよい唯一の crate。本体からは直接使わない。
  `hir_ty` は upstream で `ra_ap_hir-ide` (`hir_ty` を re-export する) に改名されたが、`Cargo.toml` で `hir_ty` の名前のまま使っている。
  ra の private な型を、同じ形に書いた型と transmute している箇所がある (`internal.rs` の `TypeRepr` / `TypeOwnerId`、`consts.rs` の `ComplexMemoryMap`)。ra (`ra_ap_*`) を更新するときは `grep -rn transmute ra_internal` で全箇所を見て、variant の並びとフィールドの順が ra と一致しているか確かめる。ずれると、たとえば型の owner を読み違えて hir の中で panic する。
  ra にパッチが必要になったら、upstream に出したうえで `[patch.crates-io]` でパッチ済みの crate を参照し、取り込まれた版に更新したら外す。
- `exstd/`: C# 側の core / alloc / std と、一部の外部 crate (`exindexmap` → `indexmap`、`exurl` → `url`、`exuuid` → `uuid`、`extokio` → `tokio`) を Rust で書いたもの。`extokio` は vrc-get-vpm の `io::tokio` が使う `fs` と `AsyncWriteExt` だけで、exstd の同期の `std::fs` (System.IO を `r2cs_cs` で呼ぶ) をスレッドプールで動かす。トランスパイラで変換して `dotnet/r2CsRuntime/*/Generated.cs` になる。ex crate は本物の `serde_core` に依存して書く。本物の `serde_core` (serde の trait と impl)、`serde` (facade。serde_derive の展開が使う `__private` を持つ)、`serde_json`、`serde_path_to_error`、`equivalent`、`serde-value` は ex crate にせず、vrc-get-vpm が使う版を `dotnet/r2CsRuntime/SerdeCore/Generated.cs`、`Serde/Generated.cs`、`SerdeJson/Generated.cs`、`SerdePathToError/Generated.cs`、`Equivalent/Generated.cs`、`SerdeValue/Generated.cs` に変換する。serde_core の変換できない item とランタイムにない std の型への impl は `r2cs-attrs.toml` で外し、unsafe の `format::Buf::as_str` と `Deserialize::deserialize_in_place` は手書き (`SerdeCore/Format.cs`、`SerdeCore/Deserialize.cs`)。serde_json は扱えない機能 (`IoRead` / `from_reader`、`StreamDeserializer`) を `r2cs-attrs.toml` で外し (`raw_value` と `arbitrary_precision` は feature が無効)、ポインタで書く `push_wtf8_codepoint` と `SliceRead::skip_to_escape` は手書き (`SerdeJson/Read.cs`)。それらが使う crate のうち unsafe があるものは手書き: serde_path_to_error と serde_json の `itoa` (`Itoa/Itoa.cs`。整数の `ToString`)、serde_json の `zmij` (`Zmij/Zmij.cs`。浮動小数点数の Debug と同じ形) と `memchr` (`Memchr/Memchr.cs`。使う関数だけ)、serde-value の `ordered-float` と `num-traits` (`OrderedFloat/OrderedFloat.cs`。`OrderedFloat` の比較と hash の witness を `double` で書き、num-traits は impl の型引数に出てくる witness の空の struct だけ)。vrc-get-vpm が使う本物の `hex` も変換する (`Hex/Generated.cs`。`[u8; N]` の `FromHex` は長さごとの impl なので witness になる)。`*byte = ..` (`&mut u8`) で書く `decode_to_slice` だけは手書き (`Hex/Hex.cs`)。`#[derive(Serialize, Deserialize)]` は、serde_derive の展開 (`const _: () = { .. };` の中の impl) をそのまま変換する (`tests/fixtures/run/run_serde_derive`)。Cargo workspace の外 (`exclude`) なので、ルートの `cargo build` ではビルドされない。
  - 外部 crate の ex crate は、C# 名を本物の crate と合わせる。本物の crate を読み込んだ側から見た名前 (定義のモジュールのパス、impl の型パラメータの名前と制約の順) と一致するよう、モジュール構成も同じにする (`exindexmap` は `indexmap` の `map`、`map::iter` など)。本物の crate の unstable のメソッドは ex crate になくてよく、impl の witness でもデフォルトメソッドを転送しない。`#[doc(hidden)]` のメソッド (private API) は本物の crate のコードが呼ぶので ex crate にも書き、witness でも転送する。
  - `exindexmap` は ex crate のまま保つ (本物に戻すのはやめた)。脱 ex の目的は本物のコードの写しを保守しなくて済むことだが、indexmap では戻すのに要るもの (hashbrown の unsafe の raw table の置き換え、indexmap 自身の unsafe、`&mut` を通した値型と型パラメータの値への書き込み、impl の制約の witness を使う値の interface の trait の impl、const generic の値) のコストに見合わないため。
  - 本物の crate の item には、`r2cs-attrs.toml` で r2cs 属性を外から挿せる (下の「r2cs 属性」)。本物の crate の変換できない item を `r2cs_skip` で外すのに使う。
- `dotnet/r2CsRuntime/`: C# ランタイム。`dotnet/r2CsNative/`: vrc-get-vpm の変換結果 (`Out.cs`) をビルドするプロジェクト。HTTP クライアントは C# の interface `IHttpClient` で表し、`t_HttpClient` の witness `HttpClientWitness` がそれに転送する (`Http.cs`)。System.Net.Http を使う `HttpClient` の実装は Rust (`vrc-get-ws/net-http`。`dotnet/r2CsNative/NetHttp/Generated.cs` に変換する) で、.NET を `r2cs_cs` で呼ぶ。.NET の型だけで書く送信の例外の変換とレスポンスの `Stream` は `NetHttp.cs`、`IHttpClient` にする `NetHttpClient` は `Http.cs`。legacy assets の GUID は Unity の `AssetDatabase.GUIDToAssetPath` で探す (`FindLegacyAssets.cs`。r2CsNative は Unity API のスタブ `dotnet/Vpai/UnityStubs/` を参照する)。
- `dotnet/Vpai/`: VPMPackageAutoInstaller の C# 実装 (`Assets/InstallerSource/` の .cs と、Unity API のスタブ `UnityStubs/`) の複製。VPAI はこのリポジトリで上書きする。`Vpai.csproj` が VPAI、r2CsRuntime、r2CsNative (`Out.cs` を含む) を 1 つの DLL にビルドする。スタブは Unity の実アセンブリに解決されるよう別アセンブリ。config.json の読み込みとインストールの流れは Rust (`vrc-get-ws/vpai`。vrc-get-vpm と同じ workspace) で書いて `dotnet/Vpai/Generated.cs` に変換し、ダイアログとプログレスバーは trait `InstallerUi` (C# の `IInstallerUi` に転送する witness `InstallerUiWitness`) で C# 側が持つ。`Installer.cs` はその呼び出しだけで、`VPMPackageAutoInstaller.cs` は Unity とつなぐ部分だけ。VrcGetCs、semver.net、SimpleJson は含めていない。
- `dotnet/Vpai.Tests/`: `Installer` のテスト (ローカルの HTTP サーバを使う)。ビルドに `Out.cs` が必要。
- `dotnet/PostProcess/`: ビルドした DLL を Mono.Cecil で書き換えるツール。`Vpai.csproj` がコンパイル直後に実行し、`Anatawa12.VpmPackageAutoInstaller` 名前空間以外の public 型を internal にする (Unity プロジェクトの他のアセンブリから見えず、衝突もしないように)。また、C# のコンパイラだけが読み、実行時に使われない属性 (Nullable、RequiredMember など) を消す。その後、VPAI の名前空間の型から辿れない型とメソッドを消す (tree shaking。`TreeShake.cs`。witness の struct は型引数に出てくると辿れ、その virtual メソッドは、実装する interface のメソッド (名前と、型引数を置き換えたシグネチャで対応させる) か override する base のメソッドが辿れたら残す)。最後に、VPAI の名前空間の外の名前を短くする (`Rename.cs`。型とメソッドはスタックトレースで読める名前 (接頭辞を外し、`block_..` は `b<n>`、witness は `Impl_<Trait>_for_<Self>`) にし、フィールドと型パラメータは短い id、引数は名前なし。#Strings を 64 KiB 未満にして index を 2 バイトにするため)。元の名前は DLL の隣の `<dll>.names.tsv` に出す (スタックトレースを読むときと、DllTools が crate ごとに数えるときに使う)。Vpai.Tests はこの DLL に対してコンパイルするので、テストは VPAI の名前空間の API (`Installer`) だけを使う (変換したコードの名前は変わる)。テストから使う API も VPAI から辿れる必要がある。PostProcess はコンパイルした直後にだけ動く (中間の DLL をその場で書き換えるので)。PostProcess を変えたら `--no-incremental` でビルドする。処理は pass (`IPass`) ごとのファイルで、`Program.cs` がオプションで選んだものを順に実行する。
- `dotnet/DllTools/`: ビルドした DLL を調べるツール。`dotnet run --project DllTools -- size <dll>` で、PE の section、metadata の heap と table、crate (`crt_*`) ごとの型・メソッド・IL・#Strings・#Blob、custom attribute の種類ごとの数を出す (PostProcess が名前を変えた DLL では、隣の `.names.tsv` から元の名前を読む)。`modules <dll> [crate] [depth]` で、モジュール (`mod_*`) ごとの型・メソッド・IL を出す。
- `dotnet/r2CsRuntime.Tests/`: ランタイムのテスト。`dotnet/r2CsNative.Tests/`: `dotnet/r2CsNative/` の手書き実装 (IO、HTTP など) のテストと、変換した vrc-get-vpm でパッケージをインストールする E2E テスト (`InstallFlowTest` はローカルの HTTP サーバ、`RealRepositoryTest` は vpm.anatawa12.com を使う)。ビルドに `Out.cs` が必要。ネットワークなしでは `--filter Category!=Network` で実行する。
- `vrc-get-ws/`: vrc-get-vpm (と本物の serde、VPAI の `vpai`、HTTP クライアントの `net-http`) を変換するときに読み込む workspace。vrc-get-vpm を path で参照する空の crate で、vrc-get の workspace の他のメンバー (vrc-get-gui など) と feature が統合されないようにする (vrc-get-vpm は `default-features = false`)。`run-test.sh` が `vrc-get/Cargo.lock` をコピーしてから変換するので、依存のバージョンは vrc-get と同じになる。ルートの workspace の外 (`exclude`)。
- `test_ra_analyze_only/`: rust-analyzer の解析だけを試す別ツール。変換処理には関与しない。
- `tests/`: トランスパイラのテスト (`cargo test`)。テスト用の crate は `tests/fixtures/<種類>/<crate 名>/` に置く。ディレクトリ名を crate 名にし、`Cargo.toml` に空の `[workspace]` を書く。1 crate の変換に数秒かかるので、ケースは crate 内の関数やモジュールで分ける。
  - `tests/fixtures/ui/`: 変換できないコードのエラーのテスト (`tests/ui.rs`)。報告されるエラーの (行, ID) が、ソースの `//~ ERROR <ID>` 注釈と一致することを確かめる。
  - `tests/fixtures/run/`: 変換結果の実行テスト。`#[cfg_attr(test, test)] pub fn test_*()` の中で `assert!` する。async のテストは `pub async fn async_test_*()` に書き、Rust では `#[cfg(test)]` の中の `#[test]` が `futures::executor::block_on` で、C# では `SingleThreadContext.Run` で最後まで実行する (`run_async`)。Rust では `cargo test` (`tests/run.rs`)、C# では `run-test.sh` が `dotnet/r2CsFixture.Tests/Generated/` に変換したものを `dotnet/r2CsFixture.Tests/` が実行する。
- trait の制約は witness で表す (`src/codegen/witness.rs`)。trait は interface `t_Trait<P_Self, …>` になり、メソッドは `self` を最初の引数に取る。impl ブロックはその interface を実装する struct `Impl_<Trait>_for_<Self>` (impl のモジュールのクラス内) になり、呼び出しは `default(W).m_F(self, …)`。struct 名の `<Trait>` は crate とモジュールのパスで修飾する (`core::clone::Clone` なら `Core_Clone_Clone`、`Impl_Core_Clone_Clone_for_i32`)。呼び出し側が他の crate の impl の名前を計算するので、同じモジュールの他の impl によらず決まるようにしている。型パラメータの制約は、制約ごと (supertrait も別に) の型パラメータ `W_<型>_<Trait>` で渡す。こちらは宣言の中だけの名前なので修飾せず、同じ宣言で別の trait が同じ名前になるときだけ `W_T_Named_1`、`W_T_Named_2` と番号を付ける。関連型の制約 (`type Error: Error;`) も `W_D_Error_Error` のように witness で渡す (trait のデフォルトメソッドの `Defaults` にも)。ADT のクラス自体は interface を実装しない。手書きの関数も、制約があれば witness の型パラメータを取る。
  - witness にしない (従来どおり型が interface を実装する) trait:
    - core / alloc / std の trait (C# の crate 名で判定するので、本物の crate と exstd の両方に効く)。trait ごとに witness に移した (Clone、比較、Hash、Default / From 系、Debug / Display / Error / ToString、AsRef、`fmt::Write`、`ToOwned`、`Index` / `IndexMut`、`Deref` / `DerefMut`)。std の impl の witness は、本物と同じモジュールに ex crate で書く。本物の impl のモジュールは `--dump-impls core::clone::Clone` (`--manifest-path` と `--crate-name` も要る) で一覧できる。
      - `core::io::Write` は witness (`Vec<u8>` の impl を interface で表せないため)。
      - `Clone` は witness (`Copy` は呼ぶものがないので、`Sized` などと同じく無視する)。Rust で書けない std の impl の witness (配列、`Box`、`NonZero` など) は手書き (`Core/CloneImpls.cs`)。`Cow<B>` は C# で `B` の型なので、`Cow` の impl の witness も手書き (`Alloc/Cow.cs`、`Alloc/String.cs`)。手書きの型 (`Sha256AsyncWrite.cs` など) の witness も手書きする。コンパイラ組み込みの impl (`()`、タプル、クロージャ、関数ポインタ) は `Core/Clone.cs` の `r2CsRuntime.Builtin_Clone_*`。
      - 比較 (`PartialEq` / `Eq` / `PartialOrd` / `Ord`) は witness。excore の trait は本物の core と同じ形で、プリミティブ、`str`、スライス、配列、参照、タプル (`tuple.rs`、型パラメータ名は本物の `tuple_impls!` に合わせる) の impl を書いている。Rust で書けない impl (`Box`、`NonZero`) と `str` / `bool` / `char` の比較の本体は手書き (`Core/CmpImpls.cs`)。
        - `==` や `<` は、両辺の参照を外して C# のプリミティブ (整数 (i128 / u128 以外)、浮動小数点数、`bool`、`char`。順序では `bool` と `char` を除く) なら C# の演算子、それ以外は `default(W).m_Eq(a, b)` などの witness の呼び出しになる。i128 / u128 (`Int128.cs` の `I128` / `U128`。値は `BigInteger`) は `as`、`Display` / `Debug`、`FromStr`、比較 (excore の impl が手書きの `m_I128Cmp` / `m_U128Cmp` を呼ぶ)、狭い整数への `TryFrom` (excore の `convert::num`) だけで、演算の impl はまだない。
        - 型パラメータを持たない impl に限り、ADT のクラスに witness へ転送する演算子、`Equals`、`CompareTo` (`IComparable<T>`) を出力する (手書きの C# 向け)。
        - witness の名前では、`Self` をデフォルトに持つ trait の型引数 (`PartialEq<Rhs = Self>` の `Rhs`) が `Self` と同じなら省く (`Impl_Core_Cmp_PartialEq_for_String`、`Impl_Core_Cmp_PartialEq_str_for_String`)。
        - excore の中では、derive と演算子は本物の core の trait を使い、excore の impl は excore の trait を実装する。excore の総称的なコードでは演算子でなくパスで呼ぶ (`PartialEq::ne(&a, &b)`)。
      - `FromIterator` / `Extend` は witness。`collect()` は `default(W_B_FromIterator).m_FromIter(iter)` になる。Rust で書けない impl (`Option` / `Result` への `collect`、`VecDeque`、`FuturesUnordered`) の witness は手書き (`Core/CollectImpls.cs` など)。`()` を返す witness のメソッドは C# で `void` になり interface と合わないので、`impl FromIterator<()> for ()` はまだない。
      - `Hash` / `Hasher` / `BuildHasher` / `Borrow` / `BorrowMut` は witness。map / set のキーは、本物と同じ制約 (`K: Eq + Hash`、`K: Borrow<Q>`、indexmap の `Q: Hash + Equivalent<K>`) の witness で hash して比べる (exindexmap は FNV の hasher を持つ)。Rust で書けない impl (`Box`、`NonZero`) は手書き (`Core/Hash.cs`)。型パラメータを持たない `Hash` の impl は、ADT のクラスに witness で計算する `GetHashCode` を出力する。
        - ex crate (exalloc、exstd、exindexmap) の `Hash` / `Hasher` / `Borrow` は `excore::hash::Hash` などとパスで書く。ex crate の impl は excore の trait を実装するので、制約もそれに合わせる (本物の `Hasher` には unstable のメソッドもあり、その impl の witness は転送しない)。ただし exstd の `HashMap` / `HashSet` のキーの `K: Borrow<Q>` は本物の `Borrow` (本物の `equivalent` の blanket impl が要るため。C# の名前は同じ)。
        - serde-value が使う `BTreeMap` は exalloc に、キーでソートした `Vec` で書いた (TODO: C# の `SortedDictionary` などへの置き換え)。
        - `VecDeque` も exalloc に、`Vec<Option<T>>` のリングバッファで書いた。
      - `Default` / `From` / `Into` / `TryFrom` / `TryInto` / `FromStr` は witness。`x.into()` は `U: From<T>` を証明する impl があればその witness の `m_From` (C# の型が同じなら省く)、なければ `T: Into<U>` の witness の `m_Into` になる。`s.parse()` は `F: FromStr` の witness の `m_FromStr`。Rust で書けない impl (`Box<str>`、`Box<dyn Error>`、`PhantomData`、`NonZero`) の witness は手書き (`Core/ConvertImpls.cs`)。`impl Default for ()` はまだない。`impl<T, U: Into<T>> TryFrom<U> for T` の `Error` は本物と同じ `Infallible` (`!`。C# の `Never`)。整数どうしの `TryFrom` は本物と同じモジュール (`convert::num`、`usize` / `isize` は 64 bit の `convert::num::ptr_try_from_impls`) にある (i128 / u128 への変換はまだない)。
        - `AsRef` / `AsMut` も witness。exstd の `Path` / `OsStr` のメソッドは本物と同じ `P: AsRef<Path>` などの制約を取る。手書きの C# から `&str` で作るときは `s_Path.Of` / `s_OsStr.Of` を使う。Rust で書けない impl (`Box`) の witness は手書き (`Core/ConvertImpls.cs`)。
        - witness でない trait の `self` を取らない関数は表せない (`r2cs_unsupported_static_method_of_interface_trait`)。以前の `Statics` (型パラメータ `P_T_statics`) はなくした。
        - 派生した `Hash::hash<H>` の呼び出しは ra が置換を返さないので、引数の型から `H` を求める (`derive_method_call_generics`)。
      - `Debug` / `Display` / `Error` / `ToString` は witness (メソッドはすべて `m_Fmt`)。`format!` などの穴は `r2CsRuntime.FmtHelper.Display<T, W>(x)` / `Debug<T, W>(x)` (`Core/Fmt.cs`) になる (`str` と `String` の Display だけは `ToString`)。`to_string()` は exalloc の blanket impl `impl<T: Display + ?Sized> ToString for T` の witness。Rust で書けない impl (`Arguments`、`NonZero`、`Box`) と、整数・浮動小数点数・`char`・`str` の本体は手書き (`Core/Fmt.cs`、`Core/FmtImpls.cs`)。手書きの型の witness はその型のファイルに書く。
        - 型パラメータを持たない `Display` の impl と、`Display` (か、それを supertrait に持つ trait) の `dyn` の `Of` には、witness で文字列にする `ToString` を出力する。
        - `Result::unwrap` などは本物と同じく `E: Debug` を要求し、panic のメッセージを witness で作る。
    - 値が実装する interface で表す trait: trait first、`r2cs_disposable`、C# の型に消去される trait (`Fn*` / `Future` / `Iterator` など)、ランタイムに interface を手書きしている trait (`Stream`、futures の io trait)。一覧は `witness.rs` の `is_value_interface_trait`。
    - それらを supertrait に持つ拡張 trait (`Itertools: Iterator`、`StreamExt: Stream` など)。メソッドはランタイムの interface に手書きしてある。
    - `r2cs_native` のモジュール内の trait、関連型しかない trait (ただし witness の supertrait を持つものは witness。例: `DeserializeOwned`)。変換する crate の、item も supertrait もない marker trait (serde_json の `private::Sealed`) は、`usize` などが interface を実装できないので制約ごと捨てる。
  - それ以外 (変換する crate の trait、serde など外部 crate の trait) は witness。ex crate の関数は、本物の crate と同じ制約を持たないと、呼び出し側の witness の型引数と食い違う。
  - inherent impl のメソッドが where 句で impl の型パラメータに付けた制約 (`fn get<Q>(&self, k: &Q) where K: Borrow<Q>`) と、型パラメータ以外の型に付けた制約 (`where String: Borrow<Q>`) も、メソッドの witness になる。ただしスライスなど組み込み型の impl (手書きのメソッド) は除く。
    - その制約や impl の制約の関連型も、ADT のクラスが持たないもの (`Option::as_deref` の `where T: Deref` の `Target`) はメソッドの型パラメータになる (`m_AsDeref<P_T_Target, W_T_Deref>`)。呼び出し側は impl の型引数から求めた型を渡す。
  - `Deref` は witness。autoderef (メソッド呼び出しの受け手、フィールド、deref 強制) で C# の型が変わる段ごとに `default(W).m_Deref(x)` になる (参照と `Box` は C# で同じ型なので段にならない)。型パラメータを持たない impl は、ADT のクラスに witness へ転送する `m_Deref()` も出力する。ex crate は autoderef に lang item が要るので本物の `std::ops::Deref` を実装し、excore の `ops::deref::Deref` は C# の interface を出すためだけにある。Rust で書けない impl (`Vec`、`String`、`Box`、`LazyLock`) の witness は手書き (`Core/DerefImpls.cs`、`Std/LazyLock.cs`)。`DerefMut` も witness だが、可変の autoderef も `Deref` の witness を使う (C# では同じ参照を返すため)。
  - `a[i]` は、スライス、配列、`str`、`Vec`、`String` では手書きの `.Index(i)` になる (`SliceIndex` の impl で、`SliceIndex` は sealed なので組み込みとして扱う。これらを `Index` の制約に渡すことはできない)。それ以外は `Index` の witness の `default(W).m_Index(a, i)` で、書き込み先 (`a[i] = v`、`a[i].push(x)`、`&mut a[i]`。ra が `index_mut` に解決したもの) は `IndexMut` の witness の `m_IndexMut`。base は autoderef する。`m_IndexMut` は値を返すので、要素が値型だと書き込みが元に戻らない (TODO)。
  - witness trait の interface は、自分の関連型の後ろに supertrait (witness trait のもの) の関連型も取る (`t_IndexMut<P_Self, P_Idx, A_Output>`、`t_DerefMut<P_Self, A_Target>`)。型パラメータの制約 `T: IndexMut<I>` の関連型の型パラメータにも、supertrait の関連型 (`P_T_Output`) を含める (`assoc_type_params_of`)。
  - `I: Iterator` の型パラメータは、ほかに witness trait の制約 (`I: Iterator + Clone`) があっても `IEnumerator<P_I_Item>` に消去し、その制約は消去した型の witness (`t_Clone<IEnumerator<P_I_Item>>`) になる。
  - C# では impl とメソッドの型パラメータが同じスコープにあるので、impl のもの (inherent impl ではクラスの名前にしたもの) と同じ名前のメソッドの型パラメータは `P_T_1` のように番号を付ける (デフォルトメソッドを転送する witness のメソッドも)。
  - ADT のクラスの C# の `GetEnumerator` は値の `IntoIterator` の `into_iter` (消費するものもある) なので、`for x in &v` / `&mut v` (`v` が自分の `IntoIterator` を持つ ADT) は `v.m_Iter()` / `m_IterMut()` で回す。`(&v).into_iter()` の呼び出しも同じ。
- 範囲 (`a..b`、`a..=b`、`a..`) は C# の `Range<T>` (`Range.cs`) で、`for` ではどの整数型でも拡張メソッドの `GetEnumerator` で回す。`Iterator` (と、それを supertrait に持つ trait) のメソッドの受け手にしたときは、トランスパイラが `.GetEnumerator()` を足す。
- スライスと `Vec` の `iter()` は `SliceIter<T>` (`Core/Iter.cs`) を返し、`IEnumerator<T>` の `next_back` / `len` (`DoubleEndedIterator` / `ExactSizeIterator`) はそれにだけ答える (ほかの enumerator では `NotSupportedException`)。
  - `core::iter::Fuse<I>` は `I` の C# の型にする (`m_Fuse` は終わりで止まる enumerator を返す)。derive した `Clone` / `Debug` の witness は `I` のものへ転送する手書き (`Core/Fuse.cs`)。
  - 型パラメータへの blanket impl (`impl<T: A> B for T`) も `Impl_B_for_T<P_T, W_T_A>` として変換する。本体を変換できない impl は `r2cs_native` を付けて witness の struct を手書きする。`r2cs_native` の型への impl は、手書きのクラスのメソッドへ転送する。
  - impl の型パラメータのうち、self の型の無視する型パラメータ (`impl<K, V, S> Deserialize for HashMap<K, V, S>` の hasher の `S`) に渡すものは、その impl を出力する間はデフォルトの型 (`RandomState`) に置き換える (本体の `S::default()` や、`S` を型引数に持つ型の witness のため)。exstd の `with_hasher` などは hasher の C# の型を型パラメータに取る。
  - `#[derive]` の impl は ra では型パラメータを持たないので、ADT の型パラメータと、それぞれへの derive した trait の制約 (と ADT が宣言した制約) を付けて出力する。ADT で無視する型パラメータ (hasher の `S` など) に渡す impl の型パラメータも無視する。
  - witness trait のデフォルトメソッドに `r2cs_native` を付けると、`Defaults` の `partial` メソッドになる (trait の interface と `Defaults` は `partial`)。
  - witness を型パラメータに取る手書きの拡張メソッドは、C# 14 の `extension` ブロックではなく従来の static の拡張メソッドで書く (ブロックのメソッドは型引数を明示した呼び出しが解決されない)。 値が C# の型に消去される trait (`Iterator` など、またはそれを supertrait に持つ `Itertools` など) のメソッドでは、受け手の型引数が推論されなくなるので、型引数の先頭に受け手の要素の型 (`Iterator` / `Stream` の `Item`、`Future` の `Output`、`TryStream` (`TryStreamExt`) の `Ok` と `Error`) を取る (`m_MaxByKey<T, B, W_B_Ord, …>(this IEnumerator<T> self, …)`、`m_Cloned<Item, T, W_T_Clone>`、`m_TryForEachConcurrent<T, E, P_Limit, W_Limit_Into>`)。トランスパイラが呼び出しに足す (`erased_receiver_type_args`)。
  - witness trait の `dyn Trait` は、`self` を取らないメソッドの interface `d_Trait<…>` になる。`&T` や `Box<T>` から変換するところで、値と witness を `d_Trait<…>.Of<T, W>` に包む。`dyn Trait` 自身の witness は `Impl_Trait_for_Dyn_Trait<…>`。supertrait (witness trait のもの) があれば `d_Trait : d_Super` とし (`dyn Super` への upcast は C# の変換)、`Of<P_Self, W_Self_Trait, W_Self_Super, …>` が supertrait のメソッドを明示的に実装する (`Display` と `Debug` の `fmt` のように名前がぶつかるため)。`dyn Trait: Super` の witness は `Impl_Super_for_Dyn_Trait` で、`d_Super` にキャストして呼ぶ。型パラメータを持つ supertrait、関連型、`Self: Sized` のメソッドを持つ trait の `dyn` と、`impl Trait` の値はまだ変換できない (`r2cs_unsupported_witness_trait_value`)。
- 型引数を具体的な型にした impl (`impl Map<String, Value>`。inherent impl と、witness でない trait の impl) の `self` を取るメソッドは、ADT のクラスではなく名前空間の直下のクラス `<ADT の C# 名の . を _ にしたもの>_Ext` の拡張メソッドになる (`crt_SerdeJson_mod_Map_s_Map_Ext`)。クラス `s_Map<P_K, P_V>` の中では `this` が `s_Map<P_K, P_V>` になり、型が合わないため。`self` を取らない関数はクラスに残し、クラスの中の `GetEnumerator` などの橋渡しは `this` をキャストして呼ぶ。struct が消去しない型パラメータを消去する impl (`struct Seq<I, E>` への `impl<I: Iterator, E>`。クラスは `s_Seq<P_I, P_E>`、self の型は `s_Seq<IEnumerator<P_I_Item>, P_E>`) も同じく拡張メソッドにし、impl の型パラメータをメソッドの型パラメータにする (`m_End<P_E, P_I_Item>`)。型引数を具体的な型にした impl が型パラメータも持つ場合 (`impl<T, E> Option<Result<T, E>>`) も、impl の型パラメータをメソッドの型パラメータにする。参照 (C# で消える) と、無視する型パラメータ (allocator の `A = Global`) の引数は、具体的な型とみなさない (本物の `impl<T> Option<&T>` は `s_Option<P_T>` の `this` のまま)。
- 長さが決まった配列 (`[T; 3]`) への impl の witness は、名前に長さを入れる (`Impl_..._for_Array_3_T`。C# の型はどの長さも `T[]` なので、長さごとの impl を区別するため)。const generic の長さ (`[T; N]`) は `Array_T`。 typenum の長さの `hybrid_array::Array<T, N>` (sha2 の `Digest` の出力) も `T[]` にし、`a[..]` は配列と同じ組み込みの index にする。
- `!` の値 (`panic!`、`unreachable!`、`unimplemented!`、`todo!`) は `throw new PanicException(..)` で、メッセージは Rust と同じ。どの型の位置にも置ける。
- 参照を通した代入 (`*r = v`) は、C# では参照が値のオブジェクトそのものなので、その中身を置き換える。できるのは enum (`set`) と `String` / `Vec` (手書きの `set`) だけ (それ以外は `r2cs_unsupported_assignment_through_reference`)。参照の変数を通した `mem::replace(r, v)` / `mem::take(r)` / `mem::swap(a, b)` も、同じ型なら `replace` (`take` は `Default` の witness の値と) と `set` になる (`&mut place` の引数は C# の `ref`)。
- 変換できないコードは `codegen::diagnostics::error` で `error[ID]: 説明` と場所を報告し、同じ ID (`r2cs_unsupported_*`) を出力に書いて C# のビルドを失敗させる。エラーがあってもトランスパイラは出力を最後まで書き、終了コード 1 で終わる。
- `clippy.toml` の `disallowed-methods` に従う (例: `Function::ret_type` ではなく `ret_ty`)。`ra_ap_hir` の公開 API で足りない、または正しく扱えない場合は、`ra_internal` に拡張 trait などのラッパーを追加し、必要なら元のメソッドを `disallowed-methods` に追加する。

## vrc-get submodule

`vrc-get/` は `vrc-get/vrc-get` の `vpai-fork` ブランチを指している (master に取り込める形のフォーク。以前の、master から離れたフォークのコミットは、下の `refs/keep/` に残っている)。このブランチには master に出せる変更 (VPAI が使う API、変換できる形への書き換え) だけを入れ、r2cs 属性 (`cfg(r2cs)` を含む) は書かない。vrc-get-vpm の item の r2cs 属性は `r2cs-attrs.toml` の `[vrc_get_vpm]` に書く (`#[cfg(not(r2cs))]` の代わりは `r2cs_skip`)。

- vrc-get の変更は原則避け、トランスパイラ側か手書き実装で対応する。
- どうしても必要な場合は変更してよいが、このセッションからは push しない。`git format-patch` でパッチにして `vrc-get-patches/` に置き、ユーザーに push を頼む (worker に貼れるテキストで渡す)。
  - `run-test.sh` が submodule の working tree に当てる (コミットはしないので、submodule の参照先は変わらない)。当て済みのパッチは飛ばす。
  - submodule の参照先を、push されていないコミットに変えてコミットしない。
  - ブランチに取り込まれたら、submodule を更新してパッチを消す。
- このリポジトリの履歴が submodule として指したコミットは、vrc-get の `refs/keep/<SHA の全桁>` に残す (ブランチを書き換えても GitHub の GC で消えないように)。submodule の参照先を新しいコミットに変えるときは、worker に渡すテキストにその ref の push も入れる (`git push origin <SHA>:refs/keep/<SHA>`)。

## r2cs 属性

変換時は `cfg(r2cs)` が有効になる。変換の挙動を制御する属性は `#[cfg_attr(r2cs, ...)]` で付ける。属性を追加・変更したらこの一覧も更新すること。

OS の cfg (`windows`、`unix`、`target_os`、`target_family`) は、変換を走らせるホストでは決めない (C# の出力はどの OS でも動くため。`src/codegen/os_cfg.rs`)。`cfg!(..)` は実行時の判定 (`Cfg.IsWindows()` など、`r2CsRuntime/Cfg.cs`) になり、OS 以外の atom は crate の cfg で決まる。`#[cfg(..)]`、`#[cfg_attr(..)]`、`cfg_select!` で OS によって変わるものは `r2cs_unsupported_os_cfg` で報告するので、`if cfg!(..)` で書くか `r2cs_native` にする。C# の出力が動く OS (Windows、Linux、macOS) のどれでも同じ値になるもの (`#[cfg(all(windows, not(r2cs)))]` や `#[cfg(any(unix, windows))]`) は報告しない。

- `#[cfg(not(r2cs))]`: 変換対象から外す。
- `r2cs_skip`: item を出力しない (OS の cfg も報告しない)。trait のメソッドに付けると interface からも外す。`cfg(not(r2cs))` と違い ra からは見えるので、それを使うコードは Rust では通り、C# のビルドで失敗する。主に `r2cs-attrs.toml` で使う。
- `r2cs_native`: 中身を変換せず、`dotnet/r2CsNative/` などに手書きする (型は空の `partial class` だけ出力される)。witness trait の impl に付けると、その witness の struct を出力しない。
- `r2cs_cs = "expr"`: 関数の C# の本体をその式にする (`=> expr;`。シグネチャは変換したもの)。`{name}` は引数 (`{self}` は受け手) の C# の名前、`{{` / `}}` は波括弧になる。引数と戻り値は C# の型のまま渡るので、変換は式に書く (`&str` は `{s}.ToString()`、`&str` を返すなら `r2CsRuntime.Helpers.Str(..)`)。async の関数では、式は戻り値の `RustTask<T>` (メソッドは `async` でない)。.NET の `Task` は `IoTasks.Await(ct => ..)`、その IO の例外を `Err(io::Error)` にするなら `IoTasks.Catch(ct => ..)` で書く (`vrc-get-ws/net-http`)。同期の関数で IO の例外を `Err` にするなら `IoTasks.Try(() => ..)` (`exstd/exstd/src/fs.rs`)。Rust では Rust の本体が動く (Rust で書けないなら `unimplemented!()`)。生成名を書かずに .NET の API を呼ぶためのもの (例: `exstd/exurl`、`exstd/exuuid`)。
- `r2cs_cs_type = "System.Uri"`: ADT の値をその C# の型にする (クラスは出力しない)。inherent impl のメソッドはその型の拡張メソッド (クラス `<ADT の C# 名の . を _ にしたもの>_Ext`) で、`self` を取らない関数は extension ブロックの static メンバー (`System.Uri.m_Parse(..)`) になる。witness trait の impl はそのまま witness になる。メソッドの本体はふつう `r2cs_cs`。型パラメータを持つ ADT と、witness でない trait の impl はまだない。本物の crate の型には `r2cs-attrs.toml` で付ける (`url::Url`)。
- `r2cs_inline`: マクロに付けると、専用の変換より先に、呼び出し箇所で展開して変換する。宣言マクロは付けなくても、専用の変換 (`vec!`、`format!`、log など、`src/codegen/body/eir/macro_expansion.rs`) がなければ展開する。組み込みのマクロのうち `concat!` と `stringify!` も、ra が展開した文字列リテラルにする。
- `r2cs_name_override = "Name"`: 関数や crate の C# 名を指定する。
- `r2cs_trait_first`: trait に付けると、それを実装する型を C# 上でその trait (interface) 型として表す。`Future` と `Iterator` は常に trait first。
- `r2cs_no_trait_first`: 型に付けると、trait first の対象から外す。本物の crate を読み込んだ側からは ex crate の属性が見えないので、ex crate の型 (indexmap の map のイテレータ) は ex crate のソースと `r2cs-attrs.toml` (本物の crate の item) の両方に書く。本物の crate の型 (serde_json の map のイテレータ) は `r2cs-attrs.toml` に書く。
- `r2cs_inherent`: excore の trait に付けると、Rust が本物の core にしか書かせない型 (プリミティブなど) の inherent メソッドを書ける。trait は出力せず、その impl のメソッドを self の型の拡張メソッド (クラス `<trait の修飾名>_Ext`、例 `Core_Num_Float_Ext`) にする。本物のメソッド (`f64::is_nan`) の呼び出しは、名前で C# の拡張メソッドを見つける (`x.m_IsNan()`)。impl の型パラメータはメソッドの型パラメータになる。例: `excore/src/num.rs` の `Float` と `U8`、`excore/src/str.rs` の `methods` (パターンの型ごとに trait を分けて、C# のオーバーロード `m_Split(Rune)` / `m_Split(RustStr)` にする)。
- `r2cs_disposable`: trait に付けると、その interface が `IDisposable` を継承し、それを実装する型 (型パラメータや関連型、`impl Trait` を含む) の値を Rust が drop する位置で `Dispose` する。`futures::io::AsyncRead` は常に disposable (interface は手書きの `FuturesIo.cs`)。 `r2cs_cs_type` の ADT に付けると、その値 (C# の型は `IDisposable`) を drop する位置で `Dispose` する (tokio の `File`)。

`r2cs-attrs.toml` (リポジトリの直下。`--attrs` で別のファイルも指定できる) で、ソースを変えない crate (registry の依存と vrc-get-vpm) の item に r2cs 属性を挿せる (`src/codegen/injected_attrs.rs`)。crate 名のテーブルに、定義のパス (re-export ではない) と属性の文字列の配列を書く (`"format::Buf" = ["r2cs_skip"]`、`'r2cs_name_override = "Name"'`)。impl は `{impl Trait for Type}` (inherent impl は `{impl Type}`) と書き、ra が表示する名前で、lifetime と impl の型パラメータの宣言を除いて比べる。名前は定義のパスの後ろの部分で書いてもよい (`{impl Serialize for ffi::OsStr}`。同じモジュールで名前が被るときに使う)。impl や trait のメソッドは後ろに続ける (`..::{impl Visitor for V}::visit_str`)。同じ書き方の impl が複数あるとき (bound だけが違う inherent impl) は、続くメソッドを持つものを選ぶ。どの item にも当たらない、または複数に当たるパスは、変換する crate (`--crate-name`) のテーブルではエラー (終了コード 2) で、そのモジュールの impl を書き方の形で一覧する。ほかの crate (依存として読み込むだけのもの) のテーブルでは無視する (その workspace の feature で item がないことがあるため。`serde_core` の `Rc` の impl は `rc` feature のときだけある)。ワークスペースにない crate のテーブルも無視する。manifest の隣の `r2cs-attrs.toml` も合わせて読む (fixture の item の属性はそこに書く。例: `tests/fixtures/run/run_items/r2cs-attrs.toml`)。

## 作業ループ

1. `./run-test.sh`: トランスパイラをビルドし、exstd と vrc-get-vpm を変換する。最後に `Out.bak.cs` との diff を表示する。変換エラーがあると、出力は更新したうえで終了コード 1 で終わる (diff の有無は終了コードに影響しない)。
2. `cd dotnet && dotnet build` などで検証する。トランスパイラを変えたら `cargo test` と `dotnet test r2CsFixture.Tests` も実行する。
3. 検証が済んだら `./copy.sh` で `Out.bak.cs` を更新する。更新を溜めると diff の範囲が追えなくなるので、区切りごとに行う。

`Out.cs` / `Out.bak.cs` / `Generated.cs` / `dotnet/r2CsFixture.Tests/Generated/` は git 管理外で、`dotnet build` の前に `./run-test.sh` で生成しておく必要がある。`Out.bak.cs` が無い場合は、最初に `./run-test.sh` の後すぐ `./copy.sh` して基準を作る。

## WIP ファイル

以下は WIP のため作業ブランチでは追跡しない (`.git/info/exclude` で除外)。`wip-files` ブランチで管理している。

- `sync-wip.sh`

ルール:

- 作業ブランチには add しない (`git add -A` などで混ぜない)。
- 変更したら、作業ブランチを先にコミットしてから `./sync-wip.sh "メッセージ"` で `wip-files` に push する。コミットには作業ブランチの HEAD が `Main-Commit:` trailer として記録される。
- 実装が完成したら、`dotnet/r2CsRuntime/Alloc/`、`Core/`、`Std/` など追跡されているファイルへ移す。移動先の作業ブランチへのコミットと、WIP ファイルからの削除 (`sync-wip.sh`) は同じタイミングで行う。

## ブランチ

原則 `rust-analyzer-based` のまま作業し、新しいブランチは切らない。
