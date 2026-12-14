//! Port of `src_c/cudd/testcudd.c`: sanity check tests for some CUDD
//! functions.
//!
//! testcudd reads a matrix with real coefficients and transforms it into an
//! ADD. It then performs various operations on the ADD and on the BDD
//! corresponding to the ADD pattern. Finally, testcudd tests functions
//! related to Walsh matrices and matrix multiplication.
//!
//! Same command-line options, calls and printing as the C program (C's
//! `printf` and the manager's `stdout` both go to the process stdout, as in
//! C). `src_c/cudd/test_cudd.test.in` runs it as `testcudd -p 2 r7x8.1.mat`;
//! `ctests/tests/golden.rs` does the same and compares with `r7x8.1.out`.

#![forbid(unsafe_code)]

use std::io::{BufRead, BufReader, Write};

use ::cudd::cudd::read::CFile;
use ::cudd::util::cfmt::fmt_g6;
use ::cudd::util::{util_cpu_time, util_print_cpu_stats, util_print_time};
use ::cudd::*;

const TESTCUDD_VERSION: &str = "TestCudd Version #1.0, Release date 3/17/01";

/// Names of functions to be dumped.
const ONAMES: [&str; 2] = ["C", "M"];

macro_rules! printf {
    ($($arg:tt)*) => {{
        let _ = write!(std::io::stdout(), $($arg)*);
    }};
}

fn main() {
    let code = real_main();
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}

/// C `atoi` as glibc implements it, `(int) strtol(s, NULL, 10)`: optional
/// white space, optional sign, digits; 0 if none. `strtol` saturates at the
/// `long` range, then the value is truncated to `int`.
fn atoi(s: &str) -> i32 {
    let s = s.trim_start_matches([' ', '\t', '\n', '\x0b', '\x0c', '\r']);
    let (neg, rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    /* Accumulate the magnitude as a negative number so that LONG_MIN fits. */
    let mut v: i64 = 0;
    let mut overflow = false;
    for b in rest.bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        match v.checked_mul(10).and_then(|x| x.checked_sub((b - b'0') as i64)) {
            Some(x) => v = x,
            None => overflow = true,
        }
    }
    let l: i64 = if overflow {
        if neg { i64::MIN } else { i64::MAX }
    } else if neg {
        v
    } else {
        v.checked_neg().unwrap_or(i64::MAX)
    };
    l as i32
}

