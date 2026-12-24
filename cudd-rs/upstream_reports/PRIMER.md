# A primer on CUDD for readers of these reports

This page is for readers who know C and basic data structures (pointers, `malloc`, hash tables, trees)
but have never met decision diagrams or CUDD. For each part of CUDD that the reports talk about, it
explains *why it exists* and *what goes wrong when its rules are broken*. File names such as
`cudd/cuddTable.c` refer to the CUDD 3.0.0 sources (`src_c/` in this repository). The reports link to the
anchors of this page, for example `PRIMER.md#computed-table`. For the reports themselves, grouped by cause, see
[OVERVIEW.md](OVERVIEW.md).

<a id="what-is-cudd"></a>
## What CUDD is and who uses it

CUDD (the "CU Decision Diagram" package; CU is the University of Colorado) is a C library for working
with **Boolean functions** (functions from true/false inputs to a true/false output), and with functions
from Boolean inputs to numbers. It stores them as *decision diagrams*, a compressed graph form explained
below. A function of hundreds of variables, whose truth table would have more rows than there are atoms
in the universe, often fits in a few thousand graph nodes.

Tools that must reason about *all* inputs or states of a system use it: **model checkers**, which prove
that a hardware or software design can never reach a bad state (VIS and NuSMV are well-known examples
built on CUDD), **synthesis tools**, which build circuits or controllers from a specification, and other
**verification tools**, such as equivalence checkers. They trust CUDD's answers: a wrong answer can make
a tool say "the design is correct" when it is not, so even rare wrong results matter.

<a id="history-and-versions"></a>
## History and versions

