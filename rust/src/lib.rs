//! 洪水场次划分：通用表格操作与水文判据分别实现。
mod flood;
#[cfg(feature = "r-compat")]
pub mod r;
pub mod table;

pub use chrono::{DateTime, Duration, FixedOffset};
pub use flood::*;
