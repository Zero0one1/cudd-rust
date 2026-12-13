//! Port of `src_c/cudd/testextra.c`: miscellaneous tests of CUDD (BDD, ADD,
//! ZDD, arbitrary precision, minterm counts, long double / EPD counts and
//! the timeout handler).
//!
//! `src_c/cudd/test_cudd.test.in` runs it as `testextra 2`;
//! `ctests/tests/golden.rs` does the same and compares with `extra.out`.
//!
//! Functions of packages not merged yet are marked `NOT PORTED YET` below.

#![forbid(unsafe_code)]

use std::cell::Cell;
use std::io::Write;
use std::rc::Rc;

use ::cudd::cudd::apa::{
    apa_add_in_place, apa_print_decimal, apa_print_exponential, apa_print_hex, apa_set_to_literal,
    new_apa_number, DdApaDigit,
};
use ::cudd::cudd::util::print_version;
use ::cudd::cudd::util_g1::LongDouble;
use ::cudd::util::cfmt::fmt_g6;
use ::cudd::*;

macro_rules! printf {
    ($($arg:tt)*) => {{
        let _ = write!(std::io::stdout(), $($arg)*);
    }};
}

/// Main program for testextra.
fn main() {
    let code = real_main();
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}

fn real_main() -> i32 {
    let argv: Vec<String> = std::env::args().collect();
    let mut verbosity = 0;
    if argv.len() == 2 {
        /* sscanf(argv[1], "%d%n", &verbosity, &nread) and nothing after. */
        match parse_int_all(&argv[1]) {
            Some(v) => verbosity = v,
            None => {
                eprintln!("Usage: {} [verbosity]", argv[0]);
                return -1;
            }
        }
    }
    if test_bdd(verbosity) != 0 {
        return -1;
    }
    if test_add(verbosity) != 0 {
        return -1;
    }
    if test_zdd(verbosity) != 0 {
        return -1;
    }
    if test_apa(verbosity) != 0 {
        return -1;
    }
    if test_count(verbosity) != 0 {
        return -1;
    }
    if test_ldbl(verbosity) != 0 {
        return -1;
    }
    if test_timeout(verbosity) != 0 {
        return -1;
    }
    0
}

/// `sscanf(s, "%d%n", ...)` succeeding with `s[nread] == '\0'`: leading
/// white space, optional sign, at least one digit, nothing after.
fn parse_int_all(s: &str) -> Option<i32> {
    let t = s.trim_start_matches([' ', '\t', '\n', '\x0b', '\x0c', '\r']);
    let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    /* %d overflow is undefined in C; saturate. */
    Some(t.parse::<i64>().map(|v| v.clamp(i32::MIN as i64, i32::MAX as i64) as i32).unwrap_or(
        if t.starts_with('-') { i32::MIN } else { i32::MAX },
    ))
}

/// Basic BDD test. Returns 0 if successful; -1 otherwise.
fn test_bdd(verbosity: i32) -> i32 {
    let mut dd = match DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0) {
        Some(dd) => dd,
        None => {
            if verbosity != 0 {
                printf!("initialization failed\n");
            }
            return -1;
        }
    };
    if verbosity != 0 {
        printf!("Started CUDD version ");
        print_version(&mut std::io::stdout());
    }
    let mut f = dd.read_one();
    dd.ref_(f);
    for i in (0..=3).rev() {
        let var = dd.bdd_ith_var(i).unwrap();
        let tmp = match dd.bdd_and(var.not(), f) {
            Some(t) => t,
            None => {
                if verbosity != 0 {
                    printf!("computation failed\n");
                }
                return -1;
            }
        };
        dd.ref_(tmp);
        dd.recursive_deref(f);
        f = tmp;
    }
    if verbosity != 0 {
        dd.bdd_print_cover(f, f);
    }
    dd.recursive_deref(f);
    let ret = dd.check_zero_ref();
    if ret != 0 && verbosity != 0 {
        printf!("{} unexpected non-zero references\n", ret);
    }
    dd.quit();
    0
}

