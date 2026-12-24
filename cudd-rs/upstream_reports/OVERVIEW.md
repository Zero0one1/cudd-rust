# What is wrong in CUDD, and how to fix it: an overview

This page groups all our bug reports about CUDD by **cause**. Most of them are one of about 20 mistakes, made in different
places. If you understand the mistake, you understand all the reports in its group.

Each group starts with the idea in plain words. The table below it gives one line per report: what happens, and the
fix. The report itself has a program that shows the problem, the analysis, and usually a tested patch.

**Status:** drafts, nothing has been sent to the CUDD maintainers. **Versions:** the reports are about the current development
version, CUDD 4.0.0 (branch `4.0.0`, d1857bf), and the dddmp repository. Nearly all problems are also in the last
official release, 3.0.0. The exact list is in [README.md](README.md).

## The five ideas you need

CUDD stores true/false functions as diagrams of small **nodes**. ([PRIMER.md](PRIMER.md) explains all this slowly.)

1. **Sharing.** The same node is never stored twice. So two functions are equal exactly when their addresses are equal.
   Users rely on this.
2. **Cache.** CUDD remembers "operation + operands → result" and reuses old answers.
3. **Counting.** Each node counts who uses it. A node that nobody uses may be freed by the *garbage collection*.
   Count too low: a node in use is freed. Count too high: a memory leak.
4. **Order.** Each variable has a fixed number (*index*) and a changeable position (*level*). *Reordering* moves the
   variables to make the diagrams smaller. It can start by itself in the middle of an operation.
5. **NULL.** An operation returns NULL when it can't finish: no memory, time limit, or a reordering that forces it to
   start again.

## The groups at a glance