/// Main function for testcudd.
fn real_main() -> i32 {
    let argv: Vec<String> = std::env::args().collect();
    let argc = argv.len();
    let mut file: String = String::new(); /* input file name */
    let mut dfile: Option<String> = None; /* file for DD dump */
    let mut lap_time: u64 = 0;

    let start_time = util_cpu_time() as u64;

    let mut approach = CUDD_REORDER_NONE as i32;
    let mut autodyn = 0;
    let mut pr = 0;
    let mut harwell = 0;
    let mut multiple = 0;
    let mut profile = 0;
    let mut keepperm = 0;
    let mut cmu = 0;
    let mut nn: i32 = 4;
    let mut nvars: u32 = 4;
    let mut cache_size: u32 = 2048;
    let mut max_memory: u32 = 0;
    let mut nslots: u32 = CUDD_UNIQUE_SLOTS;
    let mut clearcache = 0;
    let mut groupcheck = CUDD_GROUP_CHECK7 as i32;
    let mut blif_or_dot = 0; /* dot format */

    /* Parse command line. */
    let mut optidx = 1;
    while optidx < argc {
        let a = argv[optidx].as_bytes();
        if a.first() == Some(&b'-') {
            match a.get(1).copied().unwrap_or(0) {
                b'C' => cmu = 1,
                b'D' => autodyn = 1,
                b'H' => harwell = 1,
                b'M' => { /* NOOP: retained for backward compatibility. */ }
                b'P' => profile = 1,
                b'S' => {
                    optidx += 1;
                    if optidx == argc {
                        usage(&argv[0]);
                    }
                    nslots = atoi(&argv[optidx]) as u32;
                }
                b'X' => {
                    optidx += 1;
                    if optidx == argc {
                        usage(&argv[0]);
                    }
                    max_memory = atoi(&argv[optidx]) as u32;
                }
                b'a' => {
                    optidx += 1;
                    if optidx == argc {
                        usage(&argv[0]);
                    }
                    approach = atoi(&argv[optidx]);
                }
                b'b' => blif_or_dot = 1, /* blif format */
                b'c' => clearcache = 1,
                b'd' => {
                    optidx += 1;
                    if optidx == argc {
                        usage(&argv[0]);
                    }
                    dfile = Some(argv[optidx].clone());
                }
                b'g' => {
                    optidx += 1;
                    if optidx == argc {
                        usage(&argv[0]);
                    }
                    groupcheck = atoi(&argv[optidx]);
                }
                b'k' => keepperm = 1,
                b'm' => multiple = 1,
                b'n' => {
                    optidx += 1;
                    if optidx == argc {
                        usage(&argv[0]);
                    }
                    nn = atoi(&argv[optidx]);
                }
                b'p' => {
                    optidx += 1;
                    if optidx == argc {
                        usage(&argv[0]);
                    }
                    pr = atoi(&argv[optidx]);
                }
                b'v' => {
                    optidx += 1;
                    if optidx == argc {
                        usage(&argv[0]);
                    }
                    nvars = atoi(&argv[optidx]) as u32;
                }
                b'x' => {
                    optidx += 1;
                    if optidx == argc {
                        usage(&argv[0]);
                    }
                    cache_size = atoi(&argv[optidx]) as u32;
                }
                _ => usage(&argv[0]), /* 'h' and anything else */
            }
        } else if argc - optidx == 1 {
            file = argv[optidx].clone();
        } else {
            usage(&argv[0]);
        }
        optidx += 1;
    }

    if !(0..=17).contains(&approach) {
        eprintln!("Invalid approach: {} ", approach);
        usage(&argv[0]);
    }
    let approach_t = CuddReorderingType::from_i32(approach).expect("approach in 0..=17");
    /* C casts the int without a check. CUDD only distinguishes CUDD_NO_CHECK,
    ** CUDD_GROUP_CHECK5 and CUDD_GROUP_CHECK7 (cuddGroup.c, cuddZddGroup.c);
    ** every other value takes the "Unknown group ckecking method" path. A value
    ** outside the enum has no Rust counterpart, so it is mapped to
    ** CUDD_GROUP_CHECK, which behaves the same; only Cudd_PrintInfo's
    ** "Group checking criterion" line (after "modifiable") shows 1 instead
    ** of the raw value. */
    let groupcheck_t = match groupcheck {
        0 => CUDD_NO_CHECK,
        2 => CUDD_GROUP_CHECK2,
        3 => CUDD_GROUP_CHECK3,
        4 => CUDD_GROUP_CHECK4,
        5 => CUDD_GROUP_CHECK5,
        6 => CUDD_GROUP_CHECK6,
        7 => CUDD_GROUP_CHECK7,
        8 => CUDD_GROUP_CHECK8,
        9 => CUDD_GROUP_CHECK9,
        _ => CUDD_GROUP_CHECK,
    };

    if pr > 0 {
        printf!("# {}\n", TESTCUDD_VERSION);
        /* Echo command line and arguments. */
        printf!("#");
        for a in &argv {
            printf!(" {}", a);
        }
        printf!("\n");
        let _ = std::io::stdout().flush();
    }

    /* Initialize manager and provide easy reference to terminals. */
    let mut dd = match DdManager::init(nvars, 0, nslots, cache_size, max_memory as usize) {
        Some(dd) => dd,
        None => return 2, /* C would crash dereferencing NULL */
    };
    let dd = &mut dd;
    let one = dd.read_one();
    dd.set_groupcheck(groupcheck_t);
    if autodyn != 0 {
        dd.autodyn_enable(CUDD_REORDER_SAME);
    }

    /* Open input file. */
    let mut input = open_file_read(&file);
    let mut fp = CFile::new(&mut *input);

    /* Open dump file if requested */
    let mut dfp: Option<Box<dyn Write>> = dfile.as_ref().map(|f| open_file_write(f));

    loop {
        /* We want to start anew for every matrix. */
        let (mut maxnx, mut maxny) = (0, 0);
        let (mut nx, mut ny) = (maxnx, maxny);
        let (mut m, mut n) = (0, 0);
        let mut mm = DdNode::default();
        let (mut x, mut y, mut xn, mut yn_) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        if pr > 0 {
            lap_time = util_cpu_time() as u64;
        }
        let ok = if harwell != 0 {
            if pr > 0 {
                printf!(":name: ");
            }
            dd.add_harwell(
                &mut fp, &mut mm, &mut x, &mut y, &mut xn, &mut yn_, &mut nx, &mut ny, &mut m, &mut n, 0,
                2, 1, 2, pr,
            )
        } else {
            let ok = dd.add_read(
                &mut fp, &mut mm, &mut x, &mut y, &mut xn, &mut yn_, &mut nx, &mut ny, &mut m, &mut n, 0,
                2, 1, 2,
            );
            if pr > 0 {
                printf!(":name: {}: {} rows {} columns\n", file, m, n);
            }
            ok
        };
        if ok == 0 {
            let _ = std::io::stdout().flush();
            eprintln!("Error reading matrix");
            return 1;
        }

        if nx > maxnx {
            maxnx = nx;
        }
        if ny > maxny {
            maxny = ny;
        }

        /* Build cube of negated y's. */
        let mut ycube = dd.read_one();
        dd.ref_(ycube);
        for i in (0..maxny as usize).rev() {
            let v = dd.read_vars(dd.node_read_index(y[i]) as i32).unwrap();
            let tmpp = match dd.bdd_and(v.not(), ycube) {
                Some(t) => t,
                None => return 2,
            };
            dd.ref_(tmpp);
            dd.recursive_deref(ycube);
            ycube = tmpp;
        }
        /* Initialize vectors of BDD variables used by priority func. */
        let xvars: Vec<DdNode> =
            (0..nx as usize).map(|i| dd.read_vars(dd.node_read_index(x[i]) as i32).unwrap()).collect();
        let yvars: Vec<DdNode> =
            (0..ny as usize).map(|i| dd.read_vars(dd.node_read_index(y[i]) as i32).unwrap()).collect();

        /* Clean up */
        for i in 0..maxnx as usize {
            dd.recursive_deref(x[i]);
            dd.recursive_deref(xn[i]);
        }
        drop(x);
        drop(xn);
        for i in 0..maxny as usize {
            dd.recursive_deref(y[i]);
            dd.recursive_deref(yn_[i]);
        }
        drop(y);
        drop(yn_);

        if pr > 0 {
            printf!(":1: M");
            dd.print_debug(Some(mm), nx + ny, pr);
        }

        if pr > 0 {
            printf!(
                ":2: time to read the matrix = {}\n",
                util_print_time((util_cpu_time() as u64).wrapping_sub(lap_time))
            );
        }

        let c = match dd.add_bdd_pattern(mm) {
            Some(c) => c,
            None => return 2,
        };
        dd.ref_(c);
        if pr > 0 {
            printf!(":3: C");
            dd.print_debug(Some(c), nx + ny, pr);
        }

        /* Test iterators. */
        let retval = test_iterators(dd, mm, c, pr);
        if retval == 0 {
            return 2;
        }

        if profile != 0 && pr > 0 {
            dd.cudd_cache_profile(&mut std::io::stdout());
        }

        /* Test XOR */
        let retval = test_xor(dd, c, pr, nx + ny);
        if retval == 0 {
            return 2;
        }

        /* Test Hamming distance functions. */
        let retval = test_hamming(dd, c, pr);
        if retval == 0 {
            return 2;
        }

        /* Test selection functions. */
        let cp = match dd.c_projection(c, ycube) {
            Some(cp) => cp,
            None => return 2,
        };
        dd.ref_(cp);
        if pr > 0 {
            printf!("ycube");
            dd.print_debug(Some(ycube), nx + ny, pr);
        }
        if pr > 0 {
            printf!("CP");
            dd.print_debug(Some(cp), nx + ny, pr);
        }

        if nx == ny {
            let cpr = match dd.priority_select(c, &xvars, &yvars, None, None, ny, Some(DdManager::xgty)) {
                Some(r) => r,
                None => return 2,
            };
            dd.ref_(cpr);
            if pr > 0 {
                printf!(":4: CPr");
                dd.print_debug(Some(cpr), nx + ny, pr);
            }
            if cp != cpr {
                printf!("CP != CPr!\n");
            }
            dd.recursive_deref(cpr);
        }

        /* Test inequality generator. */
        {
            let nmin = std::cmp::min(nx, ny);
            let f = match dd.inequality(nmin, 2, &xvars, &yvars) {
                Some(f) => f,
                None => return 2,
            };
            dd.ref_(f);
            if pr > 0 {
                printf!(":4: ineq");
                dd.print_debug(Some(f), nx + ny, pr);
                if pr > 1 {
                    /* Cudd_ForeachPrime(dd,Cudd_Not(f),Cudd_Not(f),gen,cube) */
                    let mut gen = dd.first_prime(f.not(), f.not());
                    loop {
                        let g = match gen.as_mut() {
                            Some(g) if g.is_gen_empty() == 0 => g,
                            _ => {
                                if let Some(g) = gen.take() {
                                    dd.gen_free(g);
                                }
                                break;
                            }
                        };
                        for q in 0..dd.read_size() as usize {
                            match g.cube()[q] {
                                0 => printf!("1"),
                                1 => printf!("0"),
                                2 => printf!("-"),
                                _ => printf!("?"),
                            }
                        }
                        printf!(" 1\n");
                        dd.next_prime(g);
                    }
                    printf!("\n");
                }
            }
            dd.iter_deref_bdd(f);
        }
        drop(xvars);
        drop(yvars);

        dd.recursive_deref(cp);

        /* Test functions for essential variables. */
        let ess = match dd.find_essential(c) {
            Some(e) => e,
            None => return 2,
        };
        dd.ref_(ess);
        if pr > 0 {
            printf!(":4: ess");
            dd.print_debug(Some(ess), nx + ny, pr);
        }
        dd.recursive_deref(ess);

        /* Test functions for shortest paths. */
        let (short_p, _length) = dd.shortest_path(mm, None, None);
        let short_p = match short_p {
            Some(s) => s,
            None => return 2,
        };
        dd.ref_(short_p);
        if pr > 0 {
            printf!(":5: shortP");
            dd.print_debug(Some(short_p), nx + ny, pr);
        }
        /* Test functions for largest cubes. */
        let (largest, _length) = dd.largest_cube(c.not());
        let largest = match largest {
            Some(l) => l,
            None => return 2,
        };
        dd.ref_(largest);
        if pr > 0 {
            printf!(":5b: largest");
            dd.print_debug(Some(largest), nx + ny, pr);
        }
        dd.recursive_deref(largest);

        /* Test Cudd_addEvalConst and Cudd_addIteConstant. */
        let short_a = match dd.bdd_to_add(short_p) {
            Some(s) => s,
            None => return 2,
        };
        dd.ref_(short_a);
        dd.recursive_deref(short_p);
        let const_n = dd.add_eval_const(short_a, mm);
        if const_n == DD_NON_CONSTANT {
            return 2;
        }
        if dd.add_ite_constant(short_a, mm, const_n) != const_n {
            return 2;
        }
        if pr > 0 {
            printf!("The value of M along the chosen shortest path is {}\n", fmt_g6(dd.v(const_n)));
        }
        dd.recursive_deref(short_a);

        let (short_p, _length) = dd.shortest_path(c, None, None);
        let short_p = match short_p {
            Some(s) => s,
            None => return 2,
        };
        dd.ref_(short_p);
        if pr > 0 {
            printf!(":6: shortP");
            dd.print_debug(Some(short_p), nx + ny, pr);
        }

        /* Test Cudd_bddIteConstant and Cudd_bddLeq. */
        if dd.bdd_leq(short_p, c) == 0 {
            return 2;
        }
        if dd.bdd_ite_constant(short_p.not(), one, c) != one {
            return 2;
        }
        dd.recursive_deref(short_p);

        /* Experiment with support functions. */
        if test_support(dd, mm, ycube, pr) == 0 {
            return 2;
        }
        dd.recursive_deref(ycube);

        if profile != 0 {
            let retval = dd.cudd_heap_profile();
            if retval == 0 {
                eprintln!("Error reported by cuddHeapProfile");
                return 2;
            }
        }

        let size = dd.read_size();

        if pr > 0 {
            printf!("Average distance: {}\n", fmt_g6(dd.average_distance()));
        }

        /* Reorder if so requested. */
        if approach_t != CUDD_REORDER_NONE {
            /* #ifndef DD_STATS */
            let retval = dd.enable_reordering_reporting();
            if retval == 0 {
                eprintln!("Error reported by Cudd_EnableReorderingReporting");
                return 3;
            }
            let retval = dd.reduce_heap(approach_t, 5);
            if retval == 0 {
                eprintln!("Error reported by Cudd_ReduceHeap");
                return 3;
            }
            /* #ifndef DD_STATS */
            let retval = dd.disable_reordering_reporting();
            if retval == 0 {
                eprintln!("Error reported by Cudd_DisableReorderingReporting");
                return 3;
            }
            if approach_t == CUDD_REORDER_SYMM_SIFT || approach_t == CUDD_REORDER_SYMM_SIFT_CONV {
                let sz = dd.read_size();
                dd.symm_profile(0, sz - 1);
            }

            if pr > 0 {
                printf!("Average distance: {}\n", fmt_g6(dd.average_distance()));
            }

            if keepperm != 0 {
                /* Print variable permutation. */
                printf!("Variable Permutation:");
                for i in 0..size {
                    if i % 20 == 0 {
                        printf!("\n");
                    }
                    printf!("{} ", dd.read_inv_perm(i));
                }
                printf!("\n");
                printf!("Inverse Permutation:");
                for i in 0..size {
                    if i % 20 == 0 {
                        printf!("\n");
                    }
                    printf!("{} ", dd.read_perm(i));
                }
                printf!("\n");
            }

            if pr > 0 {
                printf!("M");
                dd.print_debug(Some(mm), nx + ny, pr);
            }

            if profile != 0 {
                let retval = dd.cudd_heap_profile();
                if retval == 0 {
                    eprintln!("Error reported by cuddHeapProfile");
                    return 2;
                }
            }
        }

        /* Dump DDs of C and M if so requested. */
        if dfile.is_some() {
            let dfunc = [c, mm];
            let d = dfp.as_mut().expect("dump file is open");
            let retval = if blif_or_dot == 1 {
                /* Only dump C because blif cannot handle ADDs */
                dd.dump_blif(1, &dfunc, None, Some(&ONAMES), None, &mut **d, 0)
            } else {
                dd.dump_dot(2, &dfunc, None, Some(&ONAMES), &mut **d)
            };
            if retval != 1 {
                eprintln!("abnormal termination");
                return 2;
            }
        }

        dd.recursive_deref(c);
        dd.recursive_deref(mm);

        if clearcache != 0 {
            if pr > 0 {
                printf!("Clearing the cache... ");
            }
            dd.testcudd_clear_cache_data();
            if pr > 0 {
                printf!("done\n");
            }
        }
        if pr > 0 {
            printf!("Number of variables = {:6}\t", dd.read_size());
            printf!("Number of slots     = {:6}\n", dd.read_slots());
            printf!("Number of keys      = {:6}\t", dd.read_keys());
            printf!("Number of min dead  = {:6}\n", dd.read_min_dead());
        }

        if !(multiple != 0 && !fp.feof()) {
            break;
        }
    }

    drop(fp);
    drop(input); /* fclose(fp) */
    if let Some(mut d) = dfp.take() {
        let _ = d.flush(); /* fclose(dfp) */
    }

    /* Second phase: experiment with Walsh matrices. */
    if test_walsh(dd, nn, cmu, approach_t, pr) == 0 {
        return 2;
    }

    /* Check variable destruction. */
    assert!(dd.cudd_destroy_subtables(3) != 0);
    let savefp = if pr == 0 {
        Some(dd.set_stdout(Box::new(std::io::sink()))) /* fopen("/dev/null","a") */
    } else {
        None
    };
    assert!(dd.debug_check() == 0);
    assert!(dd.check_keys() == 0);
    if let Some(savefp) = savefp {
        dd.set_stdout(savefp);
    }

    let retval = dd.check_zero_ref();
    let ok = (retval != 0) as i32; /* ok == 0 means O.K. */
    if retval != 0 {
        let _ = std::io::stdout().flush();
        eprintln!("{} non-zero DD reference counts after dereferencing", retval);
    }

    if pr > 0 {
        let _ = dd.print_info(&mut std::io::stdout());
    }

    /* Cudd_Quit(dd): the manager is dropped when real_main returns. */

    if pr > 0 {
        printf!("total time = {}\n", util_print_time((util_cpu_time() as u64).wrapping_sub(start_time)));
    }

    if pr > 0 {
        let _ = util_print_cpu_stats(&mut std::io::stdout());
    }
    ok
}