/// Basic ADD test. Returns 0 if successful; -1 otherwise.
fn test_add(verbosity: i32) -> i32 {
    let mut manager = match DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0) {
        Some(dd) => dd,
        None => {
            if verbosity != 0 {
                printf!("initialization failed\n");
            }
            return -1;
        }
    };
    let pinf = manager.v(manager.read_plus_infinity());
    if verbosity != 0 {
        printf!("Plus infinity is {}\n", fmt_g6(pinf));
    }
    /* The C test does not check these results for NULL. */
    let mut f = manager.add_const(5.0).expect("Cudd_addConst");
    manager.ref_(f);
    for i in (0..=3).rev() {
        let var = manager.add_ith_var(i).expect("Cudd_addIthVar");
        manager.ref_(var);
        let tmp = manager.add_apply(DdAop::Times, var, f).expect("Cudd_addApply");
        manager.ref_(tmp);
        manager.recursive_deref(f);
        manager.recursive_deref(var);
        f = tmp;
    }
    if verbosity != 0 {
        manager.print_minterm(f);
        printf!("\n");
    }
    manager.recursive_deref(f);
    let bg = manager.read_background();
    if verbosity != 0 {
        printf!("background ({}) minterms : ", fmt_g6(manager.v(bg)));
        /* Cudd_ApaPrintMinterm(Cudd_ReadStdout(manager), ...): the manager's
        ** stdout is the process stdout. */
        manager.apa_print_minterm(&mut std::io::stdout(), bg, 0);
    }
    let ret = manager.check_zero_ref();
    if ret != 0 && verbosity != 0 {
        printf!("{} non-zero ADD reference counts after dereferencing\n", ret);
    }
    manager.quit();
    (ret != 0) as i32
}

/// Basic test of ZDDs. Returns 0 if successful; -1 otherwise.
fn test_zdd(verbosity: i32) -> i32 {
    let manager = match DdManager::init(0, 4, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0) {
        Some(dd) => dd,
        None => {
            if verbosity != 0 {
                printf!("initialization failed\n");
            }
            return -1;
        }
    };
    /* NOT PORTED YET (G4-zdd): Cudd_zddIntersect, Cudd_zddDiff,
    ** Cudd_zddPrintMinterm. The C body is:
    **   tmp = Cudd_ReadZddOne(manager,0); Cudd_Ref(tmp);
    **   for (i = 3; i >= 0; i--) {
    **     var = Cudd_zddIthVar(manager,i); Cudd_Ref(var);
    **     f = Cudd_zddIntersect(manager,var,tmp); Cudd_Ref(f);
    **     Cudd_RecursiveDerefZdd(manager,tmp);
    **     Cudd_RecursiveDerefZdd(manager,var);
    **     tmp = f;
    **   }
    **   f = Cudd_zddDiff(manager,Cudd_ReadZddOne(manager,0),tmp); Cudd_Ref(f);
    **   Cudd_RecursiveDerefZdd(manager,tmp);
    **   if (verbosity) { Cudd_zddPrintMinterm(manager,f); printf("\n"); }
    **   Cudd_RecursiveDerefZdd(manager,f);
    **   ret = Cudd_CheckZeroRef(manager);
    **   if (ret != 0 && verbosity) printf("%d unexpected non-zero references\n", ret);
    */
    if verbosity != 0 {
        let _ = std::io::stdout().flush();
        eprintln!("testextra: testZdd skipped: Cudd_zddIntersect, Cudd_zddDiff, Cudd_zddPrintMinterm not ported yet (G4-zdd)");
    }
    manager.quit();
    0
}

