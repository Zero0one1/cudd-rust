//! Port of `dddmpBinary.c`: input and output of BDD codes and integers
//! from/to file in binary mode.

use std::io::Write;

use super::cstdio::DddmpFile;
use super::BinaryDdCode;

/// Port of `DddmpWriteCode`: writes a 1-byte node code.
///
/// The code byte contains `Unused` (1 bit), `V` (2 bits), `T` (2 bits),
/// `Ecompl` (1 bit) and `E` (2 bits), from the most significant bit.
/// Returns the result of `WriteByteBinary` (1 on success, 0 on failure).
#[doc(alias = "DddmpWriteCode")]
pub(crate) fn dddmp_write_code(fp: &mut dyn Write, code: BinaryDdCode) -> i32 {
    let c: u8 = ((code.unused & 1) << 7) | ((code.v & 3) << 5) | ((code.t & 3) << 3) | ((code.ecompl & 1) << 2) | (code.e & 3);
    write_byte_binary(fp, c)
}

/// Port of `DddmpReadCode`: reads a 1-byte node code. Returns 0 at end of
/// file, 1 otherwise.
#[doc(alias = "DddmpReadCode")]
pub(crate) fn dddmp_read_code(fp: &mut DddmpFile, pcode: &mut BinaryDdCode) -> i32 {
    let mut c: u8 = 0;
    if read_byte_binary(fp, &mut c) == super::EOF {
        return 0;
    }
    pcode.unused = c >> 7;
    pcode.v = (c >> 5) & 3;
    pcode.t = (c >> 3) & 3;
    pcode.ecompl = (c >> 2) & 1;
    pcode.e = c & 3;
    1
}

/// Port of `DddmpWriteInt`: writes a "packed integer" as a sequence of
/// bytes (MSByte first). For each byte 7 bits are used for data and one
/// (LSBit) as link with a further byte (LSB = 1 means one more byte).
/// Returns 1 on success, 0 on failure.
#[doc(alias = "DddmpWriteInt")]
pub(crate) fn dddmp_write_int(fp: &mut dyn Write, id: i32) -> i32 {
    let mut cvet = [0u8; 4];
    let mut id = id;
    for c in cvet.iter_mut() {
        *c = ((id & 0x0000007f) << 1) as u8;
        id >>= 7;
    }
    let mut i = 3;
    while i > 0 && cvet[i] == 0 {
        i -= 1;
    }
    while i > 0 {
        cvet[i] |= 1;
        if write_byte_binary(fp, cvet[i]) == super::EOF {
            return 0;
        }
        i -= 1;
    }
    if write_byte_binary(fp, cvet[0]) == super::EOF {
        return 0;
    }
    1
}

/// Port of `DddmpReadInt`: reads a "packed integer" (see
/// [`dddmp_write_int`]). Returns the number of bytes read, 0 at end of
/// file.
///
/// C asserts that the integer ends within 4 bytes (and aborts on a
/// malformed file); this port returns 0, a read error for every caller.
#[doc(alias = "DddmpReadInt")]
pub(crate) fn dddmp_read_int(fp: &mut DddmpFile, pid: &mut i32) -> i32 {
    let mut c: u8 = 0;
    let mut id: u32 = 0;
    let mut i = 0;
    while i < 4 {
        if read_byte_binary(fp, &mut c) == super::EOF {
            return 0;
        }
        id = (id << 7) | (c >> 1) as u32;
        if (c & 1) == 0 {
            break;
        }
        i += 1;
    }
    /* Check for correct format: last char should be found before i = 4 */
    if i >= 4 {
        return 0;
    }
    *pid = id as i32;
    i + 1
}

/// Port of `WriteByteBinary`: writes a byte, using 0x00 as escape
/// character to filter `<CR>`, `<LF>` and `<ctrl-Z>`.
///
/// Returns 1 on success, 0 on failure. (The C callers compare the result
/// with `EOF`, so write errors go unnoticed; this port keeps that.)
#[doc(alias = "WriteByteBinary")]
fn write_byte_binary(fp: &mut dyn Write, c: u8) -> i32 {
    let mut c = c;
    let escape: u8 = 0x00;
    match c {
        0x00 => {
            /* Escape */
            if fp.write_all(&[escape]).is_err() {
                return 0;
            }
            c = 0x00;
        }
        0x0a => {
            /* <LF> */
            if fp.write_all(&[escape]).is_err() {
                return 0;
            }
            c = 0x01;
        }
        0x0d => {
            /* <CR> */
            if fp.write_all(&[escape]).is_err() {
                return 0;
            }
            c = 0x02;
        }
        0x1a => {
            /* <ctrl-Z> */
            if fp.write_all(&[escape]).is_err() {
                return 0;
            }
            c = 0x03;
        }
        _ => {}
    }
    if fp.write_all(&[c]).is_err() {
        return 0;
    }
    1
}

/// Port of `ReadByteBinary`: reads a byte, decoding the escapes written by
/// [`write_byte_binary`]. Returns 1 on success, 0 at end of file.
#[doc(alias = "ReadByteBinary")]
fn read_byte_binary(fp: &mut DddmpFile, cp: &mut u8) -> i32 {
    match fp.fread_byte() {
        Some(c) => *cp = c,
        None => return 0,
    }
    if *cp == 0x00 {
        /* Escape */
        match fp.fread_byte() {
            Some(c) => *cp = c,
            None => return 0,
        }
        match *cp {
            0x00 => {}        /* Escape */
            0x01 => *cp = 0x0a, /* <LF> */
            0x02 => *cp = 0x0d, /* <CR> */
            0x03 => *cp = 0x1a, /* <ctrl-Z> */
            _ => {}
        }
    }
    1
}
