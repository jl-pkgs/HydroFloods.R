# R 数据操作与洪水场次划分 · Rust

## R → Rust 的迁移接口

通用 data.table / dplyr 接口已迁至独立库
[**dplyr.rs**](https://github.com/kongdd/dplyr.rs)，由该库维护列式后端、R 行为适配层和
语义对照测试。HydroFloods 的 `r-compat` 功能通过可选依赖重导出 `R!`、`dt!` 和
`data_table!`；详细语法与兼容范围见 [R_COMPAT.md](R_COMPAT.md) 的文档入口。

```rust
use hydrofloods::{data_table, R};

let d = data_table!(site = ["A", "A", "B"], Q = [1.0, 5.0, 9.0])?;
let result = R! {
    d
    |> filter(Q > 2)
    |> mutate(Q2 = Q * 2)
    |> group_by(site)
    |> summarise(Q_max = max(Q), Q_mean = mean(Q2))
}.collect()?;
```

宏内裸名称指列，外部变量用 `@q_min`，复杂外部表达式用 `@(config.q_min)`。
`max(Q)` 默认保留缺测；需要忽略时写 `max(Q, na_rm = true)`。
既有 `hydrofloods::r::Frame` 等显式调用继续可用，旧 `r!(...)` 宏入口统一改为 `R! { ... }`。
新的通用 R 迁移项目可以直接依赖独立库并使用 `use dplyr::*;`。

```sh
cargo run --features r-compat --example r_pipeline
cargo test --features r-compat --all-targets
```

该功能按需启用；只调用洪水划分核心时，可以使用下面的默认构建。

## 洪水划分核心

先用一个小的通用表格层表达筛选、分组、汇总，再实现
[`R/flood_divide.R`](../R/flood_divide.R) 的两轮洪水划分。

- `src/table.rs`：强类型行表 `Table<T>`，只依赖标准库，可独立复用。
- `src/flood.rs`：场次划分、事件统计、完整区间取数和雨量检查。
- `examples/divide.rs`：可运行示例，也演示将非洪水时段的观测设为 NA。

```sh
cd rust
cargo test --all-targets
cargo run --example divide
```

## 洪水核心使用的强类型行表

`Table<T>` 的每行是一个 Rust 结构体或元组，服务于已验收的洪水核心。
它与 R 常用函数使用相近的动词；通用列语义由上面的 `r::Frame` 提供。
调用方法即可衔接管道：

```rust
use hydrofloods::table::Table;

let rainy_sites = Table::from(vec![("A", 0.5), ("B", 2.0), ("A", 1.0)])
    .group_by(|r| r.0)
    .summarise(|site, rows| (site, rows.iter().map(|r| r.1).sum::<f64>()))
    .filter(|r| r.1 > 1.0)
    .select(|(site, _)| site);
assert_eq!(&*rainy_sites, &["A", "B"]);
```

| R 操作 | Rust 表达 | 语义 |
|---|---|---|
| `data.table(...)` | `Table::from(vec![...])` 或 `iter.collect::<Table<_>>()` | 建立强类型行表 |
| `filter(...)` / `DT[i]` | `.filter(\|row\| 条件)` | 保留原顺序，原地筛选 |
| `select(...)` / `transmute(...)` | `.select(\|row\| 新行)` | 选择字段或构造新的行类型 |
| `mutate(...)` / `:=` | `.mutate(\|row\| 修改字段)` | 修改已有字段 |
| `arrange(...)` | `.arrange(\|a,b\| 比较结果)` | 稳定排序 |
| `group_by(...)` / `by=` | `.group_by(\|row\| 键)` | 按键首次出现顺序分组 |
| `summarise(...)` | `.summarise(\|key,rows\| 汇总行)` | 每组一行 |
| `%>% f` | `.pipe(f)` | 把当前表传给任意函数 |
| `cumsum(gap > gap_max)` | `.group_by_adjacent(\|a,b\| 间隔超限)` | 按相邻记录切分 |

这是一层面向固定数据结构的行表接口。字段在编译期确定；新增字段用
`select` 构造新结构体。它没有动态列名、通用 join 或完整 data.table 兼容层。
`filter` 和 `mutate` 消费并复用当前表；操作观测数据时使用引用，不复制观测行。

## 洪水划分入口

```rust
use hydrofloods::{flood_divide, Config, Duration, Record, Time};

let t: Time = "2024-07-01T00:00:00+08:00".parse()?;
let data = vec![
    Record { time: t, q: 120.0, p: Some(8.0) },
    Record { time: t + Duration::hours(1), q: 20.0, p: Some(0.0) },
];
let result = flood_divide(&data, &Config::flood(15.0, 100.0))?;
```

`result.info_flood` 包含 `group, group_name, date_beg, date_end, days,
label_days, q_min, q_max, q_mean`。
`result.data` 的每行包含场次编号 `group`、原始行号 `index`、原记录引用 `record`。
其他原始数据列可按 `index` 同步取出；名称通过信息表中的场次编号关联。
筛除事件后保留原编号，不强行连续重排。

站点阈值直接传入 `Config`。配置文件读取和绘图由调用入口负责，算法不依赖本地硬盘路径。

| 配置入口 | 流量阈值 | 最大间隔 | 左右扩展 | 名称格式 |
|---|---|---|---|---|
| `Config::default()` | `2 / 10` | 5 天 | 各 5 天 | `%Y.%m` |
| `Config::flood(q_min, q_peak)` | 调用者指定 | 2 天 | 各 3 小时 | `%Y.%m.%d` |

两个入口分别对应原 R 中 `detect_flood_events` 和 `flood_divide` 的参数习惯。
所有时长使用 `Duration` 明示单位，支持不对称扩展，例如
`config.extend = [Duration::hours(3), Duration::hours(12)]`。

### 与 R 相同的划分过程

1. 选出 `Q > q_min` 的样本，按相邻选中样本的时间间隔分组。
2. 保留 `Q_max > q_peak` 的组，前后扩展时间窗。
3. 取回扩展窗覆盖的全部原始样本，按同一个 `gap_max` 再分组，不再筛峰。
4. 为最终场次截取完整起止区间；存在降水列且 `check_p=true` 时，删除累计雨量 `<=1` 的场次。

间隔恰好等于阈值仍是一场；第二轮还会合并不重叠但间隔不超过阈值的窗口。
历时是末时刻减首时刻，以天为单位，不是记录数。

为保持与原实现一致，第二轮统计基于扩展窗口并集中的样本；最终返回的数据
包含整个事件起止区间。因此，不相交窗口被第二轮合并时，`q_mean` 不一定等于
返回完整区间的均值。资料存在大缺口时，第二轮也可能形成一个没有洪峰的扩展片段。
测试保留了这两项原行为。

### 缺测和边界

- `q = f64::NAN` 对应 R 的 `NA`：不触发洪水核心，统计时忽略，窗口内仍保留该行。
- 全部 `p=None` 表示没有降水列；有列但全部缺测用 `Some(f64::NAN)`。
  部分行 `None` 或 `Some(NaN)` 均作为缺测忽略。全缺测的降水累计为 0，按原规则删除。
- `check_p=false` 关闭降水筛选。降水单位应与原 R 的累计阈值 1 保持一致。
- 空输入、没有超阈值样本、没有合格洪峰，都返回空表。
- 雨量不合格事件按唯一 `group` 删除，修正原代码按 `group_name` 删除造成的同名事件误删。
- 输入时间必须非递减，重复时间允许；乱序、无效配置或时间扩展越界返回错误。
  输入日期保留其固定时区偏移；名称格式使用 Chrono 的 strftime 语法。

## 验收与复现

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

`tests/r_parity.rs` 对照原 R 函数实际输出：14 个案例、19 场事件，逐项检查编号、名称、
起止、历时和流量统计（有限浮点数相对容差 `1e-12`）。参考源文件的 Git blob 为
`d6b61fb9fedd7c5f2c1e7f1c79d0a988d9f6df6b`。
另外测试表格操作、空结果、同名场次删除、雨量边界、原始行索引、时区和无效输入。

已有参考结果随代码保存，正常 `cargo test` 不需要 R。
修改原 R 判据后，可安装 `data.table, dplyr, lubridate` 并重新生成对照数据：

```sh
Rscript tests/fixtures/generate_oracle.R
cargo test --test r_parity
```