/// Basic test of arbitrary-precision arithmetic. Returns 0 if successful;
/// -1 otherwise.
fn test_apa(verbosity: i32) -> i32 {
    if verbosity != 0 {
        printf!("DD_APA_BITS = {}\n", std::mem::size_of::<DdApaDigit>() * 8);
    }
    let mut an = new_apa_number(3);
    apa_set_to_literal(3, &mut an, 0x0fa5 as DdApaDigit);
    /* Cudd_ApaAdd(3, an, an, an) */
    let a = an.clone();
    apa_add_in_place(3, &a, &mut an);
    if verbosity != 0 {
        apa_print_hex(&mut std::io::stdout(), 3, &an);
        printf!("\n");
    }
    let numbers: [DdApaDigit; 5] = [1283805, 1283815, 15983557, 1598354, 15999999];
    for &num in numbers.iter() {
        apa_set_to_literal(3, &mut an, num);
        if verbosity != 0 {
            apa_print_decimal(&mut std::io::stdout(), 3, &an);
            printf!(" -> ");
            apa_print_exponential(&mut std::io::stdout(), 3, &an, 6);
            printf!("\n");
        }
    }
    /* Cudd_FreeApaNumber(an): dropped. */
    0
}

/// Basic test of Cudd_CountMinterm(). Returns 0 if successful; -1
/// otherwise.
#[allow(unused_assignments)] /* the first Cudd_CheckZeroRef result is overwritten, as in C */
fn test_count(verbosity: i32) -> i32 {
    const N: i32 = 2044; /* number of variables */
    let mut ret = 0;

    let mut dd = match DdManager::init(N as u32, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0) {
        Some(dd) => dd,
        None => {
            if verbosity != 0 {
                printf!("initialization failed\n");
            }
            return -1;
        }
    };
    /* Build a cube with N/2 variables. */
    let mut h = dd.read_one();
    dd.ref_(h);
    let mut i = 0;
    while i < N {
        let var = dd.bdd_ith_var(N - i - 1).unwrap();
        let tmp = match dd.bdd_and(h, var) {
            Some(t) => t,
            None => {
                dd.quit();
                return -1;
            }
        };
        dd.ref_(tmp);
        dd.recursive_deref(h);
        h = tmp;
        i += 2;
    }
    if verbosity != 0 {
        printf!("h (dbl) ");
        dd.print_debug(Some(h), N, 1);
        printf!("h (apa) ");
        dd.print_summary(Some(h), N, 1);
    }
    dd.recursive_deref(h);
    if verbosity != 0 {
        let one = dd.read_one();
        printf!("one[{}] (dbl) ", N);
        dd.print_debug(Some(one), N, 1);
        printf!("one[{}] (apa) ", N);
        dd.print_summary(Some(one), N, 1);
        ret = dd.check_zero_ref();
        printf!("one[{}] (dbl) ", N + 1);
        dd.print_debug(Some(one), N + 1, 1);
        printf!("one[{}] (apa) ", N + 1);
        dd.print_summary(Some(one), N + 1, 1);
        ret = dd.check_zero_ref();
    }
    if verbosity != 0 && ret != 0 {
        printf!("{} non-zero references\n", ret);
    }
    dd.quit();
    0
}

