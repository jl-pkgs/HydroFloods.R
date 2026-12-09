# Expected results come from the original R function, not another port.
# Run from rust/: Rscript tests/fixtures/generate_oracle.R
suppressPackageStartupMessages({
  library(data.table)
  library(dplyr)
  library(lubridate)
})
script <- sub("^--file=", "", grep("^--file=", commandArgs(), value = TRUE))
folder <- dirname(normalizePath(script))
source(file.path(folder, "../../../R/flood_divide.R"))
cases <- read.csv(file.path(folder, "cases.csv"))
numbers <- function(x) scan(text = x, sep = ";", what = double(), na.strings = "NA", quiet = TRUE)

expected <- lapply(seq_len(nrow(cases)), function(i) {
  config <- cases[i, ]
  result <- detect_flood_events(
    as.POSIXct(numbers(config$times), origin = "1970-01-01", tz = "UTC"), numbers(config$q),
    Q_min = config$q_min, Q_peak = config$q_peak, gap_max = config$gap_seconds / 86400,
    extend = dseconds(c(config$before_seconds, config$after_seconds)), format = "%Y.%m.%d"
  )
  as.data.table(result)[, .(
    case = config$case, group, group_name,
    date_beg = as.numeric(date_beg), date_end = as.numeric(date_end),
    days, label_days, q_min = Q_min, q_max = Q_max, q_mean = Q_mean
  )]
})
expected <- rbindlist(expected)
fwrite(expected, file.path(folder, "oracle.csv"), quote = FALSE, na = "NaN")
cat(sprintf("Original R oracle: %d cases, %d events\n", nrow(cases), nrow(expected)))
