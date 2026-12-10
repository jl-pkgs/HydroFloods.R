//! 洪水场次划分：通用表格操作与水文判据分别实现。
mod flood;
#[cfg(feature = "r-compat")]
pub mod r;
pub mod table;

pub use chrono::{DateTime, Duration, FixedOffset};
pub use flood::*;

#[cfg(feature = "r-compat")]
#[doc(hidden)]
pub use hydrofloods_macros::{dt_impl as __dt_impl, r_impl as __r_impl};

/// R 风格管道：裸名称引用列，`@name` 引用外部 Rust 值。
#[cfg(feature = "r-compat")]
#[macro_export]
macro_rules! r {
    ($($tokens:tt)*) => { $crate::__r_impl!($crate; $($tokens)*) };
}

/// data.table 风格的 i / j / by 分组汇总。
#[cfg(feature = "r-compat")]
#[macro_export]
macro_rules! dt {
    ($($tokens:tt)*) => { $crate::__dt_impl!($crate; $($tokens)*) };
}