/// C `printf("%Lg", x)` for an x87 `long double`, computed exactly from its
/// binary value (6 significant digits, round half to even as glibc).
fn fmt_lg6(x: LongDouble) -> String {
    const P: i32 = 6;
    let (sig, se) = x.to_x87_bits();
    let neg = se & 0x8000 != 0;
    let e = (se & 0x7fff) as i32;
    let sign = if neg { "-" } else { "" };
    if e == 0x7fff {
        return if sig << 1 == 0 { format!("{}inf", sign) } else { format!("{}nan", sign) };
    }
    if sig == 0 {
        return format!("{}0", sign);
    }
    /* value = sig * 2^k */
    let k = if e == 0 { 1 - 16383 - 63 } else { e - 16383 - 63 };
    /* Big integer in base 10^9, least significant limb first. */
    let mut n: Vec<u64> = vec![sig % 1_000_000_000, (sig / 1_000_000_000) % 1_000_000_000, sig / 1_000_000_000_000_000_000];
    let mul = |n: &mut Vec<u64>, m: u64| {
        let mut carry = 0u64;
        for d in n.iter_mut() {
            let v = *d * m + carry;
            *d = v % 1_000_000_000;
            carry = v / 1_000_000_000;
        }
        while carry > 0 {
            n.push(carry % 1_000_000_000);
            carry /= 1_000_000_000;
        }
    };
    /* value = N * 10^s */
    let s = if k >= 0 {
        for _ in 0..k {
            mul(&mut n, 2);
        }
        0
    } else {
        for _ in 0..(-k) {
            mul(&mut n, 5);
        }
        k
    };
    while n.len() > 1 && *n.last().unwrap() == 0 {
        n.pop();
    }
    let mut digits = format!("{}", n.last().unwrap());
    for d in n.iter().rev().skip(1) {
        digits.push_str(&format!("{:09}", d));
    }
    let mut dv: Vec<u8> = digits.bytes().map(|b| b - b'0').collect();
    let mut x10 = dv.len() as i32 - 1 + s; /* decimal exponent */
    /* Round to P significant digits, half to even. */
    if dv.len() > P as usize {
        let rest = &dv[P as usize..];
        let first = rest[0];
        let more = rest[1..].iter().any(|&d| d != 0);
        let up = first > 5 || (first == 5 && (more || dv[P as usize - 1] % 2 == 1));
        dv.truncate(P as usize);
        if up {
            let mut i = P as usize;
            loop {
                if i == 0 {
                    dv.insert(0, 1);
                    dv.truncate(P as usize);
                    x10 += 1;
                    break;
                }
                i -= 1;
                if dv[i] == 9 {
                    dv[i] = 0;
                } else {
                    dv[i] += 1;
                    break;
                }
            }
        }
    }
    while dv.len() > 1 && *dv.last().unwrap() == 0 {
        dv.pop();
    }
    let ds: String = dv.iter().map(|d| (b'0' + d) as char).collect();
    if x10 < -4 || x10 >= P {
        let mant = if ds.len() > 1 { format!("{}.{}", &ds[..1], &ds[1..]) } else { ds };
        format!("{}{}e{}{:02}", sign, mant, if x10 < 0 { '-' } else { '+' }, x10.abs())
    } else if x10 >= 0 {
        let ip = (x10 + 1) as usize;
        if ds.len() > ip {
            format!("{}{}.{}", sign, &ds[..ip], &ds[ip..])
        } else {
            format!("{}{}{}", sign, ds, "0".repeat(ip - ds.len()))
        }
    } else {
        format!("{}0.{}{}", sign, "0".repeat((-x10 - 1) as usize), ds)
    }
}

