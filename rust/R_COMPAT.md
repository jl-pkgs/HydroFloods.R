# data.table / dplyr → Rust

迁移入口是 `hydrofloods::r`。底层使用 Polars 的列式 DataFrame，外层补齐本页列出的
R 行为规则。字段按名称操作，能够新增列；输入用 `data_table!`，输出用 `collect()`。

这是一份有明确范围和真实 R 对照的接口，不是 R 解释器或两个 R 包的完整复刻。
R 原文件还需要翻译成 Rust 表达式；接口保留其处理顺序和主要动词。

## 1. 同一段代码如何翻译

R：

```r
d %>%
  filter(Q > 2) %>%
  mutate(Q2 = Q * 2, Q3 = Q2 + 1) %>%
  group_by(site) %>%
  summarise(n = n(), Q_max = max(Q, na.rm = TRUE),
            Q3_mean = mean(Q3, na.rm = TRUE), .groups = "drop")
```

Rust：

```rust
use hydrofloods::{data_table, r::*};

let d = data_table!(
    "site" => ["B", "A", "A", "B", "C"],
    "Q" => [Some(1.0), Some(5.0), None, Some(f64::NAN), Some(9.0)],
)?;
let result = d
    .filter(col("Q").gt(2.0))
    .mutate([("Q2", col("Q") * 2.0), ("Q3", col("Q2") + 1.0)])
    .group_by(["site"])
    .summarise([
        ("n", n()),
        ("Q_max", max(col("Q"), true)),
        ("Q3_mean", mean(col("Q3"), true)),
    ])
    .ungroup()
    .collect()?;
```

结果为两行，依次是 `A: n=1,Q_max=5,Q3_mean=11` 和
`C: n=1,Q_max=9,Q3_mean=19`。完整可执行例子在 `examples/r_pipeline.rs`。

data.table 的三个位置也有直接对应：

```r
DT[Q > 2, .(Q_max = max(Q, na.rm = TRUE)), by = site]
```

```rust
d.dt(col("Q").gt(2.0), [("Q_max", max(col("Q"), true))], ["site"])
 .collect()?;
```

`dt(i, j, by)` 当前用于按组的单行汇总；无分组的向量 `j` 使用 `.j(...)`。

## 2. 已对接的操作

| R 写法 | Rust 写法 | 已处理的语义 |
|---|---|---|
| `data.table(...)` | `data_table!("Q" => values, ...)` | 列名、混合类型、等长列 |
| `filter(Q > 2)` / `DT[Q > 2]` | `.filter(col("Q").gt(2.0))` | 仅保留 TRUE，逻辑 NA 丢弃 |
| `select(P, Q)` | `.select(["P", "Q"])` | 重排、检查列名、保留必要分组键 |
| `select(any_of(x))` | `.select_any(x)` | 忽略不存在的名称 |
| `mutate(Q2=Q*2)` | `.mutate([("Q2", col("Q")*2.0)])` | 新增列、顺序求值、修改列保留位置 |
| `DT[, :=(Q=Q+1,Q2=Q*2)]` | `.assign([("Q", col("Q")+1.0),("Q2",col("Q")*2.0)])` | 一次批量赋值的 RHS 读取原列 |
| `mutate(P=NULL)` | `.drop(["P"])` | 删除普通列；删除分组键前先 ungroup |
| `rename(Q_obs=Q)` | `.rename([("Q_obs","Q")])` | 新名在前，同时更新分组键元数据 |
| `mutate(...,.before=Q)` | `.mutate(...).relocate_before([新列],"Q")` | 按指定位置放列；也有 relocate_after |
| `group_by(site)` | `.group_by(["site"])` | 汇总结果按键升序，字符按 C 顺序 |
| `DT[,j,by=site]` | `.by(["site"]).summarise(...)` | 按键首次出现顺序输出 |
| `DT[,j,keyby=site]` | `.keyby(["site"]).summarise(...)` | 键升序，缺测键在前 |
| `summarise(...)` | `.summarise([("name",expr),...])` | 每组一行；dplyr 默认去掉最后一层分组 |
| `ungroup()` | `.ungroup()` | 移除分组元数据 |
| `arrange(site,desc(Q))` | `.arrange([asc("site"),desc("Q")])` | NA/NaN 稳定置后，升降序都一样 |
| `%>% f` | `.pipe(f)` | 传入任意 Rust 函数 |

分组 `mutate/filter/lag` 按组计算后回填原始行位置。
同一次 `mutate` 修改分组键时，后续表达式仍使用调用前的组；下一次调用采用新分组。
空输入和空列选择均保留正确的行数与列结构。

## 3. 表达式与缺测