/// Prints usage info for testcudd.
fn usage(prog: &str) -> ! {
    let _ = std::io::stdout().flush();
    eprintln!("usage: {} [options] [file]", prog);
    eprintln!("   -C\t\tuse CMU multiplication algorithm");
    eprintln!("   -D\t\tenable automatic dynamic reordering");
    eprintln!("   -H\t\tread matrix in Harwell format");
    eprintln!("   -P\t\tprint BDD heap and cache profile");
    eprintln!("   -S n\t\tnumber of slots for each subtable");
    eprintln!("   -X n\t\ttarget maximum memory in bytes");
    eprintln!("   -a n\t\tchoose reordering approach (0-13)");
    eprintln!("   \t\t\t0: same as autoMethod");
    eprintln!("   \t\t\t1: no reordering (default)");
    eprintln!("   \t\t\t2: random");
    eprintln!("   \t\t\t3: pivot");
    eprintln!("   \t\t\t4: sifting");
    eprintln!("   \t\t\t5: sifting to convergence");
    eprintln!("   \t\t\t6: symmetric sifting");
    eprintln!("   \t\t\t7: symmetric sifting to convergence");
    eprintln!("   \t\t\t8-10: window of size 2-4");
    eprintln!("   \t\t\t11-13: window of size 2-4 to conv.");
    eprintln!("   \t\t\t14: group sifting");
    eprintln!("   \t\t\t15: group sifting to convergence");
    eprintln!("   \t\t\t16: simulated annealing");
    eprintln!("   \t\t\t17: genetic algorithm");
    eprintln!("   -b\t\tuse blif as format for dumps");
    eprintln!("   -c\t\tclear the cache after each matrix");
    eprintln!("   -d file\tdump DDs to file");
    eprintln!("   -g\t\tselect aggregation criterion (0,5,7)");
    eprintln!("   -h\t\tprints this message");
    eprintln!("   -k\t\tprint the variable permutation");
    eprintln!("   -m\t\tread multiple matrices (only with -H)");
    eprintln!("   -n n\t\tnumber of variables");
    eprintln!("   -p n\t\tcontrol verbosity");
    eprintln!("   -v n\t\tinitial variables in the unique table");
    eprintln!("   -x n\t\tinitial size of the cache");
    std::process::exit(2);
}

