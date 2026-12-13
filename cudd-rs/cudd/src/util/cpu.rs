//! Port of `util/cpu_time.c`, `util/cpu_stats.c` and `util/datalimit.c`.
//!
//! The C code calls `times`, `getrusage`, `getrlimit` and `gethostname`.
//! Those need `libc` (and `unsafe`), so this port reads the same kernel
//! counters from `/proc` (Linux). Where `/proc` is not available the values
//! fall back to a monotonic clock (CPU time) or to the C defaults (data limit).

use std::io::{self, Write};
use std::sync::OnceLock;
use std::time::Instant;

/// Linux reports `/proc/<pid>/stat` times in `USER_HZ` ticks, which is the
/// value of `sysconf(_SC_CLK_TCK)` (100 on every Linux ABI).
const CLK_TCK: f64 = 100.0;

/// Default value returned if the data limit is not available
/// (`RLIMIT_DATA_DEFAULT`, 256MB).
pub const RLIMIT_DATA_DEFAULT: usize = 268_435_456;

/// Fields of `/proc/self/stat` after the command name, starting with field 3
/// (`state`). Field `k` (1-based, as in proc(5)) is at index `k - 3`.
fn proc_self_stat() -> Option<Vec<u64>> {
    let s = std::fs::read_to_string("/proc/self/stat").ok()?;
    let rest = &s[s.rfind(')')? + 1..];
    Some(
        rest.split_whitespace()
            .skip(1) // state (a letter)
            .map(|f| f.parse::<i64>().unwrap_or(0) as u64)
            .collect(),
    )
}

/// Value of field `k` (proc(5) numbering, `k >= 4`) of `/proc/self/stat`.
fn stat_field(fields: &[u64], k: usize) -> u64 {
    fields.get(k - 4).copied().unwrap_or(0)
}

/// Milliseconds since the first call, used when `/proc` is unavailable.
fn fallback_millis() -> i64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as i64
}

/// Returns the elapsed processor time (user + system) in milliseconds since
/// some constant reference.
///
/// C origin: `util_cpu_time` (same name).
pub fn util_cpu_time() -> i64 {
    match proc_self_stat() {
        // utime is field 14, stime field 15.
        Some(f) => ((stat_field(&f, 14) + stat_field(&f, 15)) as f64 * (1000.0 / CLK_TCK)) as i64,
        None => fallback_millis(),
    }
}

/// Returns the elapsed processor time in milliseconds since some constant
/// reference, including waited-for terminated children (C: `tms_utime +
/// tms_cutime`).
///
/// C origin: `util_cpu_ctime` (same name).
pub fn util_cpu_ctime() -> i64 {
    match proc_self_stat() {
        // utime is field 14, cutime field 16.
        Some(f) => ((stat_field(&f, 14) + stat_field(&f, 16)) as f64 * (1000.0 / CLK_TCK)) as i64,
        None => fallback_millis(),
    }
}

/// Soft and hard `RLIMIT_DATA` from `/proc/self/limits` (`None` = unlimited).
fn data_limits() -> Option<(Option<u64>, Option<u64>)> {
    let s = std::fs::read_to_string("/proc/self/limits").ok()?;
    let line = s.lines().find(|l| l.starts_with("Max data size"))?;
    let mut it = line["Max data size".len()..].split_whitespace();
    let parse = |t: Option<&str>| -> Option<Option<u64>> {
        let t = t?;
        if t == "unlimited" {
            Some(None)
        } else {
            t.parse::<u64>().ok().map(Some)
        }
    };
    let soft = parse(it.next())?;
    let hard = parse(it.next())?;
    Some((soft, hard))
}

/// Gets the soft datasize limit.
#[doc(alias = "getSoftDataLimit")]
pub fn get_soft_data_limit() -> usize {
    match data_limits() {
        Some((Some(soft), _)) => soft as usize,
        _ => RLIMIT_DATA_DEFAULT,
    }
}