| Part | Group | In one sentence | Usual fix |
|---|---|---|---|
| A | [1. The cache forgets part of the question](#g1) | Two different questions get the same cached answer. | put the missing part into the key |
| A | [2. The same number stored twice](#g2) | Equal constants get different addresses. | don't create or cut off constants by hand |
| A | [3. Wrong use counts](#g3) | A later garbage collection stops the program. | take the reference earlier |
| A | [4. The order changes in the middle](#g4) | An operation goes on with old positions after a reordering. | start again, or switch reordering off |
| B | [5. A failure is not noticed](#g5) | NULL or a refusal is ignored, then a crash. | check it |
| B | [6. Leaks when an operation stops early](#g6) | Finished parts are not given back. | release them |
| C | [7. The wrong number as an index](#g7) | Index, level and position are mixed up. | use the right one |
| C | [8. Linear sifting](#g8) | A special reordering changes what a variable means. | needs a decision |
| C | [9. Groups of variables](#g9) | Reordering never ends, or breaks a group. | keep the group tree up to date |
| C | [10. Other reordering problems](#g10) | Crash, bad order, wrong statistics. | various |
| D | [11. Special inputs](#g11) | Empty, constant or zero input is not handled. | an extra test at the start |
| D | [12. Numbers that don't fit](#g12) | Overflow, NaN, too large shifts. | wider or checked arithmetic |
| D | [13. Arguments that nobody checks](#g13) | A wrong argument crashes instead of giving an error. | check it, return an error |
| E | [14. Memory mistakes](#g14) | Buffer too small, memory used after it was freed. | one or two lines |
| E | [15. Slips in the logic](#g15) | A wrong variable, sign or test. | one or two lines |
| E | [16. Saving and loading files](#g16) | Files are written wrongly or trusted blindly. | check what is read |
| E | [17. The C++ classes](#g17) | Wrong argument, missing case. | a few lines |
| E | [18. nanotrav and the test programs](#g18) | The library is not affected. | a few lines |
| E | [19. The documentation says something else](#g19) | The code is fine, the text is wrong. | change the text |
| E | [20. Building and installing](#g20) | Missing headers or libraries. | build files |

## If you only fix a few

These have severity *high*: normal programs can meet them, and the result is a wrong answer or a crash. Most patches are
small.

| Report | Who meets it | Lines added by the patch |
|---|---|---:|
| [CD-004](CD-004.md) | anybody who counts solutions of BDDs and also uses ADD constants | 17 |
| [CD-029](CD-029.md) | callers of `Cudd_FindTwoLiteralClauses` after a reordering | 9 |
| [CD-045](CD-045.md) | `Cudd_addApply` with automatic reordering or with limits | 4 |
| [CD-046](CD-046.md) | callers of `Cudd_addNonSimCompose` | 5 |
| [CD-049](CD-049.md) | two matrix products with the same matrices and different variables | 22 |
| [CD-050](CD-050.md) | rounding the same ADD to different numbers of digits | 19 |
| [CD-051](CD-051.md) | comparing the same ADDs with different tolerances | 83 |
| [CD-061](CD-061.md) | ZDD division and products, with ordinary input | 2 |
| [CD-062](CD-062.md) | the same ZDD inclusion test made twice | 5 |
| [CD-063](CD-063.md) | a ZDD difference followed by an inclusion test | 5 |
| [CD-064](CD-064.md) | anybody who creates ZDD variables after a ZDD reordering | 2 |
| [CD-075](CD-075.md) | exact reordering | 5 |
| [CD-077](CD-077.md) | linear sifting of ZDDs | 11 |
| [CD-095](CD-095.md) | saving with dddmp while other ADD constants exist | 121 |
| [CD-097](CD-097.md) | loading many binary dddmp files | 2 |

---

# Part A. Normal programs can get wrong answers

<a id="g1"></a>
## 1. The cache forgets part of the question

The [cache](PRIMER.md#computed-table) stores the result of an operation under a *key*. The key must contain everything
that the result depends on. Some functions leave something out.

**Example.** `Cudd_addRoundOff(f, N)` rounds the numbers in `f` to `N` digits. The key contains `f` but not `N`. Round to 1
digit first, then to 3 digits: the second call finds the first answer and returns numbers with 1 digit.

**Fix.** Put the missing part into the key. If it is a number, store it as a constant node and use that as an operand.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-049](CD-049.md) | **high** | Matrix product: the variables that are summed over are missing in the key. A second product with other variables returns the first result. | add their cube as third operand |
| [CD-050](CD-050.md) | **high** | Rounding: the number of digits is missing. | add it as a constant node |
| [CD-051](CD-051.md) | **high** | Comparing with a tolerance: the tolerance is missing. | add it as a constant node |
| [CD-062](CD-062.md) | **high** | A test ("is A inside B?") and the set difference share one key. The marker "not constant" is then read as a node: crash. | give the test its own key |
| [CD-063](CD-063.md) | **high** | The same shared key, other direction: the test revives a node that nobody owns, and a later collection stops the program. | same patch as CD-062 |
| [CD-054](CD-054.md) | low | Stored under one key, searched under another: the cache never helps. Only slower. | use the same key twice |
| [CD-151](CD-151.md) | low | A small private table is searched with one hash function and rebuilt with another, so entries are lost when it grows. Only slower. | use the same hash |

<a id="g2"></a>
## 2. The same number stored twice

"Same function, same address" also holds for [constants](PRIMER.md#constants): there should be one node for 0, one for 2.5, and
so on. If a second node for the same number appears, comparisons by address say "different" for equal functions.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-004](CD-004.md) | **high** | Counting solutions stores tiny helper numbers in the table of constants. A later request for 0 can return one of them. | keep the helper numbers in a private table |
| [CD-095](CD-095.md) | **high** | Saving a file with dddmp uses a field of the constants for its own notes and so cuts the lists of the table. Constants get lost and are created again. | take the constants out first, put them back afterwards |
| [CD-060](CD-060.md) | low | NaN ("not a number") is not equal to itself, so each NaN gets a new node. | map all NaNs to one |

<a id="g3"></a>
## 3. Wrong use counts

A [count](PRIMER.md#reference-counting) that is wrong by one does nothing at first. Much later, a garbage collection
notices that the numbers don't match and calls `abort()`, far away from the cause.

**Typical mistake.** Code has a result in its hands without a reference, then releases something else, and that release
frees or "kills" the result.

**Fix.** Take a reference on the result first, release the other things afterwards.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-061](CD-061.md) | **high** | ZDD division and product: one half is not protected while the other half is computed. | add a reference (2 lines) |
| [CD-097](CD-097.md) | **high** | Each load of a binary file takes one reference too few on the constant 1. After enough loads the program stops. | add the reference (2 lines) |
| [CD-096](CD-096.md) | medium | Loading an ADD that contains a plain variable leaves that node marked as dead. | reference the result first |
| [CD-098](CD-098.md) | medium | Loading a CNF file with several functions mixes up their parts and releases some twice. | correct the ranges and references |

<a id="g4"></a>
## 4. The order changes in the middle

With automatic [reordering](PRIMER.md#dynamic-reordering), the order of the variables can change *inside* an operation. CUDD
has a clean way for this: the inner function returns NULL, and the outer function starts again with the new order. The
functions below miss it. They read positions or children before the change and use them after it.

**Typical mistake.** An inner step calls a *public* function, such as `Cudd_addApply`. A public function hides the
reordering: it starts itself again and reports success. So the caller never learns that its own values are old.

**Fix.** Call the internal version (`cudd…Recur`) and pass its NULL on; or switch automatic reordering off for the call.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-165](CD-165.md) | medium | `Cudd_addOuterSum`: wrong matrix or crash. | internal function, pass NULL on |
| [CD-166](CD-166.md) | medium | `Cudd_bddMakePrime`: NULL, a cube that is not the shortest, or a crash. | switch reordering off for the call |
| [CD-150](CD-150.md) | medium | `Cudd_DumpDDcal`: two nodes get the same name in the file. | do the step that can reorder first |
| [CD-065](CD-065.md) | medium | `Cudd_zddIthVar`: part of the work is done before the "start again" loop. | move it into the loop |
| [CD-035](CD-035.md) | medium | `Cudd_bddCharToVect`: after a reordering it releases the wrong entries of its result. | release the right ones |

---

# Part B. When something fails

<a id="g5"></a>
## 5. A failure is not noticed

Operations can fail: memory is full, a time limit is over, a callback says stop. See
[failure paths](PRIMER.md#failure-paths). Then NULL comes back and must be checked before it is used. These places are
rarely tested, because failures are rare.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-045](CD-045.md) | **high** | `Cudd_addApply` with minus (reordering on), or with any operator when memory is short: crash. | handle NULL from the operator |
| [CD-087](CD-087.md) | medium | The garbage collection before a reordering is refused (time is over, or a callback says no). Reordering starts anyway and destroys the tables. | check for dead nodes, give up |
| [CD-044](CD-044.md) | medium | Six functions handle NULL wrongly. One of them, splitting a function into two factors, corrupts the tables or crashes as soon as an automatic reordering starts inside it. | correct the checks and the clean-up |
| [CD-044-dddmp](CD-044-dddmp.md) | medium | The same while loading a file. | add the checks |
| [CD-103](CD-103.md) | medium | A write error (full disk) is compared with the wrong value and never seen. Nodes stay outside the table. | compare with the right value, repair the table |
| [CD-156](CD-156.md) | medium | Failed CNF load: it frees the caller's variable instead of its own memory. | don't free it; give back the finished parts |
| [CD-012](CD-012.md) | medium | With fewer than 10 nodes in use, a reordering is announced but does nothing. The operation returns NULL without a reason. | don't announce it |
| [CD-003](CD-003.md) | medium | A counter is raised before the memory is there, and not lowered when it is not. | raise it afterwards |
| [CD-171](CD-171.md) | medium | `Cudd_bddIthVar` creates many variables and fails halfway. It removes them but still counts them, and the next garbage collection stops the program. | lower the two counters |
| [CD-088](CD-088.md) | low | Memory runs out in the middle of a variable swap: half of the nodes are changed. | needs a decision: reserve memory first |
| [CD-157](CD-157.md) | low | Showing a binary file: after an error the files stay open. | close them in one place |

<a id="g6"></a>
## 6. Leaks when an operation stops early

An operation computes A, then B. If B fails, A must be given back. The result is correct when the operation is repeated, but the
nodes of A are never freed. With automatic reordering this is not rare, because each reordering makes the running
operation stop and start again.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-040](CD-040.md) | medium | `Cudd_SplitSet` takes one reference too many, even without a failure. | return the result unreferenced |
| [CD-058](CD-058.md) | medium | Renaming variables in ADDs. | release both halves |
| [CD-126](CD-126.md) | medium | Solving equations. | release the finished solutions |
| [CD-071](CD-071.md) | low | ZDD division. | release the first part |
| [CD-059](CD-059.md) | low | `Cudd_addTimesPlus`. | release the cube |
| [CD-144](CD-144.md) | low | `Cudd_bddConstrainDecomp`. | release the finished parts |
| [CD-145](CD-145.md) | low | `Cudd_addNonSimCompose`. | release the cube |
| [CD-149](CD-149.md) | low | `Cudd_addResidue`. | release the variable |

---

# Part C. The order of the variables

<a id="g7"></a>
## 7. The wrong number as an index

A variable has an *index* (its name) and a *level* (its place in the [order](PRIMER.md#variable-order)). At the start both
are the same number, so mixing them up does no harm in simple tests. After the first reordering they differ, and the
code reads the wrong entry of an array. The same happens with "position in my list" and "number of the variable".

**Fix.** Translate with `perm[]` or `invperm[]`, or use the number that the array was built with.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-029](CD-029.md) | **high** | Finding two-literal clauses: reads past the end of its arrays after a reordering. Crash. | compare levels, not indices |
| [CD-030](CD-030.md) | low | The same function then also misses clauses. | patch includes CD-029 |
| [CD-064](CD-064.md) | **high** | `Cudd_zddIthVar`: compares an index with a level. Wrong result or crash after a ZDD reordering. | compare the level |
| [CD-033](CD-033.md) | medium | `Cudd_SubsetWithMaskVars`: weights stored by position, read by variable. | one numbering |
| [CD-109](CD-109.md) | medium | Writing CNF: a node is taken for a constant because its number is 1. Clauses are missing. | look at the node, not at the number |
| [CD-099](CD-099.md) | medium | Loading functions by name: the names are ignored, the file order is used. | use the right counter |
| [CD-100](CD-100.md) | medium | Loading with extra variable numbers works only if they equal the normal ones. | build the translation table completely |
| [CD-105](CD-105.md) | medium | Saving without a function name writes to the wrong place in memory. | use the right counter |
| [CD-106](CD-106.md) | medium | Loading one function from a CNF file with several: reads outside the array. | a pair of brackets |
| [CD-130](CD-130.md) | medium | When BDDs follow the ZDD order, the place of a group is computed from one variable that may have moved inside the group. | use all variables of the group |
| [CD-070](CD-070.md) | medium | ZDD covers need the two halves of a pair in a certain order, but nothing checks this. | needs a decision |
| [CD-084](CD-084.md) | low | Random reordering forgets to add the start of the range, and moves variables out of their group. | add it |
| [CD-162](CD-162.md) | low | Exact reordering compares two numbers with different starting points. It misses a shortcut: only slower, up to 26 times in our example. | add the start of the range |

<a id="g8"></a>
## 8. Linear sifting

`CUDD_REORDER_LINEAR` is a special reordering. It also replaces a variable by a combination of two variables, for example `x`
by `x XOR y`. After that, "variable 3" in the diagram is not variable 3 any more. Large parts of the library don't know this.

**Fix.** Mostly a decision for the maintainers: forbid some calls afterwards, or keep the plain variables separately.
Until then: **don't use the linear methods if you use other functions afterwards.**

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-077](CD-077.md) | **high** | Accepted for ZDDs, where the method is not defined: all ZDDs change their meaning. | refuse it, or use plain sifting |
| [CD-086](CD-086.md) | medium | "Exists x", composition, cofactors and others silently return wrong functions, or lose nodes, so that a later garbage collection stops the program. Also false leak reports, and valid arguments refused. | needs a decision: refuse the calls, or say so in the text |
| [CD-164](CD-164.md) | medium | Subsets, supersets and decompositions are wrong functions; one call crashes. | build the nodes directly, without the variables |
| [CD-136](CD-136.md) | low | A counter drifts, so later reorderings decide on wrong sizes. | needs a decision |

<a id="g9"></a>
## 9. Groups of variables

Users can tie variables together, so that reordering keeps them next to each other. CUDD stores these
[groups](PRIMER.md#variable-groups) in a tree that must match the current order. When it doesn't, or when a group
contains places without a variable, loops run forever or groups fall apart.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-081](CD-081.md) | medium | Setting a ZDD order by hand ignores the groups. The next sifting never ends. | do what the BDD version does |
| [CD-082](CD-082.md) | medium | ZDD sifting moves groups but does not update the tree. A new group then makes it run forever. | update the tree |
| [CD-085](CD-085.md) | medium | ZDD symmetric sifting uses old entries of a list: broken groups or endless loop. | use only the current entries |
| [CD-132](CD-132.md) | medium | Random, annealing and genetic reordering never end on a group with one real variable. | return at once |
| [CD-072](CD-072.md) | medium | Setting an order by hand reads memory that was never set, if a group is longer than the list of variables. | treat missing places as fixed |
| [CD-073](CD-073.md) | low | Window reordering on one variable calls itself forever. | return at once |
| [CD-089](CD-089.md) | low | Building a group with the low-level function makes sifting run forever. | document the right function |
| [CD-129](CD-129.md) | low | Making the same group twice gives a group inside a group; the text promises the old one. | needs a decision |
| [CD-019](CD-019.md) | low | A group that overlaps its neighbour is accepted. | test the right neighbour |
| [CD-016](CD-016.md) | low | Searching for a group behind the last one crashes. | check for the end of the list |
| [CD-134](CD-134.md) | low | Setting the tree that is already set frees it first. | free only a different tree |
| [CD-147](CD-147.md) | low | The partner variable for "lazy" sifting is not checked: reads outside the array. | check it |

<a id="g10"></a>
## 10. Other reordering problems

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-075](CD-075.md) | **high** | Exact reordering ("the best order") returns orders that are not the best. In 4.0.0 it also writes outside its memory. | drop the faulty shortcut |
| [CD-074](CD-074.md) | medium | Genetic reordering reads past its table if there are few candidates. | stop at the right place |
| [CD-133](CD-133.md) | low | Exact reordering of 29 or more variables: the size of a table overflows. | compute in a larger type |
| [CD-080](CD-080.md) | medium | After a ZDD reordering, CUDD can believe that it uses many GB more than it does (206 GB in the test program). | subtract in a signed type |
| [CD-083](CD-083.md) | low | ZDDs should follow the BDD order, sometimes don't, and success is reported. | fill the blocks directly |
| [CD-078](CD-078.md) | low | The limit on the number of reorderings is ignored for ZDDs. | test it there too |
| [CD-079](CD-079.md) | low | Setting the BDD order by hand does not move the ZDDs along. | needs a decision |

---

# Part D. Unusual input

<a id="g11"></a>
## 11. Special inputs

The empty set, the constants 0 and 1, "no variables": most algorithms need an extra line for them, and it is missing here.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-025](CD-025.md) | medium | `x - y >= c` for numbers with 0 bits gives the wrong constant. | compare with 0 correctly |
| [CD-031](CD-031.md) | medium | Counting per variable for a constant: reads past an array with one entry. | right size |
| [CD-032](CD-032.md) | medium | `NPAnd(f, f)` returns 1 instead of f. | return f |
| [CD-039](CD-039.md) | medium | Choosing more elements than a set has: endless recursion. | return NULL |
| [CD-066](CD-066.md) | medium | Dividing by the empty ZDD: huge allocation or crash. | return an error |
| [CD-067](CD-067.md) | low | An impossible lower/upper bound ends the whole program with `exit(1)`. | return an error |
| [CD-021](CD-021.md) | low | The number of solutions of "false" is tiny instead of 0. | return 0 |
| [CD-135](CD-135.md) | low | The same count for functions with a 0 leaf stops debug builds. | treat 0 separately |
| [CD-036](CD-036.md) | low | Decomposing "false" gives parts whose product is "true". | return "false" |
| [CD-037](CD-037.md) | low | The largest prime of "false" is "true". | return "false" |
| [CD-053](CD-053.md) | low | Evaluating at 0 with a constant returns the constant, not the background value. | test for 0 first |
| [CD-069](CD-069.md) | low | Building ZDD variables without BDD variables reads memory that was never set. | skip that step |
| [CD-091](CD-091.md) | low | Very small size limit: internal error and a leak. | return the empty result |
| [CD-108](CD-108.md) | low | Saving "true" and "false" as CNF writes the same broken file. | write them the usual way |

<a id="g12"></a>
## 12. Numbers that don't fit

A computer number has a limited range. Shifting by 31 bits, adding 1 to the largest number, or turning infinity
into an `int` gives garbage, or is *undefined* in C, so that anything may happen.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-027](CD-027.md) | medium | Comparing 31-bit numbers: `1 << 31` overflows, all results are wrong. | compute in a wider type |
| [CD-026](CD-026.md) | low | The same functions shift by negative amounts. | the same |
| [CD-006](CD-006.md) | medium | Limit "as large as possible" + 1 becomes a very small limit, and the operation fails. | stop at the maximum |
| [CD-056](CD-056.md) | medium | Matrix file with one column: shift by −1, wrong matrix. | use at least one variable |
| [CD-023](CD-023.md) | low | Dividing big numbers goes through `double`: wrong digits. | exact 64-bit division |
| [CD-128](CD-128.md) | low | 9999999 is printed as "e+06": the leading 1 is lost in rounding. | print the carried digit |
| [CD-011](CD-011.md) | low | `Cudd_Prime` is wrong for 2 and for very large numbers. | handle 2, avoid the overflow |
| [CD-014](CD-014.md) | low | A hash value can become negative and is used as an index. | unsigned arithmetic |
| [CD-020](CD-020.md) | low | Printing NaN, infinity or tiny numbers crashes. | check for a missing exponent |
| [CD-022](CD-022.md) | low | Printing with 0 digits reads outside the array. | print at least 1 digit |
| [CD-028](CD-028.md) | low | Distance to an empty set: 2³¹ does not fit into `int`. | test first |
| [CD-055](CD-055.md) | low | Bits of infinity or NaN. | check the range |
| [CD-057](CD-057.md) | low | Matrix files with negative sizes are accepted. | refuse them |
| [CD-152](CD-152.md) | low | Extended numbers: very small values (below 10⁻³⁰⁸) are wrong by a large factor. | treat them separately |
| [CD-153](CD-153.md) | low | Extended numbers: only one of the two kinds of NaN is recognised. | use `isnan` |

<a id="g13"></a>
## 13. Arguments that nobody checks

A wrong argument is a mistake of the caller. But an error message helps, and a crash or a silent wrong answer does not.
A frequent case is a [negated edge](PRIMER.md#complement-edges): its address has a mark in the last bit, so reading from
it without removing the mark reads the wrong bytes.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-024](CD-024.md) | medium | Negated list of variables in `Cudd_bddAndAbstract` and `Cudd_SolveEqn`: crash. | refuse it |
| [CD-001](CD-001.md) | low | Negated variable in `Cudd_bddIsVar`. | remove the mark first |
| [CD-002](CD-002.md) | low | Negated variable in `Cudd_bddVarIsDependent`: crash. | remove the mark, or refuse it |
| [CD-154](CD-154.md) | low | `Cudd_addResidue`: the test uses "and" where it needs "or". Division by zero or crash. | one character: `&&` → `||` |
| [CD-146](CD-146.md) | low | "If f then g else h" where f is a number other than 0 and 1: crash. | refuse it |
| [CD-123](CD-123.md) | low | Number of variables given too small: writes outside the array. | use the real number |
| [CD-127](CD-127.md) | low | Constants or too many entries in a list of variables: crash. | check the list |

---

# Part E. Everything else

<a id="g14"></a>
## 14. Memory mistakes

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-046](CD-046.md) | **high** | Substituting several variables at once writes outside its vectors. This is a normal call. | make the vectors large enough |
| [CD-017](CD-017.md) | medium | Reading a group file: a long word overflows a 33-byte buffer. | limit the length when reading |
| [CD-015](CD-015.md) | low | Deleting from a certain kind of hash table frees an entry that is still linked. CUDD itself never uses this kind. | update the link |
| [CD-005](CD-005.md) | low | An internal clean-up function releases variables before it knows that it can finish. | check first |
| [CD-125](CD-125.md) | low | A user field is not set to NULL at the start. | set it |
| [CD-155](CD-155.md) | low | The consistency checker crashes when the bad node is a constant or belongs to a ZDD. | search the right tables, stop at the last variable |

<a id="g15"></a>
## 15. Slips in the logic

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-047](CD-047.md) | medium | Substituting several variables is wrong if one replacement contains another replaced variable. | do such cases one by one |
| [CD-048](CD-048.md) | medium | `Cudd_addResidue` ignores the option for negative numbers. | use the option before the first layer |
| [CD-041](CD-041.md) | medium | The smallest distance between two sets can be too small, because cut-off values are remembered as exact. | remember only exact values |
| [CD-090](CD-090.md) | medium | "Never larger than the limit" is not kept by the short-path subsets. | repeat with a smaller limit, or change the text |
| [CD-043](CD-043.md) | low | A mark is set where it should be flipped: estimates are too high. | flip it |
| [CD-092](CD-092.md) | low | A test looks at the manager instead of the node. No effect today. | test the node |
| [CD-093](CD-093.md) | low | A formula is printed with `(` where `)` belongs. | one character |
| [CD-094](CD-094.md) | low | The order of lines in a drawing file depends on addresses and changes from run to run. | needs a decision |

<a id="g16"></a>
## 16. Saving and loading files (dddmp)

[dddmp](PRIMER.md#dddmp) writes diagrams to files and reads them back. The loader trusts the file: it uses numbers from it as
array positions without a check. A damaged file, or one from somebody else, can crash the program. More
dddmp reports are in groups 2, 3, 5 and 7, where the cause is a general one.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-107](CD-107.md) | medium | Numbers of nodes, variables and functions are not checked. | check each one |
| [CD-168](CD-168.md) | medium | A list that comes before its length in the file is read with length 0 and used with the real length. | one checked reader for all lengths |
| [CD-170](CD-170.md) | medium | A word of 500 or more letters overflows a buffer on the stack. dddmp can write such a file itself, if a variable has a very long name. | read names of any length |
| [CD-169](CD-169.md) | medium | The lists of variable numbers are not checked, or are missing. One valid kind of file crashes too. | check them once, before use |
| [CD-124](CD-124.md) | low | An unknown mode letter or a very long line crashes the loader. | check both |
| [CD-122](CD-122.md) | medium | Loading by position into a manager with fewer variables writes before the start of an array. | refuse it |
| [CD-104](CD-104.md) | low | Asking for names without giving names writes a file that can't be read. | fall back to numbers |
| [CD-167](CD-167.md) | medium | Generated names: from variable 10000 on they overflow a 10-byte buffer. After a reordering, two variables can get the same name. | larger buffer, one numbering |
| [CD-101](CD-101.md) | low | The written number of variables is too large. | count each once |
| [CD-102](CD-102.md) | low | Showing a binary file decodes it wrongly. | read it in the way it was written |
| [CD-110](CD-110.md) | low | One documented loading mode returns nothing and leaks. | return the clauses |

<a id="g17"></a>
## 17. The C++ classes

The [C++ layer](PRIMER.md#cpp-wrapper) calls the C functions. The C functions here are fine.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-112](CD-112.md) | medium | `Xeqy` for ADDs passes x twice: always wrong. | pass y |
| [CD-113](CD-113.md) | medium | Three kinds of functions can answer "not constant". C++ treats this marker as a node: crash. | needs a decision |
| [CD-115](CD-115.md) | low | `Hamming` always crashes: wrong kind of variables. | convert them |
| [CD-116](CD-116.md) | low | "No useful split" is reported as an error. | return the trivial split |
| [CD-114](CD-114.md) | low | `Read` copies y with the length of x. | use the length of y |

<a id="g18"></a>
## 18. nanotrav and the test programs

[nanotrav](PRIMER.md#nanotrav) is the example program that comes with CUDD. The library is not affected.

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-139](CD-139.md) | low | Drawing a circuit writes outside its array if an output is also stored in a latch. | skip duplicates |
| [CD-138](CD-138.md) | low | Shortest paths stop one round too early and report a "negative cycle". | one more round |
| [CD-117](CD-117.md) | low | Crash if an output is constant. | skip the drawing |
| [CD-118](CD-118.md) | low | Maximum flow with 1000 or more layers writes one entry too far. | one more entry |
| [CD-119](CD-119.md) | low | Crash if an option has no value. | check, print a message |
| [CD-141](CD-141.md) | low | Options from a file: the program name is not set. | set it |
| [CD-137](CD-137.md) | low | A short state file is accepted, and random memory is used. | refuse it |
| [CD-120](CD-120.md) | low | The order of parts depends on addresses, so runs differ. | order by position |
| [CD-140](CD-140.md) | low | Memory is cleared before the check that it exists. | check first |
| [CD-142](CD-142.md) | low | `testcudd`: three small problems in rare options. | a few lines |
| [CD-143](CD-143.md) | low | `testdddmp`: a mistyped range is used without a check. | check it |
| [CD-160](CD-160.md) | low | `testdddmp` cuts file names after 79 characters, so its tests fail in long directories. | longer buffer |

<a id="g19"></a>
## 19. The documentation says something else

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-008](CD-008.md) | low | `Cudd_bddVarIsBound`: the text describes the opposite answer. | change the text |
| [CD-007](CD-007.md) | low | Limits on the number of nodes are checked only now and then. | say so |
| [CD-009](CD-009.md) | low | "New variable at level n" beyond the end creates several variables. | create one, or say so |
| [CD-052](CD-052.md) | low | "At most the tolerance" is really "less than the tolerance". | change the text |
| [CD-034](CD-034.md) | low | Sizes of the parts and the case without variables are described wrongly. | change the text |
| [CD-038](CD-038.md) | low | The list of primes may contain superfluous ones. | change the text |
| [CD-068](CD-068.md) | low | ZDD sizes don't count the constants, BDD sizes do. | change the text |
| [CD-076](CD-076.md) | low | Symmetric sifting returns 1, not the number of symmetric variables. | change the text |
| [CD-010](CD-010.md) | low | Nothing is printed for the zero function. | say so |
| [CD-159](CD-159.md) | low | "Not constant" is a documented answer, but its name is not in the public header. | move it there |

<a id="g20"></a>
## 20. Building and installing

| Report | Severity | What happens | Fix |
|---|---|---|---|
| [CD-158](CD-158.md) | low | `mtr.h` and `epd.h` are not installed, so the functions for variable groups and one counting function can't be used from outside. | install both headers |
| [CUDD4-LIBM](CUDD4-LIBM.md) | medium | Only 4.0.0: C programs that use the static library through CMake don't link, because the math library is not named. | name it |
| [DDDMP-BUILD](DDDMP-BUILD.md) | medium | dddmp: four problems, from missing headers to old test files. | four small patches |

---

## How the reports are made

- Each problem was reproduced with a small C program, on 4.0.0 and on 3.0.0. A few that can't be shown from outside are
  marked in the report.
- "Patch tested" in a report means: the program then behaves correctly, and the test suite of CUDD still passes.
- Where the right behaviour is a matter of taste, the report lists the options and names one.
- [README.md](README.md) has the full index with details; [PRIMER.md](PRIMER.md) explains the terms.
- This page is checked by `tools/check_overview.py`: each report appears exactly once, with the severity of the
  report.