/// C `perror(s)` (glibc): `"s: strerror(errno)"`, or just the message when
/// `s` is empty. Rust's `io::Error` display appends `" (os error N)"`.
fn perror(s: &str, e: &std::io::Error) {
    let msg = e.to_string();
    let msg = match msg.rfind(" (os error ") {
        Some(k) if e.raw_os_error().is_some() => msg[..k].to_string(),
        _ => msg,
    };
    let _ = std::io::stdout().flush();
    if s.is_empty() {
        eprintln!("{}", msg);
    } else {
        eprintln!("{}: {}", s, msg);
    }
}

/// Opens a file for reading, or fails with an error message and exits.
/// Allows '-' as a synonym for standard input.
fn open_file_read(filename: &str) -> Box<dyn BufRead> {
    if filename == "-" {
        return Box::new(BufReader::new(std::io::stdin()));
    }
    match std::fs::File::open(filename) {
        Ok(f) => Box::new(BufReader::new(f)),
        Err(e) => {
            perror(filename, &e);
            std::process::exit(1);
        }
    }
}

/// Opens a file for writing, or fails with an error message and exits.
/// Allows '-' as a synonym for standard output.
fn open_file_write(filename: &str) -> Box<dyn Write> {
    if filename == "-" {
        return Box::new(std::io::stdout());
    }
    match std::fs::File::create(filename) {
        Ok(f) => Box::new(std::io::BufWriter::new(f)),
        Err(e) => {
            perror(filename, &e);
            std::process::exit(1);
        }
    }
}