CUDD was written by Fabio Somenzi at the University of Colorado at Boulder ("Copyright (c) 1995-2015,
Regents of the University of Colorado"). Release **3.0.0** (2015) is the last official release.
It includes the **dddmp** library by Gianpiero Cabodi and Stefano Quer (Politecnico di Torino) and a C++
wrapper. For years the most used copy on GitHub was a mirror by the user `ivmai` (`ivmai/cudd`), used for
example by Arch Linux and Bazel package repositories. In 2025 the GitHub organisation **`cuddorg`** was
created to maintain CUDD, and the `ivmai/cudd` mirror was transferred to it. Its README says that the
main branch holds the 3.0.0 sources, that fixes and API improvements go to a `develop` branch, and that a
**4.0** release is planned (its build instructions use the tag `4.0.0-rc1` and CMake). The library code of the
branch `4.0.0` is almost the same as in 3.0.0; new are the directory layout, the CMake build and the test suite.
**These reports are about that branch** (commit d1857bf); each one says whether 3.0.0 is affected too.

<a id="bdd"></a>
## Binary decision diagrams (BDDs)

A **BDD** represents a Boolean function as a directed acyclic graph (a DAG: no cycles, and a node may
have several parents). Each internal node is labelled with a variable and has two outgoing edges: the
**then** edge (taken when the variable is 1) and the **else** edge (taken when it is 0). The leaves are
the constants 0 and 1. To evaluate the function, start at the root and follow the edges chosen by the
input values until you reach a leaf. Two examples, with the order x, y, z:

```
   f = x AND y          f = (x AND y) OR z
      (x)                     (x)
      |  \                   1/ \0
     1|   \0               (y)   |
     (y)   |              1/ \0  |
     |  \  |              |  (z)<+
    1|  0\ |              | 1/ \0
    [1]   [0]             +>[1] [0]
```

Two rules make the graph small and unique. (1) Variables appear in the same order on every path. (2) The
graph is **reduced**: a node whose two children are identical is skipped, and two nodes with the same
variable and the same children are merged into one, so parts of the graph are *shared*. On the right, the
else edges of `x` and of `y` share one `z` node. Following `x=0, z=1` leads to 1; this function is 1 for
5 of the 8 inputs.

Words used in the reports: a **literal** is a variable or its negation; a **cube** is an AND of literals
such as `x AND NOT z` (CUDD also uses a cube to pass a *set of variables*: the cube `x AND z` stands for
{x, z}); a **minterm** is one complete input assignment (one truth-table row) where the function is 1;
the **support** of a function is the set of variables it really depends on; a **projection function** is
the BDD of a single variable, as returned by `Cudd_bddIthVar`.

BDDs in this form are due to Randal Bryant (1986). BDD code is mostly in `cudd/cuddBdd*.c`,
`cudd/cuddAndAbs.c`, `cudd/cuddCof.c`, `cudd/cuddGenCof.c` and `cudd/cuddUtil.c`.

<a id="add"></a>
## Algebraic decision diagrams (ADDs)

An **ADD** is like a BDD, but its leaves hold any number (a C `double`). It represents a function from
Boolean inputs to numbers, such as a matrix (row and column numbers written in binary) or a cost table.
For example `x + y` (as integers) has leaves 0, 1 and 2 and two different `y` nodes: 6 nodes in all.
`Cudd_addApply(dd, Cudd_addPlus, f, g)` and similar calls combine two ADDs leaf by leaf. ADD code is in
`cudd/cuddAdd*.c`, `cudd/cuddMatMult.c` and `cudd/cuddBridge.c` (conversions between ADDs and BDDs).

<a id="zdd"></a>
## Zero-suppressed decision diagrams (ZDDs)

A **ZDD** represents a *family of sets* (a set of sets), such as `{{a,b}, {c}}`. Each path to the leaf 1
is one set, whose members are the variables where the then edge is taken. The reduction rule differs from
BDDs: a node whose then edge goes to 0 is removed. Families of small sets over many variables become very
compact; `{{a,b},{c}}` takes 5 nodes (a, b, c and the leaves 0 and 1). ZDDs (Shin-ichi Minato, 1993) have
their own unique subtables, variable order and reordering code (`cudd/cuddZdd*.c`). The same graph read
with BDD rules means a different function, so mixing up the two sets of rules silently changes what a
diagram means.

<a id="nodes-and-edges"></a>
## Nodes and edges in memory

Every node is a small C struct, `DdNode` (`cudd/cuddInt.h:261`), 32 bytes on a 64-bit machine:

```c
struct DdNode {
    DdHalfWord index;  /* variable index; CUDD_CONST_INDEX for a leaf */
    DdHalfWord ref;    /* reference count */
    DdNode *next;      /* next node in the same hash-table bucket */
    union { CUDD_VALUE_TYPE value; DdChildren kids; } type; /* leaf value, or children T and E */
};
```

An "edge" is just a `DdNode *`, and a program holds a function as a pointer to its root node. The macros
`cuddT(n)`, `cuddE(n)` and `cuddV(n)` read the children and the leaf value, and `cuddIsConstant(n)` tells
leaves apart. Since nodes are shared, a node may only be freed when nothing points to it any more (see
[reference counting](#reference-counting)).

<a id="complement-edges"></a>
## Complement edges

CUDD gets NOT for free: a pointer whose lowest bit is set means "the negation of the function this node
represents". Nodes are aligned to 8 bytes, so the lowest bit of a real node address is always 0 and can
be borrowed as a flag (`cudd/cudd.h:293-347`): `Cudd_Not(p)` flips the bit, `Cudd_IsComplement(p)` tests
it, and `Cudd_Regular(p)` clears it, giving the real address.

So BDDs have a single leaf, the constant 1; logical 0 is `Cudd_Not(one)`, which is *not* the ADD constant
0 (`Cudd_ReadZero`; BDD code uses `Cudd_ReadLogicZero`). With complement edges, `(x AND y) OR z` above
takes 4 nodes instead of 5. To keep the representation unique, the **then** edge of a stored node is
never complemented: when it would be, CUDD stores the negated node and returns a complemented pointer to
it (see `cuddBddIteRecur` in `cudd/cuddBddIte.c`). ADDs and ZDDs do not use complement edges.

**What goes wrong:** code that forgets `Cudd_Regular` before reading a node's fields reads through an odd
address. That misaligned read is undefined behaviour: it often "works" by luck, may crash, and is flagged
by UBSan (see [sanitizers](#undefined-behaviour-and-sanitizers)). Code that reads the children of a
complemented pointer without complementing them too (as `cuddGetBranches` in `cudd/cuddCof.c` does
correctly) computes with the wrong function.

<a id="variable-order"></a>
## Variable order: index and level

The size of a BDD depends heavily on the order of the variables. `(x0 AND x1) OR (x2 AND x3) OR (x4 AND
x5)` has 7 nodes with the order x0, x1, ..., x5, but 15 with the order x0, x2, x4, x1, x3, x5. For n such
pairs the bad order grows like 2^n, the good one like 2n. So CUDD separates two numbers:
- the **index** of a variable is its permanent name (`Cudd_bddIthVar(dd, 3)` has index 3);
- the **level** is its current position in the order (level 0 is tested first, at the top).

The manager keeps `perm[index] = level` and `invperm[level] = index`. The order can change during a
computation ([dynamic reordering](#dynamic-reordering)), so index and level often differ. **What goes
wrong:** code that uses an index where a level is expected (or the reverse) passes every test in which
the order was never changed, then fails after a reordering.

<a id="manager"></a>
## The manager

All diagrams live inside a **manager**, a `DdManager` struct (`cudd/cuddInt.h`, over 100 fields) made by
`Cudd_Init` (`cudd/cuddInit.c`) and destroyed by `Cudd_Quit`. It holds the [unique table](#unique-table),
the [computed table](#computed-table), the constants, the variable order, counters (nodes, dead nodes,
...), limits, hooks and the last error code. Every CUDD function takes the manager as its first argument,
and diagrams from two managers must never be mixed. Many reports are about the manager's *bookkeeping*: a
counter that drifts from the truth is harmless at first, but makes a later check or garbage collection
fail.

<a id="unique-table"></a>
## The unique table

Before CUDD creates a node `(variable v, then T, else E)`, it looks it up in the **unique table**, a hash
table keyed by `(T, E)` with one subtable per level (`cuddUniqueInter` in `cudd/cuddTable.c`). If the
node exists, the existing one is returned; otherwise a new node is allocated and inserted. Collisions are
chained through the `next` field. This is how the "merge identical nodes" rule is enforced: every node is
created through this table. Each subtable counts its nodes ("keys") and its dead nodes, and these counts
must stay exact. `cuddUniqueInter` is also where [garbage collection](#garbage-collection), [dynamic
reordering](#dynamic-reordering), time limits and termination callbacks are triggered, so almost any
function that creates nodes can run into these events.

<a id="canonicity"></a>
## Canonicity: one function, one pointer

Thanks to the order rule, the reduction rules, the complement rule and the unique table, each function
has exactly one representation in a manager. This is called **canonicity**. Its payoff: two functions are
equal if and only if their pointers are equal. `f == g` is a pointer comparison, and "is f always true?"
is `f == Cudd_ReadOne(dd)`.

**What goes wrong:** a node created outside the unique table, a complemented then edge, a broken hash
chain or a duplicate leaf lets two equal functions have different pointers. Every later equality test on
them silently answers "different". Tools decide things with such tests (for example "the set of reachable
states stopped growing"), so a canonicity bug can give wrong verification results with no crash at all.

<a id="constants"></a>
## Constants (leaves)

Leaves have their own subtable, `constants` (`cuddUniqueConst` in `cudd/cuddTable.c`), so each value
exists once. The manager pre-creates `one`, `zero` (the ADD 0), `plusinfinity` and `minusinfinity`. ADD
values are doubles, and the manager has a tolerance **epsilon** (default `1e-12`, `Cudd_SetEpsilon`): a
value smaller than epsilon in absolute value is stored as 0.0, and two values closer than epsilon count
as equal when they are compared. The bucket is chosen from the exact bits of the value, though, so that
comparison only happens when both land in the same bucket (`Cudd_addConst(dd, 0.5)` and
`Cudd_addConst(dd, 0.5 + 1e-13)` give two different leaves). **What goes wrong:** a duplicate leaf for
one value breaks [canonicity](#canonicity) for every ADD that reaches it.

<a id="computed-table"></a>
## The computed table (cache)

Most operations are recursive, and the same sub-problem comes up again and again on shared nodes. To
avoid exponential repeated work, CUDD remembers results in the **computed table**, a large hash table
(`cudd/cuddCache.c`; 262,144 slots by default). Each entry holds a key `(operation, f, g[, h])` and a
result; the operation is a tag such as `DD_BDD_ITE_TAG` (`cudd/cuddInt.h`) or the address of a C
function. The table is *lossy*: a new entry overwrites the old one in its slot. Some functions use
private **local caches** (`cudd/cuddLCache.c`) instead.

**What goes wrong:** if a result depends on something that is *not* in the key (an extra argument, a
tolerance, a setting), a later call with a different value can get the old result. Whether this happens
depends on what is in the cache at the time, so the bug comes and goes with unrelated activity and small
tests often miss it. Several high-severity reports are of this kind.

<a id="ite-and-apply"></a>
## ITE and Apply: how operations are computed

Most BDD operations reduce to **ITE** ("if-then-else"): `ITE(f, g, h) = (f AND g) OR (NOT f AND h)`. AND
is `ITE(f, g, 0)`, OR is `ITE(f, 1, h)`, and NOT is just `Cudd_Not`. Its recursion (`cuddBddIteRecur`,
`cudd/cuddBddIte.c`) is the template for nearly every operation in CUDD:
1. answer **terminal cases** directly (for example `ITE(1, g, h) = g`), else look in the [computed
   table](#computed-table);
2. take the top variable `v` (smallest level) of the arguments, split each argument into its
   [cofactors](#cofactor) for `v = 1` and `v = 0`, and recurse on both halves;
3. if the two results are equal, that is the result; otherwise make the node `(v, then, else)` through
   the [unique table](#unique-table); store the result in the computed table and return it.

For ADDs, **Apply** (`Cudd_addApply`, `cudd/cuddAddApply.c`) does the same, with an operator such as
`Cudd_addPlus` applied at the leaves. A public function (`Cudd_bddAnd`) wraps its recursive worker
(`cuddBddAndRecur`) in a retry loop: if [reordering](#dynamic-reordering) happened during the recursion,
the worker returns NULL with `dd->reordered == 1` and the wrapper starts again.

<a id="cofactor"></a>
## Cofactors

The **cofactor** of `f` for `x = 1`, written `f_x`, is `f` with `x` fixed to 1; `f_x'` fixes `x` to 0.
Every function satisfies `f = (x AND f_x) OR (NOT x AND f_x')` (Shannon expansion). For the top variable
of a node, the cofactors are its then and else children, complemented if the pointer to the node is
complemented (`cuddGetBranches`, `cudd/cuddCof.c`). `Cudd_Cofactor(dd, f, g)` fixes all the literals of a
cube `g`. *Generalized* cofactors such as `Cudd_bddConstrain` and `Cudd_bddRestrict`
(`cudd/cuddGenCof.c`) simplify `f` using a "care set" `c`: the result may differ from `f` where `c` is
0. **What goes wrong:** forgetting the complement bit, or mixing up level and index, yields the cofactor
   of a different function.

<a id="quantification"></a>
## Quantification

**Existential quantification** of `x` from `f` is `f_x OR f_x'` ("is there a value of x that makes f
true?"); **universal quantification** is `f_x AND f_x'`. `Cudd_bddExistAbstract(dd, f, cube)` and
`Cudd_bddUnivAbstract` remove all variables of a cube (`cudd/cuddBddAbs.c`). `Cudd_bddAndAbstract`
(`cudd/cuddAndAbs.c`) computes `exists cube. (f AND g)` in one pass; model checkers use it to compute the
next states of a system ("image computation") and spend much of their time in it. For ADDs,
`Cudd_addExistAbstract` sums over the removed variables, `Cudd_addUnivAbstract` multiplies and
`Cudd_addOrAbstract` takes the OR (`cudd/cuddAddAbs.c`).

<a id="minterm-count"></a>
## Counting minterms

`Cudd_CountMinterm(dd, f, n)` (`cudd/cuddUtil.c`) returns how many of the `2^n` input assignments make
`f` true (5 for `(x AND y) OR z` with n = 3). It is a recursive sum over the DAG, memoized in a temporary
hash table, that negates the children when it follows a complement edge. The result is a `double`, so
`2^n` overflows beyond about 1023 variables; the function scales its numbers by `2^DBL_MIN_EXP` to
stretch the range. `Cudd_LdblCountMinterm`, `Cudd_EpdCountMinterm` and `Cudd_ApaCountMinterm` give more
range or exact counts (see [extended precision](#extended-precision)). On failure, the `double` versions
return `(double) CUDD_OUT_OF_MEM`, i.e. -1.

<a id="reference-counting"></a>
## Reference counting

Since nodes are shared, CUDD cannot free a node just because one user is done with it. Each node has a
reference count `ref`: the number of parent nodes pointing to it plus the references the program holds.
The rules for users (`cudd/cuddRef.c`):
- a function result comes back without a reference for the caller; call `Cudd_Ref(f)` on it **before the
  next CUDD call**, because that call may trigger garbage collection;
- when done, call `Cudd_RecursiveDeref(dd, f)` (BDDs and ADDs) or `Cudd_RecursiveDerefZdd`;
- before `Cudd_Quit`, `Cudd_CheckZeroRef(dd)` should return 0; a positive number means a leak.

CUDD's recursive procedures follow the same rules: an intermediate result stays referenced while the next
one is computed, and is released (or handed back with `cuddDeref`) at the end, on error paths too. The
count is 32 bits wide on 64-bit machines (no saturation); on 32-bit machines it is 16 bits wide and
*saturates* (once at the maximum, it stays there).

**What goes wrong:** a missing `Cudd_Ref` lets a node be freed while in use (use-after-free, or a wrong
result when the memory is reused). An extra or missing `Cudd_RecursiveDeref` corrupts the counts and the
dead-node bookkeeping. A reference not released on an error path is a **reference leak**: the memory is
never reclaimed, and `Cudd_CheckZeroRef` reports it.

<a id="dead-nodes"></a>
## Dead nodes

A node whose count drops to 0 is **dead**, but it is not freed at once: it stays in the unique table, and
the `dead` counters of the manager and of its subtable go up. If a later lookup finds it again (in the
unique table or through the computed table), CUDD **reclaims** it (`cuddReclaim`): its count goes back up
and the dead counters go down, which makes repeated work cheap. **What goes wrong:** the dead counters
must equal the number of nodes with `ref == 0`. Reclaiming a node that was never counted as dead, or
counting one twice, makes them drift. `Cudd_DebugCheck` and `Cudd_CheckKeys` (`cudd/cuddCheck.c`) detect
this, and so does the next garbage collection.

<a id="garbage-collection"></a>
## Garbage collection

**Garbage collection** (`cuddGarbageCollect`, `cudd/cuddTable.c`) frees dead nodes in bulk. It removes
computed-table entries that mention a dead node, then walks every subtable, unlinks the dead nodes and
puts them on the manager's free list for reuse. It runs when a subtable is full and enough nodes are
dead, and before reordering. It counts the nodes it frees and compares that with the dead counters. If
they differ, it prints `dead count != deleted` ("This problem is often due to a missing call to Cudd_Ref
or to an extra call to Cudd_RecursiveDeref") and calls `abort()`. Several reports end in this abort; the
real mistake happened earlier, wherever the miscount was made.

<a id="dynamic-reordering"></a>
## Dynamic reordering

Since a good [variable order](#variable-order) can make diagrams exponentially smaller, CUDD can change
the order *while the program runs*. `Cudd_ReduceHeap(dd, method, minsize)` (`cudd/cuddReorder.c`)
reorders on request. After `Cudd_AutodynEnable`, `cuddUniqueInter` also starts it automatically when the
number of nodes reaches a threshold (first 4004, then about twice the size left by the last reordering).
There are many methods (`Cudd_ReorderingType` in `cudd/cudd.h`): sifting, window permutation, simulated
annealing, a genetic algorithm, exact reordering by dynamic programming (`cudd/cuddExact.c`) and linear
transformations (`cudd/cuddLinear.c`).

Their basic step is `cuddSwapInPlace`, which swaps two adjacent levels (linear sifting uses a variant,
`cuddLinearInPlace`; ZDDs use `cuddZddSwapInPlace`). It rewrites the affected nodes *in place*, so every
`DdNode *` the program holds still points to a node for the same function. Reordering clears the computed
table (cached results are no longer valid) and sets `dd->reordered = 1` so that interrupted operations
restart.

**What goes wrong:** a method that does not preserve the represented functions silently corrupts *every*
diagram in the manager. Code that keeps an index-to-level mapping across a call that may reorder uses a
stale mapping. An "exact" method that is not exact gives larger diagrams than promised. ZDDs have their
own reordering code (`cudd/cuddZddReord.c`), and not every BDD method is valid for them.

<a id="sifting"></a>
## Sifting

**Sifting** (Richard Rudell, 1993; `cuddSifting` in `cudd/cuddReorder.c`) is the default method. It takes
the variables one at a time, those with the most nodes first, moves each one through all positions by
adjacent swaps, records the total size at each position, and leaves it where the size was smallest.
`CUDD_REORDER_SIFT_CONVERGE` repeats until nothing improves. Variants: symmetric sifting
(`cudd/cuddSymmetry.c`), group sifting (`cudd/cuddGroup.c`), lazy sifting. `Cudd_SetSiftMaxVar`,
`Cudd_SetSiftMaxSwap` and `Cudd_SetMaxGrowth` (stop once the size grows by this factor) bound the cost.

<a id="variable-groups"></a>
## Variable groups

Some variables must stay together, for example a current-state bit `s` and its next-state copy `s'` in a
model checker. `Cudd_MakeTreeNode(dd, low, size, type)` (`cudd/cuddGroup.c`) declares a **group** of
`size` adjacent variables starting at the variable with index `low`. Groups can nest, forming a tree
stored with the [MTR library](#mtr). Group sifting moves whole groups, and with type `MTR_FIXED` the
order *inside* a group is frozen too. **What goes wrong:** a group tree that describes the wrong
variables (index and level mixed up, overlapping groups, a tree left stale after variables are added)
lets reordering tear groups apart, or stops it from moving variables it could move.

<a id="extended-precision"></a>
## Extended precision: EPD and APA

Some counts (such as the minterms of a function of 2000 variables) do not fit in a double. CUDD has two
helpers. **EPD** (`epd/epd.c`, "extended precision double") stores a number as a double mantissa plus a
separate `int` exponent, so it can hold values like 2^5000 approximately. **APA** (`cudd/cuddApa.c`,
"arbitrary precision arithmetic") stores an exact non-negative integer as an array of 32-bit digits
(`DdApaDigit`), with functions to add, shift, compare and print. **What goes wrong:** a wrong digit
count, carry or rounding gives wrong printed numbers or reads past the end of the digit array.

<a id="dddmp"></a>
## DDDMP: saving and loading diagrams

The **dddmp** library (`dddmp/`) writes BDDs and ADDs to files and reads them back, in a text mode
(`.mode A`) or a compact binary mode (`.mode B`). A file has a header (`.ver`, `.mode`, `.varinfo`,
`.nnodes`, `.nroots`, `.rootids`, ...), then one entry per node, then `.end`. Storing (`dddmpStore*.c`)
numbers the nodes by temporarily borrowing a field of each node, so the manager must be restored exactly
afterwards. Loading (`dddmpLoad.c`) rebuilds the nodes through the unique table. **What goes wrong:** a
manager left unrestored after a store (or a failed store) loses canonicity; a loader that trusts the
header can read past its arrays on a damaged file; reference mistakes in the loader leak references or
remove too many.

<a id="cnf"></a>
## CNF export and import

A **CNF** formula (conjunctive normal form) is an AND of clauses, each clause an OR of literals. It is
the input of SAT solvers (DIMACS format: one clause per line, variables as numbers).
`Dddmp_cuddBddStoreCnf` (`dddmp/dddmpStoreCnf.c`) turns a BDD into CNF, with one auxiliary variable per
node (`DDDMP_CNF_MODE_NODE`), by listing the paths to 0 (`DDDMP_CNF_MODE_MAXTERM`), or a mix of both
(`DDDMP_CNF_MODE_BEST`). `Dddmp_cuddBddLoadCnf` (`dddmp/dddmpLoadCnf.c`) reads CNF back into BDDs. **What
goes wrong:** a stored CNF that is not equivalent to the BDD (a missing clause, a wrong sign) makes the
SAT solver answer a different question, with no visible error.

<a id="nanotrav"></a>
## nanotrav

**nanotrav** (`nanotrav/`) is a small test application shipped with CUDD. It reads a circuit in a subset
of the BLIF format (parser in `nanotrav/bnet.c`), builds BDDs for its outputs and, with `-trav`, computes
the reachable states of the circuit. It is a sanity check of the installation and is run by [make
check](#make-check) on example circuits. Its bugs rarely affect library users, but it shows which library
paths a realistic program uses.

<a id="mtr"></a>
## MTR: multiway trees

**MTR** (`mtr/`) is a small library of trees whose nodes can have any number of children. CUDD stores the
[variable group](#variable-groups) tree with it: each tree node records the first variable of its group
(`low`), the `size`, and flags such as `MTR_FIXED` (`mtr/mtrGroup.c`). **What goes wrong:** a malformed
tree (overlapping or duplicate groups, a wrong first variable) breaks the group constraints during
reordering, and can even make group sifting loop forever.

<a id="st"></a>
## st: symbol tables

**st** (`st/st.c`) is a general-purpose chained hash table ("symbol table") with user-supplied hash and
compare functions. CUDD uses it to map nodes to numbers or other data, for example when exporting
diagrams (`cudd/cuddExport.c`) and in dddmp; nanotrav uses it to look up signal names. **What goes
wrong:** a hash function that can return a negative bucket number (such as `st_strhash` for some strings)
makes the table read or write before the start of its bucket array.

<a id="cpp-wrapper"></a>
## The C++ wrapper

`cplusplus/cuddObj.hh` and `cplusplus/cuddObj.cc` provide the classes `Cudd` (the manager), `BDD`, `ADD`
and `ZDD`. Objects take a reference (`Cudd_Ref`) when created or copied and release it
(`Cudd_RecursiveDeref`) when destroyed, so C++ users never count references by hand. Operators make code
read naturally (for BDDs `f * g` or `f & g` is AND, `f + g` or `f | g` is OR). Errors go to a handler, by
default `defaultError`, which throws `std::logic_error`. **What goes wrong:** a method that passes the
wrong arguments to the C function, does not check for a NULL result, or reports an error that did not
happen gives wrong results or crashes behind an otherwise safe interface.

<a id="failure-paths"></a>
## Failure paths: out of memory, limits, timeouts, termination

Most CUDD functions return NULL (or a special value such as `CUDD_OUT_OF_MEM`, -1) when they fail, and
record why: `Cudd_ReadErrorCode(dd)` returns `CUDD_NO_ERROR`, `CUDD_MEMORY_OUT` (`malloc` failed),
`CUDD_TOO_MANY_NODES` (limit from `Cudd_SetMaxLive`), `CUDD_MAX_MEM_EXCEEDED` (limit from
`Cudd_SetMaxMemory`), `CUDD_TIMEOUT_EXPIRED` (limit from `Cudd_SetTimeLimit`), `CUDD_TERMINATION` (a
callback registered with `Cudd_RegisterTerminationCallback` asked to stop), `CUDD_INVALID_ARG` or
`CUDD_INTERNAL_ERROR`. Model checkers rely on this to give up gracefully on a hard sub-problem and try
something else, so the manager must stay consistent and usable after a failure.

When a recursive step fails, every level of the recursion must release the intermediate results it holds
and return NULL. Tests rarely run these paths, so they hide bugs: leaked references, counters increased
before an allocation that then failed, a NULL used as a node (crash), or a failure reported with
`CUDD_NO_ERROR`. The reports reach them with node, memory or time limits, callbacks, or by making
`malloc` fail on purpose (`-Wl,--wrap=malloc`). By default the allocator in `util/safe_mem.c` exits the
process when `malloc` fails; CUDD swaps in its own handler around many of its allocations (see
`Cudd_RegisterOutOfMemoryCallback`) so that it can return NULL instead.

<a id="undefined-behaviour-and-sanitizers"></a>
## Undefined behaviour and sanitizers

In C, **undefined behaviour** (UB) means the language standard puts no requirement on what happens:
out-of-bounds access, use of freed memory, reading an uninitialised variable, signed integer overflow,
misaligned access, converting a too-large double to an integer. The program may seem to work, give a
wrong answer or crash, depending on compiler, optimisation level and machine; so code that "works" today
can still be a bug. **Sanitizers** are compiler options that add run-time checks and report UB:
- **ASan** (AddressSanitizer, `-fsanitize=address`) finds out-of-bounds accesses, use-after-free and,
  with LeakSanitizer, memory leaks;
- **UBSan** (UndefinedBehaviorSanitizer, `-fsanitize=undefined`) finds misaligned accesses (for example a
  [complemented pointer](#complement-edges) used as a real one), signed overflow, invalid shifts and
  out-of-range float-to-integer conversions.

**Valgrind**, a separate tool, runs an unmodified program and also detects uninitialised reads. Evidence
such as "reproduced (UBSan)" means the problem is invisible in a plain build.

<a id="make-check"></a>
## `make check`: CUDD's own test suite

CUDD 3.0.0 builds with autotools: `./configure && make && make check`. `make check` runs six test scripts
(for `cudd`, `mtr`, `st`, `dddmp`, `nanotrav` and the C++ wrapper). They run test programs such as
`cudd/testcudd`, `dddmp/testdddmp` and `nanotrav/nanotrav`, and compare their output with saved reference
outputs (`*.out` files) after filtering out timings and addresses. On an unpatched build all 30 tests
pass. The reports use it as a regression check: "Patch tested: yes" means the patched library still
passes `make check`. A fix that changes a reference output must update that `*.out` file too.

<a id="how-to-read-a-report"></a>
## How to read a report

Each report `CD-NNN.md` starts with a table. **Affects** gives the file, line and function. **Kind** is
the type of defect (wrong result, crash, memory leak, undefined behaviour, misleading documentation,
...). **Severity** is the authors' estimate (high, medium, low): the high ones are wrong results,
crashes, memory corruption or reference-count corruption; low ones are rare, harmless in practice, or
documentation issues. **Evidence** says how it was confirmed: "reproduced" (plain build, sanitizer,
valgrind or injected allocation failures) or "source reading" only. **Patch tested** says whether the fix
was checked with the reproducer and [make check](#make-check). **Related** lists reports with the same
pattern or touching the same code.

Then come **In plain words** (for non-experts), **Summary** (for maintainers), **Steps to reproduce** (a
standalone C program and its build command), **Expected** and **Actual behaviour** (addresses replaced by
`0x…`), **Analysis** (the root cause, quoting the source) and **Suggested fix** (a diff against CUDD
3.0.0, or options when the fix needs a design decision).

A reproducer usually creates a manager (`Cudd_Init`), builds a few small diagrams, calls the faulty
function, prints the result, and may check the manager with `Cudd_DebugCheck`, `Cudd_CheckKeys` or
`Cudd_CheckZeroRef` before `Cudd_Quit`. Read "In plain words" first, then the Summary.