/// Basic test of long double and EPD minterm computation. Returns 0 if
/// successful; -1 otherwise.
fn test_ldbl(verbosity: i32) -> i32 {
    const N: i32 = 12; /* half the number of variables */

    let mut dd = match DdManager::init((2 * N) as u32, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0) {
        Some(dd) => dd,
        None => {
            if verbosity != 0 {
                printf!("initialization failed\n");
            }
            return -1;
        }
    };
    let mut f = dd.read_one();
    let mut g = f;
    dd.ref_(f);
    dd.ref_(g);
    for i in 0..N {
        let var1 = dd.bdd_ith_var(i).unwrap();
        let var2 = dd.bdd_ith_var(i + N).unwrap();
        let clause = match dd.bdd_or(var1, var2) {
            Some(c) => c,
            None => {
                dd.quit();
                return -1;
            }
        };
        dd.ref_(clause);
        let tmp = match dd.bdd_and(f, clause) {
            Some(t) => t,
            None => {
                dd.quit();
                return -1;
            }
        };
        dd.ref_(tmp);
        dd.recursive_deref(clause);
        dd.recursive_deref(f);
        f = tmp;
        let clause = match dd.bdd_or(var1.not(), var2.not()) {
            Some(c) => c,
            None => {
                dd.quit();
                return -1;
            }
        };
        dd.ref_(clause);
        let tmp = match dd.bdd_and(g, clause) {
            Some(t) => t,
            None => {
                dd.quit();
                return -1;
            }
        };
        dd.ref_(tmp);
        dd.recursive_deref(clause);
        dd.recursive_deref(g);
        g = tmp;
    }
    if verbosity != 0 {
        printf!("f");
        dd.print_summary(Some(f), 2 * N, 0);
    }
    let cnt = dd.ldbl_count_minterm(f, 2 * N);
    if verbosity != 0 {
        printf!("f has {} minterms\n", fmt_lg6(cnt));
    }
    if verbosity != 0 {
        printf!("EPD count for f = ");
        let ret = dd.epd_print_minterm(f, 2 * N);
        printf!("\n");
        if ret == 0 {
            printf!("problem with EPD\n");
        }
    }
    dd.recursive_deref(f);
    if verbosity != 0 {
        printf!("g");
        dd.print_summary(Some(g), 2 * N, 0);
    }
    let cnt = dd.ldbl_count_minterm(g, 2 * N);
    if verbosity != 0 {
        printf!("g has {} minterms\n", fmt_lg6(cnt));
    }
    if verbosity != 0 {
        printf!("EPD count for g = ");
        let ret = dd.epd_print_minterm(g, 2 * N);
        printf!("\n");
        if ret == 0 {
            printf!("problem with EPD\n");
        }
    }
    dd.recursive_deref(g);
    let ret = dd.check_zero_ref();
    if verbosity != 0 && ret != 0 {
        printf!("{} non-zero references\n", ret);
    }
    dd.quit();
    0
}