/// Tests Walsh matrix multiplication. Returns 1 if successful; 0 otherwise.
/// May create new variables in the manager.
fn test_walsh(dd: &mut DdManager, n: i32, cmu: i32, approach: CuddReorderingType, pr: i32) -> i32 {
    let one = dd.read_one();
    let zero = dd.read_zero();

    if n > 3 {
        let nu = n as usize;
        let mut x = vec![DdNode::default(); nu];
        let mut v = vec![DdNode::default(); nu];
        let mut z = vec![DdNode::default(); nu];

        for i in (0..nu).rev() {
            /* Cudd_Ref(x[i]=cuddUniqueInter(dd,3*i,one,zero)); C does not
            ** check for NULL here (it would crash in Cudd_Ref). */
            x[i] = dd.cudd_unique_inter(3 * i as i32, one, zero).expect("cuddUniqueInter");
            dd.ref_(x[i]);
            v[i] = dd.cudd_unique_inter(3 * i as i32 + 1, one, zero).expect("cuddUniqueInter");
            dd.ref_(v[i]);
            z[i] = dd.cudd_unique_inter(3 * i as i32 + 2, one, zero).expect("cuddUniqueInter");
            dd.ref_(z[i]);
        }
        let walsh1 = dd.add_walsh(&v, &z, n).expect("Cudd_addWalsh");
        dd.ref_(walsh1);
        if pr > 0 {
            printf!("walsh1");
            dd.print_debug(Some(walsh1), 2 * n, pr);
        }
        let walsh2 = dd.add_walsh(&x, &v, n).expect("Cudd_addWalsh");
        dd.ref_(walsh2);
        let wtw = if cmu != 0 {
            dd.add_times_plus(walsh2, walsh1, &v, n).expect("Cudd_addTimesPlus")
        } else {
            dd.add_matrix_multiply(walsh2, walsh1, &v, n).expect("Cudd_addMatrixMultiply")
        };
        dd.ref_(wtw);
        if pr > 0 {
            printf!("wtw");
            dd.print_debug(Some(wtw), 2 * n, pr);
        }

        if approach != CUDD_REORDER_NONE {
            let retval = dd.reduce_heap(approach, 5);
            if retval == 0 {
                eprintln!("Error reported by Cudd_ReduceHeap");
                return 0;
            }
            if approach == CUDD_REORDER_SYMM_SIFT || approach == CUDD_REORDER_SYMM_SIFT_CONV {
                let sz = dd.read_size();
                dd.symm_profile(0, sz - 1);
            }
        }
        /* Clean up. */
        dd.recursive_deref(wtw);
        dd.recursive_deref(walsh1);
        dd.recursive_deref(walsh2);
        for i in 0..nu {
            dd.recursive_deref(x[i]);
            dd.recursive_deref(v[i]);
            dd.recursive_deref(z[i]);
        }
    }
    1
}

