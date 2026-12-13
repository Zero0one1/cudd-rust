//! Port of `dddmpDbg.c`: functions to display BDDs in binary format.

use super::binary::{dddmp_read_code, dddmp_read_int};
use super::cstdio::{fclose_w, fopen_w, DddmpFile};
use super::*;

/// Port of `Dddmp_cuddBddDisplayBinary`: displays a binary dump format in
/// a readable form (one line per node code, plus the packed integers).
///
/// As in C, the header is copied up to the `.rootids` line included, so the
/// following header lines (`.rootnames`, `.nodes`) are decoded as node
/// codes, and an integer is read for a `T`/`E` code `DDDMP_TERMINAL`
/// (`code <= DDDMP_RELATIVE_ID`). When the file has no `.nnodes` line, C
/// reads an uninitialized `nnodes`; here it is 0. Returns 1 on success, 0
/// otherwise.
#[doc(alias = "Dddmp_cuddBddDisplayBinary")]
pub fn cudd_bdd_display_binary(file_in: &str, file_out: &str) -> i32 {
    let mut fp = match DddmpFile::open(file_in) {
        Some(f) => f,
        None => return 0,
    };

    let mut fpo = match fopen_w(Some(file_out)) {
        Some(f) => f,
        None => return 0,
    };

    let mut nnodes: i32 = 0;
    while let Some(buf) = fp.fgets(999) {
        fprintf!(&mut fpo, "{}", buf);
        if buf.starts_with(".nnodes") {
            let (ret, vals) = DddmpFile::from_bytes(buf.as_bytes().to_vec()).fscanf("%*s %d");
            if ret == 1 {
                nnodes = vals[0].int();
            }
        }
        if buf.starts_with(".rootids") {
            break;
        }
    }

    let mut code = BinaryDdCode::default();
    let mut id: i32 = 0;
    for _ in 1..=nnodes {
        if fp.feof() {
            return 0;
        }
        if dddmp_read_code(&mut fp, &mut code) == 0 {
            return 0;
        }
        let e = if code.ecompl != 0 { -(code.e as i32) } else { code.e as i32 };
        fprintf!(&mut fpo, "c  : v {} | T {} | E {}\n", code.v as i32, code.t as i32, e);
        if code.v == DDDMP_TERMINAL {
            continue;
        }
        if code.v <= DDDMP_RELATIVE_ID {
            let size = dddmp_read_int(&mut fp, &mut id);
            if size == 0 {
                return 0;
            }
            fprintf!(&mut fpo, "v({}): {}\n", size, id);
        }
        if code.t <= DDDMP_RELATIVE_ID {
            let size = dddmp_read_int(&mut fp, &mut id);
            if size == 0 {
                return 0;
            }
            fprintf!(&mut fpo, "T({}): {}\n", size, id);
        }
        if code.e <= DDDMP_RELATIVE_ID {
            let size = dddmp_read_int(&mut fp, &mut id);
            if size == 0 {
                return 0;
            }
            fprintf!(&mut fpo, "E({}): {}\n", size, id);
        }
    }

    let retval = fp.fgets(999);
    match retval {
        Some(ref buf) if buf.starts_with(".end") => {}
        _ => return 0,
    }

    fprintf!(&mut fpo, ".end");

    fclose_w(fpo);

    1
}