/// Reads a `key: value kB`-style entry of `/proc/self/status`.
fn status_value(status: &str, key: &str) -> i64 {
    status
        .lines()
        .find(|l| l.starts_with(key) && l[key.len()..].starts_with(':'))
        .and_then(|l| l[key.len() + 1..].split_whitespace().next())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

/// Prints CPU statistics (Linux branch of the C code: `getrusage` and
/// `getrlimit` are available, `BSD` is not defined).
///
/// Counters that Linux does not maintain (`ru_ixrss`, `ru_idrss`, `ru_isrss`,
/// `ru_nswap`) are 0, as `getrusage` reports them on Linux.
///
/// C origin: `util_print_cpu_stats` (same name).
pub fn util_print_cpu_stats(fp: &mut dyn Write) -> io::Result<()> {
    let hostname = std::fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|h| h.trim_end().to_string())
        .unwrap_or_default();
    let (soft, hard) = data_limits().unwrap_or((None, None));
    let vm_limit = hard.map(|h| (h as f64 / 1024.0 + 0.5) as i64).unwrap_or(0);
    let vm_soft_limit = soft.map(|s| (s as f64 / 1024.0 + 0.5) as i64).unwrap_or(0);

    let f = proc_self_stat().unwrap_or_default();
    let user = stat_field(&f, 14) as f64 / CLK_TCK;
    let system = stat_field(&f, 15) as f64 / CLK_TCK;
    let minflt = stat_field(&f, 10) as i64;
    let majflt = stat_field(&f, 12) as i64;
    let mut scale = (user + system) * 100.0;
    if scale == 0.0 {
        scale = 0.001;
    }
    let ixrss = 0.0_f64;
    let idrss_isrss = 0.0_f64;
    let text = (ixrss / scale + 0.5) as i32 as i64;
    let data = (idrss_isrss / scale + 0.5) as i32 as i64;

    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let maxrss = status_value(&status, "VmHWM");
    let nvcsw = status_value(&status, "voluntary_ctxt_switches");
    let nivcsw = status_value(&status, "nonvoluntary_ctxt_switches");
    let io_stats = std::fs::read_to_string("/proc/self/io").unwrap_or_default();
    let inblock = status_value(&io_stats, "read_bytes") >> 9;
    let oublock = status_value(&io_stats, "write_bytes") >> 9;
    let nswap = 0_i64;

    writeln!(fp, "Runtime Statistics")?;
    writeln!(fp, "------------------")?;
    writeln!(fp, "Machine name: {}", hostname)?;
    writeln!(fp, "User time   {:6.1} seconds", user)?;
    writeln!(fp, "System time {:6.1} seconds\n", system)?;
    writeln!(fp, "Average resident text size       = {:5}K", text)?;
    writeln!(fp, "Average resident data+stack size = {:5}K", data)?;
    writeln!(fp, "Maximum resident size            = {:5}K\n", maxrss)?;
    write!(fp, "Virtual memory limit             = ")?;
    match soft {
        None => write!(fp, "unlimited")?,
        Some(_) => write!(fp, "{:5}K", vm_soft_limit)?,
    }
    match hard {
        None => writeln!(fp, " (unlimited)")?,
        Some(_) => write!(fp, " ({}K)\n\n", vm_limit)?,
    }
    writeln!(fp, "Major page faults = {}", majflt)?;
    writeln!(fp, "Minor page faults = {}", minflt)?;
    writeln!(fp, "Swaps = {}", nswap)?;
    writeln!(fp, "Input blocks = {}", inblock)?;
    writeln!(fp, "Output blocks = {}", oublock)?;
    writeln!(fp, "Context switch (voluntary) = {}", nvcsw)?;
    writeln!(fp, "Context switch (involuntary) = {}", nivcsw)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_time_is_monotone() {
        let a = util_cpu_time();
        let mut x = 0u64;
        for i in 0..2_000_000u64 {
            x = x.wrapping_mul(31).wrapping_add(i);
        }
        assert!(x != 1);
        let b = util_cpu_time();
        assert!(b >= a && a >= 0);
        assert!(util_cpu_ctime() >= 0);
        assert!(get_soft_data_limit() > 0);
        let mut out = Vec::new();
        util_print_cpu_stats(&mut out).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.starts_with("Runtime Statistics\n------------------\nMachine name: "));
        assert!(s.contains("Context switch (involuntary) = "));
    }
}