| R | Rust |
|---|---|
| 列 `Q` | `col("Q")` |
| 数值/字符串常量 | `lit(value)`；算术右侧可直接写 `2.0` |
| `Q > x`, `Q != x` | `.gt(x)`, `.ne(x)`；另有 eq/ge/lt/le |
| `+ - * /`, `& \| !` | 同名运算符；`/` 使用浮点除法 |
| `is.na(Q)`, `is.nan(Q)` | `is_na(col("Q"))`, `is_nan(col("Q"))` |
| `sum(Q,na.rm=TRUE)` | `sum(col("Q"), true)` |
| `mean(Q)` | `mean(col("Q"), false)`；min/max 同理 |
| `n()` / `.N` | `n()` |
| `lag(Q,n=1)` / `shift(Q)` | `lag(col("Q"), 1)` |
| `lead(Q,n=1)` | `lead(col("Q"), 1)` |
| `lag(Q,n=2,default=0)` | `lag_default(col("Q"), 2, lit(0.0))` |
| `diff(Q)` | `diff(col("Q"), 1)`，长度会缩短 |
| `cumsum(Q)` | `cumsum(col("Q"))` |
| `paste(id,collapse=":")` | `paste(col("id"), ":")`，字符串/整数用途已验证 |

`None` 保存 R 的 `NA`，`Some(f64::NAN)` 保存 `NaN`。
`is_na` 同时识别二者，`is_nan` 只识别后者。它们参与比较时均产生逻辑 NA。
默认归约传播缺测；`na_rm=true` 同时排除 NA 和 NaN。
移除后没有有效值时，sum/mean/min/max 分别返回 `0/NaN/Inf/-Inf`。

`cumsum` 也按 R 规则传播缺测。例如 `[1,NaN,3,NA,5]` 的结果为
`[1,NaN,NaN,NA,NA]`。`lag_default` 只填位移新产生的空位，保留原有缺测。

## 4. 已知边界与迁移规则

- **summarise 中依赖前一个结果**：先汇总，再 mutate。直接依赖会返回错误，
  不会继续使用原列产生错误结果。例如 R 的
  `summarise(total=sum(Q,na.rm=TRUE), twice=total*2)` 对应：

  ```rust
  .summarise([("total", sum(col("Q"), true))])
  .ungroup()
  .mutate([("twice", col("total") * 2.0)])
  ```

- **数值类型**：统计归约和 cumsum 使用 Float64，计数使用 Polars 的整型。
  对照保证有效数值与缺测状态，允许机器整型宽度不同。
  整数加减乘的溢出警告/NA、R/vctrs 的全部类型转换、NaN 的二进制载荷不在本轮契约内。
- **data.table 优化器**：基础统计表达式采用本次 base R/dplyr 的规则。
  同组同时含 NA、NaN 时，data.table GForce 可能选择不同的缺测类型；本轮没有复刻其特例。
- **尚未对接**：join、across、完整 tidyselect/.SD、因子与 S3 属性、完整
  Date/POSIXct 与时区转换、lag(order_by)、data.table setorder/DT[order] 的全部规则。
  keyby 只保证输出次序，不建立 data.table 的物理索引。
- **文本与索引**：paste 的浮点/逻辑格式不保证与 R 完全相同；Rust 侧显式行号从 0 开始。
  rename 和表达式使用确切列名。内部保留的行数标记名称不能被用户表达式读取或覆盖。
- **对象行为**：管道返回新的查询对象，assign 对应 RHS 的数值求值规则；
  不复制 R data.table 多个变量共享同一对象时的引用副作用。

实际迁移碰到上面的功能时，应先加入原 R 的小型对照用例，再实现或明确改写。

## 5. 如何验证与 R 一致

```sh
cargo run --features r-compat --example r_pipeline
cargo test --features r-compat --all-targets
cargo clippy --features r-compat --all-targets -- -D warnings
```

`tests/r_semantics.rs` 对照 **40 个真实 R 案例**，逐项检查单元格、NA/NaN/Inf、
行列顺序、空表结构和分组元数据；另有错误与边界回归。
版本记录为 R 4.6.2、dplyr 1.2.1、data.table 1.18.6.1。

原 R 生成脚本和输出均随代码保存：

```sh
Rscript tests/fixtures/r_semantics/generate_oracle.R
cargo test --features r-compat --test r_semantics
```

洪水划分还有独立的原 R 对照：14 个案例、19 场事件。
其检测结果按数值容差比较，空结果和按唯一编号删低雨量场次是明确的行为修正。
这些验收不等于任意 R 文件可以自动、逐字翻译，也不保证浮点二进制逐位相同。

## 官方语义参考

- [dplyr mutate](https://dplyr.tidyverse.org/reference/mutate.html)
- [dplyr group_by](https://dplyr.tidyverse.org/reference/group_by.html)
- [dplyr summarise](https://dplyr.tidyverse.org/reference/summarise.html)
- [dplyr arrange](https://dplyr.tidyverse.org/reference/arrange.html)
- [data.table assignment](https://rdatatable.gitlab.io/data.table/reference/assign.html)
- [Polars 0.55.2](https://docs.rs/polars/0.55.2/polars/)
