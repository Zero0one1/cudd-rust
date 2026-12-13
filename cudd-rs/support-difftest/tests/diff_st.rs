//! Differential test of `st` against `st/st.c`: random sequences of
//! insert / add_direct / lookup / delete / find_or_add / find / foreach (with
//! delete and stop) / copy on tables with random parameters, comparing every
//! return value and the full iteration order.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};

use cudd::st::{st_numcmp, st_numhash, st_ptrcmp, st_ptrhash, st_strcmp, st_strhash, StRetval, StTable};
use support_difftest::*;

#[derive(Clone, Copy, Debug, PartialEq)]
enum KeyKind {
    Num,
    Ptr,
    Str,
}

/// Control block for the C `st_foreach` callback.
struct ForeachCtl {
    mode: u32,
    param: u64,
    visited: Vec<usize>,
}

/// Decides what the foreach callback does for a key (same rule on both
/// sides). `key_id` is the numeric key or the string's pool index.
fn foreach_action(mode: u32, param: u64, n_visited: usize, key_id: usize) -> StRetval {
    match mode {
        0 => StRetval::Continue,
        1 => {
            if (key_id as u64).wrapping_mul(param) >> 7 & 3 == 0 {
                StRetval::Delete
            } else {
                StRetval::Continue
            }
        }
        _ => {
            if n_visited as u64 >= param % 64 {
                StRetval::Stop
            } else if key_id % 5 == 0 {
                StRetval::Delete
            } else {
                StRetval::Continue
            }
        }
    }
}