/// Basic test of timeout handler.
///
/// Sets a short timeout and then tries to build a function with a large
/// BDD. Strives to avoid leaking nodes. Returns 0 if successful; -1
/// otherwise.
///
/// C's handler `longjmp`s out of the CUDD call back to a `setjmp` in this
/// function. Here the handler records the jump in `timeout_env`, the CUDD
/// call returns NULL, and the code checks the flag right after every CUDD
/// call of the protected region, continuing at the `setjmp` branch. The
/// observable state is the same: `f` and `clause` hold what they held when
/// the interrupted call started.
fn test_timeout(verbosity: i32) -> i32 {
    const N: i32 = 20; /* half the number of variables in f */
    let timeout: u64 = 100; /* in milliseconds */

    let mut dd = match DdManager::init(0, 0, CUDD_UNIQUE_SLOTS, CUDD_CACHE_SLOTS, 0) {
        Some(dd) => dd,
        None => {
            if verbosity != 0 {
                printf!("initialization failed\n");
            }
            return -1;
        }
    };

    /* Set up timeout handling. */
    let timeout_env = Rc::new(Cell::new(false)); /* jmp_buf: set when longjmp'ed */
    let mut clause: Option<DdNode> = None;
    let env = timeout_env.clone();
    dd.register_timeout_handler(Some(Box::new(move |dd: &mut DdManager| timeout_handler(dd, &env))));
    dd.set_time_limit(timeout);

    /* Try to build function. This is expected to run out of time. */
    let mut f = dd.read_one();
    dd.ref_(f);
    'protected: {
        for i in 0..N {
            let var1 = dd.bdd_ith_var(i);
            if timeout_env.get() {
                break 'protected;
            }
            let var1 = match var1 {
                Some(v) => v,
                None => {
                    if verbosity != 0 {
                        printf!("computation failed\n");
                        return -1;
                    }
                    DdNode::default() /* C goes on with NULL */
                }
            };
            let var2 = dd.bdd_ith_var(i + N);
            if timeout_env.get() {
                break 'protected;
            }
            let var2 = match var2 {
                Some(v) => v,
                None => {
                    if verbosity != 0 {
                        printf!("computation failed\n");
                        return -1;
                    }
                    DdNode::default() /* C goes on with NULL */
                }
            };
            let c = dd.bdd_or(var1, var2);
            if timeout_env.get() {
                break 'protected;
            }
            clause = c;
            let c = match c {
                Some(c) => c,
                None => {
                    if verbosity != 0 {
                        printf!("computation failed\n");
                    }
                    return -1;
                }
            };
            dd.ref_(c);
            let tmp = dd.bdd_and(f, c);
            if timeout_env.get() {
                break 'protected;
            }
            let tmp = match tmp {
                Some(t) => t,
                None => {
                    if verbosity != 0 {
                        printf!("computation failed\n");
                    }
                    return -1;
                }
            };
            dd.ref_(tmp);
            dd.recursive_deref(c);
            clause = None;
            dd.recursive_deref(f);
            f = tmp;
        }
        if verbosity > 1 {
            dd.bdd_print_cover(f, f);
        }
    }
    if timeout_env.get() {
        /* setjmp(timeoutEnv) > 0 */
        if verbosity != 0 {
            printf!("caught timeout\n");
        }
        /* The nodes of clause may be leaked if the timeout was
        ** detected while conjoining the clause to f. We set
        ** clause to NULL when it's not in use to be able to
        ** detect this case.
        */
        if let Some(c) = clause {
            dd.recursive_deref(c);
        }
    }

    /* finally: */
    if verbosity != 0 {
        printf!("so far");
        dd.print_summary(Some(f), 2 * N, 0);
    }
    let mut count = 0;
    let mut i = 0;
    while i < N - 1 {
        let var1 = match dd.bdd_ith_var(i) {
            Some(v) => v,
            None => {
                printf!("computation failed\n");
                return -1;
            }
        };
        let var2 = match dd.bdd_ith_var(i + 1) {
            Some(v) => v,
            None => {
                printf!("computation failed\n");
                return -1;
            }
        };
        let c = match dd.bdd_or(var1, var2) {
            Some(c) => c,
            None => {
                printf!("computation failed\n");
                return -1;
            }
        };
        dd.ref_(c);
        if dd.bdd_leq(f, c) != 0 {
            count += 1;
        }
        dd.recursive_deref(c);
        i += 2;
    }
    if verbosity != 0 {
        printf!("f implies {} clauses\n", count);
    }
    dd.recursive_deref(f);
    let ret = dd.check_zero_ref();
    if verbosity != 0 {
        let _ = dd.print_info(&mut std::io::stdout());
        if ret != 0 {
            printf!("{} non-zero references\n", ret);
        }
    }
    dd.quit();
    0
}

/// Timeout handler.
fn timeout_handler(dd: &mut DdManager, timeout_env: &Rc<Cell<bool>>) {
    /* Reset manager. */
    dd.clear_error_code();
    dd.unset_time_limit();
    dd.register_timeout_handler(None);

    /* longjmp(*timeoutEnv, 1) */
    timeout_env.set(true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lg_format() {
        let pow2 = |k: i32| LongDouble::pow2(k);
        assert_eq!(fmt_lg6(pow2(0)), "1");
        assert_eq!(fmt_lg6(pow2(10)), "1024");
        assert_eq!(fmt_lg6(pow2(20)), "1.04858e+06");
        assert_eq!(fmt_lg6(pow2(-1)), "0.5");
        assert_eq!(fmt_lg6(pow2(-20)), "9.53674e-07");
        assert_eq!(fmt_lg6(pow2(16383)), "5.94866e+4931");
        assert_eq!(fmt_lg6(pow2(3).add(pow2(0)).mul_pow2(-4)), "0.5625");
        /* 1000000.5 -> 1e+06; 999999.5 -> 1e+06 (rounding carry). */
        let v = pow2(19).add(pow2(18)).add(pow2(17)).add(pow2(16)).add(pow2(14)).add(pow2(9)).add(pow2(6)).add(pow2(-1));
        assert_eq!(fmt_lg6(v), "1e+06");
        assert_eq!(fmt_lg6(LongDouble::HUGE_VALL), "inf");
    }
}