/// Tests iterators on cubes and nodes.
fn test_iterators(dd: &mut DdManager, m: DdNode, c: DdNode, pr: i32) -> i32 {
    /* Test iterator for cubes. */
    if pr > 1 {
        printf!("Testing iterator on cubes:\n");
        /* Cudd_ForeachCube(dd,M,gen,cube,value) */
        let mut gen = dd.first_cube(m);
        loop {
            let g = match gen.as_mut() {
                Some(g) if g.is_gen_empty() == 0 => g,
                _ => {
                    if let Some(g) = gen.take() {
                        dd.gen_free(g);
                    }
                    break;
                }
            };
            for q in 0..dd.read_size() as usize {
                match g.cube()[q] {
                    0 => printf!("0"),
                    1 => printf!("1"),
                    2 => printf!("-"),
                    _ => printf!("?"),
                }
            }
            printf!(" {}\n", fmt_g6(g.value()));
            dd.next_cube(g);
        }
        printf!("\n");
    }

    if pr > 1 {
        printf!("Testing prime expansion of cubes:\n");
        if dd.bdd_print_cover(c, c) == 0 {
            return 0;
        }
    }

    if pr > 1 {
        printf!("Testing iterator on primes (CNF):\n");
        /* Cudd_ForeachPrime(dd,Cudd_Not(C),Cudd_Not(C),gen,cube) */
        let mut gen = dd.first_prime(c.not(), c.not());
        loop {
            let g = match gen.as_mut() {
                Some(g) if g.is_gen_empty() == 0 => g,
                _ => {
                    if let Some(g) = gen.take() {
                        dd.gen_free(g);
                    }
                    break;
                }
            };
            for q in 0..dd.read_size() as usize {
                match g.cube()[q] {
                    0 => printf!("1"),
                    1 => printf!("0"),
                    2 => printf!("-"),
                    _ => printf!("?"),
                }
            }
            printf!(" 1\n");
            dd.next_prime(g);
        }
        printf!("\n");
    }

    /* Test iterator on nodes. */
    if pr > 2 {
        printf!("Testing iterator on nodes:\n");
        /* Cudd_ForeachNode(dd,M,gen,node). The node ID is the arena index
        ** (C prints the address divided by sizeof(DdNode)). */
        let mut gen = dd.first_node(m);
        loop {
            let g = match gen.as_mut() {
                Some(g) if g.is_gen_empty() == 0 => g,
                _ => {
                    if let Some(g) = gen.take() {
                        dd.gen_free(g);
                    }
                    break;
                }
            };
            let node = g.node();
            if dd.is_constant(node) != 0 {
                printf!(
                    "ID = 0x{:x}\tvalue = {:<9}\n",
                    node.regular().raw() >> 1,
                    fmt_g6(dd.v(node))
                );
            } else {
                printf!(
                    "ID = 0x{:x}\tindex = {}\tr = {}\n",
                    node.regular().raw() >> 1,
                    dd.node_read_index(node),
                    dd.node_ref_count(node)
                );
            }
            dd.next_node(g);
        }
        printf!("\n");
    }
    1
}

