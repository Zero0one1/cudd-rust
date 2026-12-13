//! Port of `cplusplus/testobj.cc`, the test program of the C++ wrapper, run the
//! way `cplusplus/test_obj.test.in` runs it (verbosity 2, stdout and stderr in
//! one stream, the same output filter, `diff -b`).
//!
//! Reference: `tests/data/obj/testobj_c.ref`, the output of the C++ binary
//! `testobj 2` from the reference build (`.temp/cbuild/cplusplus/test.tst`).
//! It equals the golden `src_c/cplusplus/test.out` after filtering, except for
//! one line: the current `ABDD::EpdPrintMinterm` prints no newline, and
//! `test.out` is older on that point.
//!
//! The harness's sed filter is broken (`-e /[0-9][0-9]* ms//` is not a valid sed
//! command, so the C harness compares two empty streams and always passes).
//! [`filter`] implements what it clearly means: remove `0x...` addresses, the
//! first `dashed`, `dotted` and `N bytes` of each line, delete lines with
//! `N ms`, and delete everything from the line containing `modifiable` on.
//!
//! **Pending parts.** Some C++ members call C functions that are not merged yet
//! (ZDD algebra: G4a; `Cudd_DumpDot`, `Cudd_FactoredFormString`, approximation
//! and decomposition: G5). Those statements are not run, and the reference lines
//! they produce are listed in [`PENDING`] and left out of the comparison. One
//! side effect of a pending call is reproduced so that the later sections can be
//! compared: `Cudd_zddDumpDot` (via `Cudd_zddSupport`) creates the BDD variables
//! 7..13 in `testZdd2`, which changes the width of the later minterm listings.
//! Two lines exercise the C++ "empty DD" (`BDD()`), which does not exist in
//! Rust; they are produced by the test itself and listed in [`EMULATED`].

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

use cudd::obj::{Bdd, Cudd, CuddError};

/// Lines of the filtered reference (1-based) whose statements are pending.
const PENDING: &[(usize, usize, &str)] = &[
    (62, 69, "testZdd: ZDD union/difference/print (G4a)"),
    (104, 162, "testBdd2: Cudd_DumpDot (G5)"),
    (179, 207, "testBdd3: RemapUnderApprox and GenConjDecomp (G5)"),
    (233, 473, "testZdd2: Cudd_DumpDot, zddVarsFromBddVars, zddIsop, ZDD printing, zddDumpDot (G4a, G5)"),
    (485, 538, "testBdd5: Cudd_DumpDot (G5)"),
    (592, 593, "testErrorHandling: operator<< (Cudd_FactoredFormString, G5)"),
];

/// Lines produced by the test, not by the library (C++ empty-DD semantics).
const EMULATED: &[(usize, &str)] = &[
    (590, "Oops! Caught: empty DD. (printing a default-constructed BDD)"),
    (598, "h Caught: empty DD. ('Caught: empty DD.' part: using the empty result of And with a limit)"),
];

