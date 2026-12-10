# data.table / dplyr → Rust

通用列式接口、`R! { ... }` / `dt!` 宏、语义说明和 R 对照测试已迁至独立仓库
[**kongdd/dplyr.rs**](https://github.com/kongdd/dplyr.rs)。后续接口开发与兼容范围以该仓库文档为准。

HydroFloods 通过可选的 `dplyr` Git 依赖使用同一份实现：

- 启用 `r-compat` 后，可从 `hydrofloods` 导入 `data_table!`、`R!`、`dt!`。
- 既有 `hydrofloods::r::Frame`、`hydrofloods::r::col` 等显式调用继续可用。
- 旧宏 `r!(...)` 改写为 `R! { ... }`；列名、表达式和管道内容保持原写法。
- 直接迁移其他 R 项目时，使用独立库的 `use dplyr::*;` 入口。

可运行例子在 [`examples/r_pipeline.rs`](examples/r_pipeline.rs)：

```sh
cargo run --features r-compat --example r_pipeline
cargo test --features r-compat --test r_dependency
```

本仓库保留洪水判据、强类型行表及 14 个原 R 水文对照案例；通用数据操作的金样和宏解析测试
由独立 `dplyr.rs` 仓库维护。