/// Tests the functions related to the exclusive OR.
///
/// Builds the boolean difference of the given function in three different
/// ways and checks that the results is the same. Returns 1 if successful; 0
/// otherwise.
fn test_xor(dd: &mut DdManager, f: DdNode, pr: i32, nvars: i32) -> i32 {
    /* Extract cofactors w.r.t. mid variable. */
    let x = nvars / 2;
    let vx = dd.read_vars(x).unwrap();
    let f1 = match dd.cofactor(f, vx) {
        Some(r) => r,
        None => return 0,
    };
    dd.ref_(f1);

    let f0 = match dd.cofactor(f, vx.not()) {
        Some(r) => r,
        None => {
            dd.recursive_deref(f1);
            return 0;
        }
    };
    dd.ref_(f0);

    /* Compute XOR of cofactors with ITE. */
    let res1 = match dd.bdd_ite(f1, f0.not(), f0) {
        Some(r) => r,
        None => return 0,
    };
    dd.ref_(res1);

    if pr > 0 {
        printf!("xor1");
        dd.print_debug(Some(res1), nvars, pr);
    }

    /* Compute XOR of cofactors with XOR. */
    let res2 = match dd.bdd_xor(f1, f0) {
        Some(r) => r,
        None => {
            dd.recursive_deref(res1);
            return 0;
        }
    };
    dd.ref_(res2);

    if res1 != res2 {
        if pr > 0 {
            printf!("xor2");
            dd.print_debug(Some(res2), nvars, pr);
        }
        dd.recursive_deref(res1);
        dd.recursive_deref(res2);
        return 0;
    }
    dd.recursive_deref(res1);
    dd.recursive_deref(f1);
    dd.recursive_deref(f0);

    /* Compute boolean difference directly. */
    let res1 = match dd.bdd_boolean_diff(f, x) {
        Some(r) => r,
        None => {
            dd.recursive_deref(res2);
            return 0;
        }
    };
    dd.ref_(res1);

    if res1 != res2 {
        if pr > 0 {
            printf!("xor3");
            dd.print_debug(Some(res1), nvars, pr);
        }
        dd.recursive_deref(res1);
        dd.recursive_deref(res2);
        return 0;
    }
    dd.recursive_deref(res1);
    dd.recursive_deref(res2);
    1
}