/// A `Write` that appends to a shared buffer: the merged stdout and stderr.
#[derive(Clone, Default)]
struct Shared(Rc<RefCell<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

macro_rules! out {
    ($o:expr, $($arg:tt)*) => {{
        let mut o = $o.clone();
        let _ = write!(o, $($arg)*);
    }};
}

type R = Result<(), CuddError>;

fn test_bdd(mgr: &Cudd, verbosity: i32, o: &Shared) -> R {
    if verbosity != 0 {
        out!(o, "Entering testBdd\n");
    }
    let x = mgr.bdd_new_var()?;
    let y = mgr.bdd_new_var()?;

    let mut f = &x * &y;
    if verbosity != 0 {
        out!(o, "f");
    }
    f.print(2, verbosity)?;

    let mut g = &y + !&x;
    if verbosity != 0 {
        out!(o, "g");
    }
    g.print(2, verbosity)?;

    if verbosity != 0 {
        out!(o, "f and g are{} complementary\n", if f == !&g { "" } else { " not" });
    }
    if verbosity != 0 {
        out!(o, "f is{} less than or equal to g\n", if f <= g { "" } else { " not" });
    }

    g = &f | !&g;
    if verbosity != 0 {
        out!(o, "g");
    }
    g.print(2, verbosity)?;

    // BDD h = f = y;
    f = y.clone();
    let mut h = f.clone();
    if verbosity != 0 {
        out!(o, "h");
    }
    h.print(2, verbosity)?;

    if verbosity != 0 {
        out!(o, "x + h has {} nodes\n", (&x + &h).node_count());
    }

    h += &x;
    if verbosity != 0 {
        out!(o, "h");
    }
    h.print(2, verbosity)?;
    Ok(())
}

fn test_add(mgr: &Cudd, verbosity: i32, o: &Shared) -> R {
    if verbosity != 0 {
        out!(o, "Entering testAdd\n");
    }
    let p = mgr.add_var(0)?;
    let q = mgr.add_var(1)?;

    let mut r = &p + &q;
    if verbosity != 0 {
        out!(o, "r");
    }
    r.print(2, verbosity)?;

    let mut s = mgr.constant(3.0)?;
    s *= &p * &q;
    if verbosity != 0 {
        out!(o, "s");
    }
    s.print(2, verbosity)?;

    s += mgr.plus_infinity();
    if verbosity != 0 {
        out!(o, "s");
    }
    s.print(2, verbosity)?;

    if verbosity != 0 {
        out!(o, "p is{} less than or equal to r\n", if p <= r { "" } else { " not" });
    }

    r = &p | &q;
    if verbosity != 0 {
        out!(o, "r");
    }
    r.print(2, verbosity)?;
    Ok(())
}

fn test_add2(mgr: &Cudd, verbosity: i32, o: &Shared) -> R {
    if verbosity != 0 {
        out!(o, "Entering testAdd2\n");
    }
    let x: Vec<_> = (0..2).map(|i| mgr.add_var(i)).collect::<Result<_, _>>()?;

    let f0 = x[1].ite(&mgr.constant(0.2)?, &mgr.constant(0.1)?)?;
    let f1 = x[1].ite(&mgr.constant(0.4)?, &mgr.constant(0.3)?)?;
    let f = x[0].ite(&f1, &f0)?;
    if verbosity != 0 {
        out!(o, "f");
    }
    f.print(2, verbosity)?;

    let l = f.log()?;
    if verbosity != 0 {
        out!(o, "l");
    }
    l.print(2, verbosity)?;
    let r = &f * &l;
    if verbosity != 0 {
        out!(o, "r");
    }
    r.print(2, verbosity)?;

    let e = r.matrix_multiply(&mgr.constant(-1.0 / 2.0f64.ln())?, &x)?;
    if verbosity != 0 {
        out!(o, "e");
    }
    e.print(2, verbosity)?;
    Ok(())
}

fn test_zdd(mgr: &Cudd, verbosity: i32, o: &Shared) -> R {
    if verbosity != 0 {
        out!(o, "Entering testZdd\n");
    }
    let _v = mgr.zdd_var(0)?;
    let _w = mgr.zdd_var(1)?;
    // PENDING (G4a): s = v + w; s.print; v < s; s -= v; s.print.
    Ok(())
}

fn test_bdd2(mgr: &Cudd, verbosity: i32, o: &Shared) -> R {
    if verbosity != 0 {
        out!(o, "Entering testBdd2\n");
    }
    let x: Vec<Bdd> = (0..4).map(|i| mgr.bdd_var(i)).collect::<Result<_, _>>()?;

    // Achilles' heel function.
    let p1 = &x[0] * &x[2];
    let p2 = &x[1] * &x[3];
    let f = &p1 + &p2;
    let inames = ["x0", "x1", "x2", "x3"];
    if verbosity != 0 {
        out!(o, "f");
        f.print(4, verbosity)?;
        out!(o, "Irredundant cover of f:\n");
        f.print_cover()?;
        out!(o, "Number of minterms (arbitrary precision): ");
        f.apa_print_minterm(4)?;
        out!(o, "Number of minterms (extended precision):  ");
        f.epd_print_minterm(4)?;
        out!(o, "Two-literal clauses of f:\n");
        f.print_two_literal_clauses(Some(&inames))?;
        out!(o, "\n");
    }

    let vect = f.char_to_vect()?;
    if verbosity != 0 {
        for (i, v) in vect.iter().enumerate() {
            out!(o, "vect[{}]\n", i);
            v.print_cover()?;
        }
    }
    // PENDING (G5): mgr.DumpDot(vect, inames, onames).
    Ok(())
}

fn test_bdd3(mgr: &Cudd, verbosity: i32, o: &Shared) -> R {
    if verbosity != 0 {
        out!(o, "Entering testBdd3\n");
    }
    let x: Vec<Bdd> = (0..6).map(|i| mgr.bdd_var(i)).collect::<Result<_, _>>()?;

    let g = &x[4] + !&x[5];
    let h = &x[4] * &x[5];
    let e = x[3].ite(&g, &!&x[5])?;
    let f = &x[3] + !&h;
    let d = x[2].ite(&f, &!&h)?;
    let c = x[2].ite(&e, &!&f)?;
    let b = x[1].ite(&c, &!&f)?;
    let a = x[0].ite(&b, &!&d)?;
    let f = !&a;
    if verbosity != 0 {
        out!(o, "f");
    }
    f.print(6, verbosity)?;
    // PENDING (G5): f.RemapUnderApprox(6), f.GenConjDecomp(&g, &h).
    Ok(())
}

fn test_zdd2(mgr: &Cudd, verbosity: i32, o: &Shared) -> R {
    if verbosity != 0 {
        out!(o, "Entering testZdd2\n");
    }
    const N: usize = 3;
    let mut a: Vec<Option<Bdd>> = vec![None; N];
    let mut b: Vec<Option<Bdd>> = vec![None; N];
    for i in 0..N {
        a[N - 1 - i] = Some(mgr.bdd_var(2 * i as i32)?);
        b[N - 1 - i] = Some(mgr.bdd_var(2 * i as i32 + 1)?);
    }
    let a: Vec<Bdd> = a.into_iter().map(Option::unwrap).collect();
    let b: Vec<Bdd> = b.into_iter().map(Option::unwrap).collect();
    let mut c = vec![mgr.bdd_var(2 * N as i32)?];
    let mut s = Vec::with_capacity(N);
    for i in 0..N {
        s.push(a[i].xnor(&c[i])?);
        let ci = a[i].ite(&b[i], &c[i])?;
        c.push(ci);
    }

    let mut p: Vec<Bdd> = s.clone();
    p.push(c[N].clone());
    if verbosity != 0 {
        for (i, pi) in p.iter().enumerate() {
            out!(o, "p[{}]", i);
            pi.print(2 * N as i32 + 1, verbosity)?;
        }
    }
    // PENDING (G5, G4a): mgr.DumpDot(p, ..); mgr.zddVarsFromBddVars(2);
    // p[i].zddIsop(p[i], &z[i]); printing of the covers; mgr.DumpDot(z, ..).
    //
    // Side effect of the pending Cudd_zddDumpDot that the later sections can
    // see: Cudd_zddSupport calls cuddUniqueInter on every index below
    // max(size, sizeZ) = 14, which creates the BDD variables 7..13.
    if verbosity != 0 {
        let _ = mgr.bdd_var(4 * N as i32 + 1)?;
    }
    Ok(())
}

fn test_bdd4(mgr: &Cudd, verbosity: i32, o: &Shared) -> R {
    if verbosity != 0 {
        out!(o, "Entering testBdd4\n");
    }
    let x = mgr.bdd_var(0)?;
    let y = mgr.bdd_var(1)?;
    let z = mgr.bdd_var(2)?;

    let f = (!&x & !&y & !&z) | (&x & &y);
    if verbosity != 0 {
        out!(o, "f");
    }
    f.print(3, verbosity)?;

    let other_mgr = Cudd::with_params(0, 0, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0);
    other_mgr.set_stdout(Box::new(o.clone()));
    other_mgr.set_stderr(Box::new(o.clone()));
    let g = f.transfer(&other_mgr)?;
    if verbosity != 0 {
        out!(o, "g");
    }
    g.print(3, verbosity)?;

    let h = g.transfer(mgr)?;
    if verbosity != 0 {
        out!(o, "f and h are{} identical\n", if f == h { "" } else { " not" });
    }
    Ok(())
}

fn test_bdd5(mgr: &Cudd, verbosity: i32, o: &Shared) -> R {
    if verbosity != 0 {
        out!(o, "Entering testBdd5\n");
    }
    let x: Vec<Bdd> = (0..4).map(|i| mgr.bdd_var(i)).collect::<Result<_, _>>()?;
    let f = (&x[1] & &x[3]) | (&x[0] & !&x[2] & &x[3]) | (!&x[0] & &x[1] & !&x[2]);
    let mut lb = &x[1] & !&x[2] & &x[3];
    let mut ub = x[3].clone();
    let mut primes = lb.maximally_expand(&ub, &f)?;
    assert!(primes == (&x[1] & &x[3]));
    let mut lprime = primes.largest_prime_unate(&lb)?;
    assert!(lprime == primes);
    if verbosity != 0 {
        // PENDING (G5): mgr.DumpDot({lb, ub, f, primes, lprime}, ..).
        out!(o, "primes(1)");
        primes.print(4, verbosity)?;
    }

    lb = !&x[0] & &x[2] & &x[3];
    primes = lb.maximally_expand(&ub, &f)?;
    assert!(primes == mgr.bdd_zero());
    if verbosity != 0 {
        out!(o, "primes(2)");
        primes.print(4, verbosity)?;
    }

    lb = &x[0] & !&x[2] & &x[3];
    primes = lb.maximally_expand(&ub, &f)?;
    assert!(primes == lb);
    lprime = primes.largest_prime_unate(&lb)?;
    assert!(lprime == primes);
    if verbosity != 0 {
        out!(o, "primes(3)");
        primes.print(4, verbosity)?;
    }

    lb = !&x[0] & &x[1] & !&x[2] & &x[3];
    ub = mgr.bdd_one();
    primes = lb.maximally_expand(&ub, &f)?;
    assert!(primes == ((&x[1] & &x[3]) | (!&x[0] & &x[1] & !&x[2])));
    lprime = primes.largest_prime_unate(&lb)?;
    assert!(lprime == (&x[1] & &x[3]));
    if verbosity != 0 {
        out!(o, "primes(4)");
        primes.print(4, 1)?;
        primes.print_cover()?;
    }

    ub = !&x[0] & &x[3];
    primes = lb.maximally_expand(&ub, &f)?;
    assert!(primes == (!&x[0] & &x[1] & &x[3]));
    lprime = primes.largest_prime_unate(&lb)?;
    assert!(lprime == primes);
    if verbosity != 0 {
        out!(o, "primes(5)");
        primes.print(4, verbosity)?;
    }
    Ok(())
}

fn test_interpolation(mgr: &Cudd, verbosity: i32, o: &Shared) -> R {
    let a = mgr.bdd_var(0)?;
    let b = mgr.bdd_var(1)?;
    let c = mgr.bdd_var(2)?;
    let d = mgr.bdd_var(3)?;

    let l1 = (&a | &d) & &b & &c;
    let u1 = (!&a & !&b & !&c) | ((&a | &b) & &c);
    let ip1 = l1.interpolate(&u1)?;
    if verbosity != 0 {
        out!(o, "l1");
        l1.print(4, verbosity)?;
        out!(o, "u1");
        u1.print(4, verbosity)?;
        out!(o, "interpolant1");
        ip1.print(4, verbosity)?;
    }

    let l2 = (!&a | !&b) & (&a | &c) & (&b | &c) & (&a | !&b | !&d);
    let u2 = (!&b & !&d) | (!&b & &c & &d) | (&b & &c & !&d);
    let ip2 = l2.interpolate(&u2)?;
    if verbosity != 0 {
        out!(o, "l2");
        l2.print(4, verbosity)?;
        out!(o, "u2");
        u2.print(4, verbosity)?;
        out!(o, "interpolant2");
        ip2.print(4, verbosity)?;
    }

    let l3 = !&a & !&b & &d;
    let u3 = !&b & &d;
    let ip3 = l3.interpolate(&u3)?;
    if verbosity != 0 {
        out!(o, "l3");
        l3.print(4, verbosity)?;
        out!(o, "u3");
        u3.print(4, verbosity)?;
        out!(o, "interpolant3");
        ip3.print(4, verbosity)?;
    }
    Ok(())
}

/// `try { body } catch (logic_error const & e) { cerr << "Caught: " << e.what(); ... }`
fn catch(o: &Shared, mgr: &Cudd, verbosity: i32, clear: bool, body: impl FnOnce() -> Result<(), String>) {
    if let Err(msg) = body() {
        if verbosity > 0 {
            out!(o, "Caught: {}\n", msg);
        }
        if clear {
            mgr.clear_error_code();
        }
    }
}

fn test_error_handling(mgr: &Cudd, verbosity: i32, o: &Shared) {
    if verbosity != 0 {
        out!(o, "Entering testErrorHandling\n");
    }
    let mut savefp = None;
    if verbosity == 0 {
        // Suppress error messages coming from CUDD.
        savefp = Some(mgr.set_stderr(Box::new(std::io::sink())));
    }

    const N: usize = 60;
    let vars: Vec<Bdd> = (0..N).map(|i| mgr.bdd_var(i as i32).unwrap()).collect();
    for i in 0..mgr.read_size() {
        mgr.push_variable_name(format!("var[{}]", i));
    }

    // Trying to print the expression of an empty BDD. A Rust Bdd cannot be
    // empty; the C++ output is emulated (EMULATED, line 590).
    catch(o, mgr, verbosity, false, || {
        if verbosity > 0 {
            out!(o, "Oops! ");
        }
        Err("empty DD.".to_string())
    });

    // Trying to extract a minterm from the zero BDD.
    catch(o, mgr, verbosity, true, || {
        let zero = mgr.bdd_zero();
        let _minterm = zero.pick_one_minterm(&vars).map_err(|e| e.to_string())?;
        Ok(())
    });

    // Passing a non-cube second argument to Cofactor.
    catch(o, mgr, verbosity, true, || {
        let f = &vars[1] | (&vars[2] & &vars[3]);
        // PENDING (G5): cout << "f = " << f; cout << notAcube << " is not a cube".
        let not_a_cube = &vars[0] | &vars[1];
        let fc = f.cofactor(&not_a_cube).map_err(|e| e.to_string())?;
        if verbosity > 0 {
            out!(o, "The cofactor is: ");
            fc.summary(3, 0).map_err(|e| e.to_string())?;
        }
        Ok(())
    });

    // Forgetting to check for an empty result when setting a limit on the
    // number of new nodes.
    catch(o, mgr, verbosity, true, || {
        let mut f = mgr.bdd_one();
        let mut g = f.clone();
        let mut i = 0;
        while i < N / 2 {
            f &= &vars[i] | &vars[i + N / 2];
            g &= &vars[i + 1] | &vars[i + N / 2 + 1];
            i += 4;
        }
        if verbosity > 0 {
            out!(o, "f ");
            f.summary(N as i32, 0).map_err(|e| e.to_string())?;
            out!(o, "g ");
            g.summary(N as i32, 0).map_err(|e| e.to_string())?;
        }
        // C++: BDD h = f.And(g, 1) is an empty BDD on CUDD_TOO_MANY_NODES (no
        // handler call), and h.summary() then throws "empty DD." (EMULATED,
        // line 598). Rust returns Err(TooManyNodes).
        let h = f.and_limit(&g, 1);
        if verbosity > 0 {
            out!(o, "h ");
            match h {
                Ok(h) => h.summary(N as i32, 0).map_err(|e| e.to_string())?,
                Err(CuddError::TooManyNodes) => return Err("empty DD.".to_string()),
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(())
    });

    // Using more memory than the set limit.
    let save_limit = mgr.set_max_memory(1);
    catch(o, mgr, verbosity, true, || {
        // The limit is ridiculously low (1 byte), but CUDD is resourceful.
        let f = mgr.interval(&vars, 122346345, 348353453).map_err(|e| e.to_string())?;
        if verbosity > 0 {
            out!(o, "f ");
            f.summary(N as i32, 0).map_err(|e| e.to_string())?;
        }
        let g = mgr.interval(&vars, 34234, 3143534534).map_err(|e| e.to_string())?;
        if verbosity > 0 {
            out!(o, "g ");
            g.summary(N as i32, 0).map_err(|e| e.to_string())?;
        }
        let h = f.xor(&g).map_err(|e| e.to_string())?;
        if verbosity > 0 {
            out!(o, "h ");
            h.summary(N as i32, 0).map_err(|e| e.to_string())?;
        }
        // But if we really insist...
        let _extra = mgr.bdd_var(60000).map_err(|e| e.to_string())?;
        Ok(())
    });
    mgr.set_max_memory(save_limit);

    // Timing out.
    let save_tl = mgr.set_time_limit(1);
    catch(o, mgr, verbosity, true, || {
        let mut f = mgr.bdd_one();
        for i in 0..N / 2 {
            let d = vars[i].or(&vars[i + N / 2]).map_err(|e| e.to_string())?;
            f = f.and(&d).map_err(|e| e.to_string())?;
        }
        Ok(())
    });
    mgr.set_time_limit(save_tl);

    mgr.clear_variable_names();
    if let Some(fp) = savefp {
        mgr.set_stderr(fp);
    }
}

/// The intended `sed` filter of `test_obj.test.in` (see the module docs).
fn filter(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in s.split('\n') {
        if line.contains("modifiable") {
            break;
        }
        // s/0x[0-9a-f][0-9a-f]*//g
        let mut l = String::new();
        let b = line.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'0' && b.get(i + 1) == Some(&b'x') && b.get(i + 2).is_some_and(|c| is_hex(*c)) {
                i += 2;
                while i < b.len() && is_hex(b[i]) {
                    i += 1;
                }
            } else {
                l.push(b[i] as char);
                i += 1;
            }
        }
        // s/dashed//, s/dotted// (first occurrence)
        let l = l.replacen("dashed", "", 1).replacen("dotted", "", 1);
        // s/[0-9][0-9]*.bytes// (first occurrence)
        let l = remove_first_bytes(&l);
        // /[0-9][0-9]* ms/d
        if has_ms(&l) {
            continue;
        }
        out.push(l);
    }
    out
}

fn is_hex(c: u8) -> bool {
    c.is_ascii_digit() || (b'a'..=b'f').contains(&c)
}

fn remove_first_bytes(l: &str) -> String {
    let b = l.as_bytes();
    for start in 0..b.len() {
        if b[start].is_ascii_digit() && (start == 0 || !b[start - 1].is_ascii_digit()) {
            let mut j = start;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            if j + 6 <= b.len() && &b[j + 1..j + 6] == b"bytes" {
                return format!("{}{}", &l[..start], &l[j + 6..]);
            }
        }
    }
    l.to_string()
}

fn has_ms(l: &str) -> bool {
    let b = l.as_bytes();
    (1..b.len()).any(|i| b[i - 1].is_ascii_digit() && l[i..].starts_with(" ms"))
}

/// `diff -b` line equality: runs of white space compare equal, trailing white
/// space is ignored.
fn norm(l: &str) -> String {
    l.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn testobj_reproduces_cpp_output() {
    let verbosity = 2;
    let o = Shared::default();
    let mgr = Cudd::with_params(0, 2, cudd::CUDD_UNIQUE_SLOTS, cudd::CUDD_CACHE_SLOTS, 0);
    mgr.set_stdout(Box::new(o.clone()));
    mgr.set_stderr(Box::new(o.clone()));
    if verbosity > 2 {
        mgr.make_verbose();
    }
    test_bdd(&mgr, verbosity, &o).unwrap();
    test_add(&mgr, verbosity, &o).unwrap();
    test_add2(&mgr, verbosity, &o).unwrap();
    test_zdd(&mgr, verbosity, &o).unwrap();
    test_bdd2(&mgr, verbosity, &o).unwrap();
    test_bdd3(&mgr, verbosity, &o).unwrap();
    test_zdd2(&mgr, verbosity, &o).unwrap();
    test_bdd4(&mgr, verbosity, &o).unwrap();
    test_bdd5(&mgr, verbosity, &o).unwrap();
    test_interpolation(&mgr, verbosity, &o).unwrap();
    test_error_handling(&mgr, verbosity, &o);
    if verbosity != 0 {
        mgr.info().unwrap();
    }
    mgr.debug_check().unwrap();
    mgr.check_keys().unwrap();
    {
        let mut dd = mgr.manager();
        let _ = dd.set_stdout(Box::new(std::io::sink()));
    }

    let got = String::from_utf8(o.0.borrow().clone()).unwrap();
    if let Ok(path) = std::env::var("CUDD_OBJ_DUMP") {
        std::fs::write(path, &got).unwrap();
    }
    let reference = include_str!("data/obj/testobj_c.ref");
    let reference = filter(reference);
    let actual = filter(&got);

    // Expected = reference minus the pending lines.
    let pending = |n: usize| PENDING.iter().any(|&(a, b, _)| n >= a && n <= b);
    let expected: Vec<(usize, &String)> =
        reference.iter().enumerate().map(|(i, l)| (i + 1, l)).filter(|&(n, _)| !pending(n)).collect();

    let mut mismatches = Vec::new();
    for k in 0..expected.len().max(actual.len()) {
        let e = expected.get(k);
        let a = actual.get(k);
        let same = match (e, a) {
            (Some((_, e)), Some(a)) => norm(e) == norm(a),
            _ => false,
        };
        if !same {
            mismatches.push(format!(
                "ref line {:?}: expected {:?}, got {:?}",
                e.map(|x| x.0),
                e.map(|x| x.1.as_str()),
                a.map(String::as_str)
            ));
        }
    }
    let n_pending: usize = PENDING.iter().map(|&(a, b, _)| b - a + 1).sum();
    eprintln!(
        "testobj: {} filtered reference lines; {} compared ({} produced by the library, {} emulated); {} pending",
        reference.len(),
        expected.len(),
        expected.len() - EMULATED.len(),
        EMULATED.len(),
        n_pending
    );
    if !mismatches.is_empty() {
        eprintln!("--- Rust output ---\n{}", got);
        panic!("{} mismatching lines:\n{}", mismatches.len(), mismatches[..mismatches.len().min(40)].join("\n"));
    }
    // The emulated lines are where we say they are.
    for &(n, what) in EMULATED {
        assert!(!pending(n), "{}", what);
        assert!(reference[n - 1].contains("empty DD."), "{}", what);
    }
}
