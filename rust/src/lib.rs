//! 洪水场次划分：水文核心与独立 dplyr 数据操作库。
mod flood;
pub mod table;

pub use chrono::{DateTime, Duration, FixedOffset};
pub use flood::*;

/// 兼容已有 `hydrofloods::r::Frame` 和表达式函数调用。
#[cfg(feature = "r-compat")]
pub use dplyr as r;
#[cfg(feature = "r-compat")]
pub use dplyr::{data_table, dt, R};