/// Tests the Hamming distance functions. Returns 1 if successful; 0
/// otherwise.
fn test_hamming(dd: &mut DdManager, f: DdNode, pr: i32) -> i32 {
    let size = dd.read_size();

    let vars: Vec<DdNode> = (0..size).map(|i| dd.bdd_ith_var(i).unwrap()).collect();

    /* C does not check for NULL here (Cudd_Ref would crash). */
    let min_bdd = dd.bdd_pick_one_minterm(f.not(), &vars, size).expect("Cudd_bddPickOneMinterm");
    dd.ref_(min_bdd);
    if pr > 0 {
        printf!("Chosen minterm for Hamming distance test: ");
        dd.print_debug(Some(min_bdd), size, pr);
    }

    /* C allocates the array uninitialized; the minterm picked over all
    ** variables sets every entry below. */
    let mut minterm = vec![0i32; size as usize];
    let mut scan = min_bdd;
    let zero = dd.read_one().not();
    while dd.is_constant(scan) == 0 {
        let r = scan.regular();
        let mut t = dd.t(r);
        let mut e = dd.e(r);
        if r != scan {
            t = t.not();
            e = e.not();
        }
        if t == zero {
            minterm[dd.node_read_index(r) as usize] = 0;
            scan = e;
        } else {
            minterm[dd.node_read_index(r) as usize] = 1;
            scan = t;
        }
    }
    dd.recursive_deref(min_bdd);

    let d = dd.min_hamming_dist(f, &minterm, size);

    if pr > 0 {
        printf!("Minimum Hamming distance = {}\n", d);
    }

    1
}

/// Tests the support functions. Returns 1 if successful; 0 otherwise.
fn test_support(dd: &mut DdManager, f: DdNode, g: DdNode, pr: i32) -> i32 {
    let size = dd.read_size();

    let sb = match dd.support(f) {
        Some(s) => s,
        None => return 0,
    };
    dd.ref_(sb);
    if pr > 0 {
        printf!("Support of f: ");
        dd.print_debug(Some(sb), size, pr);
    }
    dd.recursive_deref(sb);

    /* Cudd_SupportIndices cannot fail with CUDD_OUT_OF_MEM in Rust. */
    let support = dd.support_indices(f);
    let ssize = support.len() as i32;
    if pr > 0 {
        printf!("Size of the support of f: {}\n", ssize);
    }
    drop(support);

    let ssize = dd.support_size(f);
    if pr > 0 {
        printf!("Size of the support of f: {}\n", ssize);
    }

    let ff = [f, g];
    let sb = match dd.vector_support(&ff) {
        Some(s) => s,
        None => return 0,
    };
    dd.ref_(sb);
    if pr > 0 {
        printf!("Support of f and g: ");
        dd.print_debug(Some(sb), size, pr);
    }
    dd.recursive_deref(sb);

    let support = dd.vector_support_indices(&ff);
    let ssize = support.len() as i32;
    if pr > 0 {
        printf!("Size of the support of f and g: {}\n", ssize);
    }
    drop(support);

    let ssize = dd.vector_support_size(&ff);
    if pr > 0 {
        printf!("Size of the support of f and g: {}\n", ssize);
    }

    let (common, only_f, only_g) = match dd.classify_support(f, g) {
        Some(r) => r,
        None => return 0,
    };
    dd.ref_(common);
    dd.ref_(only_f);
    dd.ref_(only_g);
    if pr > 0 {
        printf!("Support common to f and g: ");
        dd.print_debug(Some(common), size, pr);
        printf!("Support private to f: ");
        dd.print_debug(Some(only_f), size, pr);
        printf!("Support private to g: ");
        dd.print_debug(Some(only_g), size, pr);
    }
    dd.recursive_deref(common);
    dd.recursive_deref(only_f);
    dd.recursive_deref(only_g);

    1
}
