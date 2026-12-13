#!/bin/sh
# Build C CUDD 3.0 with AddressSanitizer + UndefinedBehaviorSanitizer (out of tree)
# and install it to a separate prefix. Never touches .temp/cbuild or .temp/cinstall.
#
# Usage: build-c-san.sh [SRC] [BUILD] [PREFIX]
#   defaults: /utils/trans_proj/cudd/src_c  .temp/cbuild-san  .temp/cinstall-san
#
# All sanitizers are compiled in "recover" mode so that one run can collect every report;
# whether a process stops at the first error is chosen at run time (ASAN_OPTIONS/
# UBSAN_OPTIONS halt_on_error, see run-san.sh). float-cast-overflow is not part of
# gcc's -fsanitize=undefined and is added explicitly.
set -eu
SRC=${1:-/utils/trans_proj/cudd/src_c}
BUILD=${2:-/utils/trans_proj/.temp/cbuild-san}
PREFIX=${3:-/utils/trans_proj/.temp/cinstall-san}
SAN="-fsanitize=address,undefined,float-cast-overflow -fsanitize-recover=all -fno-omit-frame-pointer"
FLAGS="-O1 -g $SAN"
NOAUTO="ACLOCAL=true AUTOCONF=true AUTOMAKE=true AUTOHEADER=true"

mkdir -p "$BUILD"
cd "$BUILD"
# The session preloads coreutils' libstdbuf.so; ASan must come first in the library list.
unset LD_PRELOAD
# Sanitizer reports must not break configure's or make check's test programs.
export ASAN_OPTIONS=detect_leaks=0:halt_on_error=0
export UBSAN_OPTIONS=halt_on_error=0
"$SRC/configure" --prefix="$PREFIX" --enable-shared --enable-obj --enable-dddmp \
    CFLAGS="$FLAGS" CXXFLAGS="$FLAGS" LDFLAGS="$SAN" > configure.log 2>&1
make -j4 $NOAUTO > make.log 2>&1
make $NOAUTO install > install.log 2>&1
echo "installed to $PREFIX"