thread_local! {
    static STR_POOL: std::cell::RefCell<Vec<CString>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Maps a C key to its id (numeric value, or pool index for strings).
fn c_key_id(kind: KeyKind, k: *mut c_void) -> usize {
    match kind {
        KeyKind::Str => {
            let s = unsafe { CStr::from_ptr(k as *const c_char) }.to_str().unwrap().to_string();
            s.trim_start_matches('k').split('_').next().unwrap().parse().unwrap()
        }
        _ => k as usize,
    }
}

static mut FOREACH_KIND: KeyKind = KeyKind::Num;

unsafe extern "C" fn c_foreach_cb(key: *mut c_void, _value: *mut c_void, arg: *mut c_void) -> c_int {
    let ctl = &mut *(arg as *mut ForeachCtl);
    let id = c_key_id(FOREACH_KIND, key);
    let act = foreach_action(ctl.mode, ctl.param, ctl.visited.len(), id);
    ctl.visited.push(id);
    match act {
        StRetval::Continue => ST_CONTINUE,
        StRetval::Stop => ST_STOP,
        StRetval::Delete => ST_DELETE,
    }
}

unsafe extern "C" fn c_strcmp(a: *const c_void, b: *const c_void) -> c_int {
    strcmp(a as *const c_char, b as *const c_char)
}

/// String key for id `i` (variant `v` gives a different buffer with the
/// same content when `v` is ignored by the comparison).
fn str_key(i: usize) -> String {
    format!("k{}_{}", i, "x".repeat(i % 7))
}

/// C pointer to a pooled copy of string key `i`; `copy` selects one of two
/// distinct buffers holding the same text.
fn c_str_ptr(i: usize, copy: usize) -> *mut c_void {
    STR_POOL.with(|p| p.borrow()[2 * i + copy].as_ptr() as *mut c_void)
}

struct Pair {
    kind: KeyKind,
    c: *mut st_table,
    r: StTable<String, usize>,
    rn: StTable<usize, usize>,
    reorder: bool,
}

impl Pair {
    fn new(kind: KeyKind, rng: &mut Rng) -> Pair {
        let custom = rng.chance(2, 3);
        let (size, density, grow, reorder) = if custom {
            (
                rng.range(-1, 20) as i32,
                rng.range(1, 6) as i32,
                [1.5, 2.0, 2.5, 3.0, 1.1][rng.below(5) as usize],
                rng.chance(1, 3) as i32,
            )
        } else {
            (11, 5, 2.0, 0)
        };
        let (ccmp, chash): (st_compare_t, st_hash_t) = match kind {
            KeyKind::Num => (Some(st_numcmp_c), Some(st_numhash_c)),
            KeyKind::Ptr => (Some(st_ptrcmp_c), Some(st_ptrhash_c)),
            KeyKind::Str => (Some(c_strcmp), Some(st_strhash_c)),
        };
        let c = unsafe { st_init_table_with_params(ccmp, chash, size, density, grow, reorder) };
        let r = StTable::init_table_with_params(
            |a: &String, b: &String| st_strcmp(a, b),
            |k: &String, m| st_strhash(k, m),
            size,
            density,
            grow,
            reorder,
        );
        let rn = match kind {
            KeyKind::Ptr => StTable::init_table_with_params(
                |a: &usize, b: &usize| st_ptrcmp(a, b),
                |k: &usize, m| st_ptrhash(k, m),
                size,
                density,
                grow,
                reorder,
            ),
            _ => StTable::init_table_with_params(
                |a: &usize, b: &usize| st_numcmp(a, b),
                |k: &usize, m| st_numhash(k, m),
                size,
                density,
                grow,
                reorder,
            ),
        };
        Pair {
            kind,
            c,
            r,
            rn,
            reorder: reorder != 0,
        }
    }

    fn c_key(&self, id: usize, copy: usize) -> *mut c_void {
        match self.kind {
            KeyKind::Str => c_str_ptr(id, copy),
            _ => id as *mut c_void,
        }
    }

    fn r_items(&self) -> Vec<(usize, usize)> {
        match self.kind {
            KeyKind::Str => self
                .r
                .iter()
                .map(|(k, v)| (k.trim_start_matches('k').split('_').next().unwrap().parse().unwrap(), *v))
                .collect(),
            _ => self.rn.iter().map(|(k, v)| (*k, *v)).collect(),
        }
    }

    fn c_items(&self) -> Vec<(usize, usize)> {
        unsafe { st_items(self.c) }
            .into_iter()
            .map(|(k, v)| (c_key_id(self.kind, k as *mut c_void), v))
            .collect()
    }

    fn r_count(&self) -> i32 {
        if self.kind == KeyKind::Str {
            self.r.count()
        } else {
            self.rn.count()
        }
    }

    fn check(&self, ctx: &str) {
        assert_eq!(self.r_count(), unsafe { st_count(self.c) }, "count {}", ctx);
        assert_eq!(self.r_items(), self.c_items(), "iteration order {}", ctx);
    }
}

unsafe extern "C" fn st_numcmp_c(a: *const c_void, b: *const c_void) -> c_int {
    support_difftest::st_numcmp(a, b)
}
unsafe extern "C" fn st_numhash_c(a: *const c_void, m: c_int) -> c_int {
    support_difftest::st_numhash(a, m)
}
unsafe extern "C" fn st_ptrcmp_c(a: *const c_void, b: *const c_void) -> c_int {
    support_difftest::st_ptrcmp(a, b)
}
unsafe extern "C" fn st_ptrhash_c(a: *const c_void, m: c_int) -> c_int {
    support_difftest::st_ptrhash(a, m)
}
unsafe extern "C" fn st_strhash_c(a: *const c_void, m: c_int) -> c_int {
    support_difftest::st_strhash(a, m)
}

fn run(kind: KeyKind, seed: u64, ops: usize) -> usize {
    let mut rng = Rng::seeded(seed);
    let mut p = Pair::new(kind, &mut rng);
    let key_range = [8u64, 64, 400, 3000][rng.below(4) as usize];
    let mut compared = 0;
    for step in 0..ops {
        let id = rng.below(key_range) as usize;
        let val = rng.below(1 << 40) as usize;
        let copy = rng.below(2) as usize;
        let ck = p.c_key(id, copy);
        let ctx = format!("kind {:?} seed {} step {}", kind, seed, step);
        match rng.below(100) {
            0..=34 => {
                let cr = unsafe { st_insert(p.c, ck, val as *mut c_void) };
                let rr = if kind == KeyKind::Str { p.r.insert(str_key(id), val) } else { p.rn.insert(id, val) };
                assert_eq!(cr, rr, "insert {}", ctx);
            }
            35..=39 => {
                let cr = unsafe { st_add_direct(p.c, ck, val as *mut c_void) };
                let rr = if kind == KeyKind::Str {
                    p.r.add_direct(str_key(id), val)
                } else {
                    p.rn.add_direct(id, val)
                };
                assert_eq!(cr, rr, "add_direct {}", ctx);
            }
            40..=59 => {
                let mut cv: *mut c_void = std::ptr::null_mut();
                let cr = unsafe { st_lookup(p.c, ck, &mut cv) };
                let rr = if kind == KeyKind::Str { p.r.lookup(&str_key(id)).copied() } else { p.rn.lookup(&id).copied() };
                assert_eq!(cr, rr.is_some() as c_int, "lookup {}", ctx);
                if let Some(v) = rr {
                    assert_eq!(cv as usize, v, "lookup value {}", ctx);
                }
            }
            60..=74 if !p.reorder => {
                let mut kp = ck;
                let mut cv: *mut c_void = std::ptr::null_mut();
                let cr = unsafe { st_delete(p.c, &mut kp, &mut cv) };
                let rr = if kind == KeyKind::Str {
                    p.r.delete(&str_key(id)).map(|(k, v)| (k.trim_start_matches('k').split('_').next().unwrap().parse::<usize>().unwrap(), v))
                } else {
                    p.rn.delete(&id)
                };
                assert_eq!(cr, rr.is_some() as c_int, "delete {}", ctx);
                if let Some((k, v)) = rr {
                    assert_eq!((c_key_id(kind, kp), cv as usize), (k, v), "delete result {}", ctx);
                }
            }
            75..=84 => {
                let mut slot: *mut *mut c_void = std::ptr::null_mut();
                let cr = unsafe { st_find_or_add(p.c, ck, &mut slot) };
                if cr == 0 {
                    unsafe { *slot = val as *mut c_void };
                }
                let (rr, rslot) = if kind == KeyKind::Str { p.r.find_or_add(str_key(id)) } else { p.rn.find_or_add(id) };
                if rr == 0 {
                    *rslot = val;
                }
                assert_eq!(cr, rr, "find_or_add {}", ctx);
                assert_eq!(unsafe { *slot } as usize, *rslot, "find_or_add slot {}", ctx);
            }
            85..=89 => {
                let mut slot: *mut *mut c_void = std::ptr::null_mut();
                let cr = unsafe { st_find(p.c, ck, &mut slot) };
                if cr == 1 {
                    unsafe { *slot = (*slot as usize).wrapping_add(1) as *mut c_void };
                }
                let rr = if kind == KeyKind::Str { p.r.find(&str_key(id)) } else { p.rn.find(&id) };
                assert_eq!(cr, rr.is_some() as c_int, "find {}", ctx);
                if let Some(v) = rr {
                    *v = v.wrapping_add(1);
                    assert_eq!(unsafe { *slot } as usize, *v, "find slot {}", ctx);
                }
            }
            90..=95 => {
                let mode = rng.below(3) as u32;
                let param = rng.next_u64() | 1;
                let mut ctl = ForeachCtl { mode, param, visited: Vec::new() };
                unsafe { FOREACH_KIND = kind };
                let cr = unsafe { st_foreach(p.c, c_foreach_cb, &mut ctl as *mut ForeachCtl as *mut c_void) };
                let mut visited = Vec::new();
                let rr = if kind == KeyKind::Str {
                    p.r.foreach(|k, _| {
                        let id: usize = k.trim_start_matches('k').split('_').next().unwrap().parse().unwrap();
                        let a = foreach_action(mode, param, visited.len(), id);
                        visited.push(id);
                        a
                    })
                } else {
                    p.rn.foreach(|k, _| {
                        let a = foreach_action(mode, param, visited.len(), *k);
                        visited.push(*k);
                        a
                    })
                };
                assert_eq!(cr, rr, "foreach {}", ctx);
                assert_eq!(ctl.visited, visited, "foreach order {}", ctx);
            }
            96..=97 => {
                let c2 = unsafe { st_copy(p.c) };
                unsafe { st_free_table(p.c) };
                p.c = c2;
                if kind == KeyKind::Str {
                    p.r = p.r.copy();
                } else {
                    p.rn = p.rn.copy();
                }
            }
            _ => {}
        }
        if step % 16 == 0 || step + 1 == ops {
            p.check(&ctx);
            compared += 1;
        } else {
            assert_eq!(p.r_count(), unsafe { st_count(p.c) }, "count {}", ctx);
        }
    }
    unsafe { st_free_table(p.c) };
    compared
}

#[test]
fn st_random_sequences_match_c() {
    STR_POOL.with(|p| {
        let mut p = p.borrow_mut();
        for i in 0..3000 {
            p.push(CString::new(str_key(i)).unwrap());
            p.push(CString::new(str_key(i)).unwrap());
        }
    });
    let mut tables = 0;
    let mut checks = 0;
    for seed in 0..scaled(40) as u64 {
        for kind in [KeyKind::Num, KeyKind::Ptr, KeyKind::Str] {
            checks += run(kind, seed * 7919 + 13, 1500);
            tables += 1;
        }
    }
    eprintln!(
        "st difftest (salt {}): {} tables x 1500 ops, {} full order comparisons",
        salt(),
        tables,
        checks
    );
}

/// Hash functions agree with C on many keys and moduli.
#[test]
fn st_hash_functions_match_c() {
    let mut rng = Rng::seeded(99);
    for _ in 0..scaled(20000) {
        let k = match rng.below(3) {
            0 => rng.below(100) as usize,
            1 => rng.next_u64() as usize,
            _ => (rng.next_u64() as i32) as isize as usize,
        };
        let m = rng.range(1, 100_000) as c_int;
        unsafe {
            assert_eq!(st_numhash(&k, m), support_difftest::st_numhash(k as *const c_void, m));
            assert_eq!(st_ptrhash(&k, m), support_difftest::st_ptrhash(k as *const c_void, m));
        }
        let len = rng.below(40) as usize;
        let s: Vec<u8> = (0..len).map(|_| rng.range(1, 255) as u8).collect();
        let cs = CString::new(s.clone()).unwrap();
        unsafe {
            assert_eq!(st_strhash(&s, m), support_difftest::st_strhash(cs.as_ptr() as *const c_void, m));
        }
    }
}
