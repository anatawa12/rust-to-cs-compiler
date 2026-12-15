# `?` と式中の `return` の扱い (方針メモ)

状況: 2026-12 時点。決まったことと、まだ決まっていないことを分けて書く。

## 問題

Rust は式の途中に `?` や `return` を書けるが、C# は文でしか `return` できない。

- `?` は `Try(x)` になり、`Err`/`None` のとき `NotImplementedException` を投げていた。
- match 式の腕の `return` は `throw Returns(...)` になり、誰も catch していなかった。

`Out.cs` の `?` は 273 か所 (文の位置 約 154、式の途中 約 119)。match 式の中の `return` は 4 件で、すべて `let x = match …` の形。

## 決まったこと

1. **A1: `?` は EIR で `match` + `return` に変換する。**
   - `e?` (Result) → `match e { Ok(v) => v, Err(err) => return Err(From::from(err)) }`
   - `e?` (Option) → `match e { Some(v) => v, None => return None }`
   - 全部の `?` を変換する。これで `?` は `return` の扱い (A2) に一本化される。
   - 変換は、構文木を持たない「合成ノード」を EIR に足して行う (下記「EIR の合成ノード」)。
     `RawCodeExpr` で C# を直接埋める方法は、emit 時の文脈 (ジェネリクスの置き換え) に依存するので採らない。
2. **A2: まず、既存の持ち上げ (`ExpandBlockExpr`) を、制御構造の変更が少ない範囲で拡張する。**
   - `let x = match …` / `x = match …` で腕に `return`/`break`/`continue` があるものを `switch` 文にする。
   - 文の位置の `?` (`let x = e?;`、`x = e?;`、`e?;`、`return e?;`、関数末尾の `e?`) は、A1 の変換後にこの持ち上げで普通の C# の `return` になる。
3. 進め方: EIR のリファクタ → `?` の match 化 (commit) → 単純な範囲の持ち上げ。

## まだ決まっていないこと

- 持ち上げられない、式の途中の `return` (条件式、引数、初期化子などの中の `?` を含む) をどうするか。候補:
  - IL 後処理で `throw` を `return` に書き換える (当初の案。目印方式なら async の state machine を解析しなくてよい)
  - 例外 + 関数ごとの catch
  - 持ち上げの範囲を広げる (評価順序を保つ一時変数化)
- それまでは、式の途中の `return` は `throw Returns(...)` のまま (実行時に例外)。

## EIR の合成ノード

EIR の意味情報 (型、パスの解決、ローカル変数) は、すべて rust-analyzer の構文木から引いている。
合成ノードには構文木がないので、意味情報を別の表に持たせる。

- `NodeInfo::Synthetic(SyntheticId)`: 合成ノードの印。
- `EirSemantics` の表 `SyntheticId → 情報`:
  - 型 (式・パターン)
  - パスの解決と、ジェネリック引数
  - 合成ローカル変数の名前
  - 由来 (位置表示用の元の構文ノード。`?` なら `?` の式)
- `type_of_expr` / `type_of_pat` / `resolve_path` / `location` などは、この表も見る。
  そのため、emitter や transformer の既存の処理は、合成ノードもそのまま扱える。
- ローカル変数は `hir::Local` を作れないので、emitter は `Binding = Local | Synthetic` で名前を管理する。
- 合成ノードは `src/codegen/body/eir/synthetic.rs` の `SyntheticBuilder` で作る。作るときに表へ登録する。
- `eir::Path::Synthetic(SyntheticId)` は、作るときに解決済みのパス。解決結果 (`PathResolution` と
  ジェネリック引数、または合成ローカル変数) は表にある。
  - ジェネリック引数は `GenericSubstitution` (外から作れない) ではなく `Option<Vec<Type>>` で持つ。
    `resolve_path_with_subst` の戻り値もこれに揃えた。
- 既存の特殊なパスの扱い:
  - `Path::ScopedName` (`format!("{name}")` の暗黙のキャプチャ) は、解決のたびにスコープの名前を
    全部たどっていた。マクロを EIR にするときに一度だけ解決して `Path::Synthetic` にした。
  - `Path::IdentPat` は残す。「この宣言パターンが作る変数」を指すパスで、`to_def` で `hir::Local` を
    正確に取るだけなので、嘘の構文ノードではない。合成ローカル変数は、これと並ぶ `Path::Synthetic` で指す。
  - `CallExpr` などの node_info にマクロ式を入れている所 (`assert!`、`log` 系など) と
    `Path::MethodCall` は、今回は変えない。
- 合成の `return` 式は今のところ型を持たない (never 型を作る API がない)。
  `is_divergent` で必要になったら `ra_internal` に never 型を作る関数を足す。
