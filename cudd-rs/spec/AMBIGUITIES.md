# Ambiguities in the CUDD 3.0 documentation

Spots where the C documentation (doc comments in `src_c/cudd/*.c`, `cudd.h`) is vague,
contradictory or silent, as met while writing the executable spec (`spec/src/*.rs`). Each
entry gives the doc text (`file:line`), the issue, the choice the spec makes, and a status:

- **resolved from C code**: the C source settles the question; the spec follows it unless
  the C behaviour contradicts the doc (then the C behaviour is a *deviation*, listed in
  `REPORT.md`, and the spec keeps the documented meaning);
- **open**: neither the doc nor the code gives a usable answer (contradiction, undefined
  behaviour, or an unquantified word such as "small"); the spec accepts every reading or
  records the case under its own name.

IDs: `G-n` general conventions, `B-n` BDD core (`spec::bdd`), `U-n` BDD utilities and
generalized cofactors (`spec::bdd_util`), `A-n` ADD (`spec::add`), `Z-n` ZDD
(`spec::zdd`), `P-n` approximation, subsetting, clipping, decomposition (`spec::approx`),
`O-n` variable reordering and the order API (`spec::order`), `D-n` dddmp
(`spec::dddmp`), `I-n` printing and dumping (`spec::io`), `M-n` manager, limits, hooks,
parameters (`spec::mgr`), `X-n` the remaining documented functions: readers, daVinci,
zddPrintCover, reordering reports, dddmp prefix/BLIF/SMV, conversion, CNF array load
(`spec::extra`). Spec items reference these IDs in their doc comments.

Summary: G 3, B 23, U 28, A 27, Z 26, P 15, O 11, D 7, I 10, M 9, X 11 entries; 27 of them
are (at least partly) open.

## General conventions (`G-n`)

### G-1. Canonical representation
- Doc says: nothing global; sizes, paths and leaves are mentioned per function.
- Issue: node counts, path counts, "leaves" and node enumeration depend on the representation.
- Spec choice: CUDD's reduced ordered BDD with complement arcs (then-arcs regular) and a single constant node; ADDs without complement arcs; ZDDs with constants 0 and 1. The models compute sizes from truth tables under an explicit variable order.
- Status: resolved from C code (`cuddInt.h`, `cuddUniqueInter`).

### G-2. Variables: index versus level
- Doc says: most functions speak of "variables" or "index"; a few speak of "level" or "top".
- Issue: results that depend on the order are ambiguous unless index and level are distinguished.
- Spec choice: variables are identified by index; order-dependent items take `order[level] = index`. The harness uses the identity order (no reordering) unless a check shuffles explicitly (`bdd_transfer`).
- Status: resolved.

### G-3. NULL results
- Doc says: "NULL otherwise" / "NULL if unsuccessful" for nearly every function, without listing causes.
- Issue: when is NULL allowed?
- Spec choice: NULL is accepted only where the doc names a reason that applies to the small test sizes (invalid argument, explicit limits, documented special cases); memory exhaustion never happens at n <= 12, so a NULL anywhere else is a failure.
- Status: resolved (convention).

## BDD core operations (`spec::bdd`)

### B-1. Cudd_bddExistAbstract / UnivAbstract / XorExistAbstract / AndAbstract (+Limit), Cudd_SolveEqn: what a "cube" argument is
- Doc says: "Existentially abstracts all the variables in cube from f." (src_c/cudd/cuddBddAbs.c:91); "simultaneously abstracts the variables in cube" (src_c/cudd/cuddAndAbs.c:89-90); SolveEqn's `Y` is "the cube of the y variables" (src_c/cudd/cuddSolve.c:90-92 and parameter comment).
- Issue: silent on whether the cube must be *positive*, and on what happens for a cube with negative literals, a non-cube, or the constant 0. A cube `x1'` still names "the variables in cube".
- Spec choice: abstraction functions take the *set of variables* (`vars` bitmask); the harness passes the positive cube of that set. `bdd_abstract_cube_valid` states the validity condition (positive cube, constant 1 included).
- Status: resolved from C code for Exist/Univ/XorExist/ExistLimit: `bddCheckPositiveCube` (src_c/cudd/cuddBddAbs.c:726-738) rejects anything but a positive cube with `NULL` + `CUDD_INVALID_ARG` and the message "Can only abstract positive cubes" (cuddBddAbs.c:107-112 etc.); tested as `<op>/noncube`. **Open** for `Cudd_bddAndAbstract`, `Cudd_bddAndAbstractLimit` and `Cudd_SolveEqn`: they do not validate and dereference the complemented cube pointer (`manager->perm[cube->index]`, cuddAndAbs.c:228; `Y->index`/`Cudd_T(Y)` in cuddSolve.c:213-214) -> SIGSEGV for any cube whose BDD root is complemented (e.g. `x1'`, `x0·x1'`); SolveEqn with a non-cube `Y` returns a meaningless result. Undocumented precondition; ignored test `crash_and_abstract_negative_literal_cube` reproduces the crash in a child process.

### B-2. Cudd_bddIteConstant: when is DD_NON_CONSTANT returned
- Doc says: "a pointer to the resulting BDD (which may or may not be constant) or DD_NON_CONSTANT. ... No new nodes are created." (src_c/cudd/cuddBddIte.c:164-167)
- Issue: does not say when a (possibly non-constant) BDD is returned rather than DD_NON_CONSTANT, nor that DD_NON_CONSTANT means "the ITE is not constant". `DD_NON_CONSTANT` itself is only defined in `cuddInt.h:90` (`(DdNode *) 1`), not in `cudd.h`.
- Spec choice: relation `bdd_ite_constant_ok`: a returned BDD equals ITE(f,g,h); DD_NON_CONSTANT only if ITE(f,g,h) is not constant.
- Status: resolved from C code: the terminal cases return `g`, `h` or `g==h` unchanged (possibly non-constant; cuddBddIte.c:189-200); otherwise DD_NON_CONSTANT exactly when a cofactor result is non-constant or the two cofactor constants differ (cuddBddIte.c:252-262).

### B-3. *Limit variants (bddIteLimit, bddAndLimit, bddOrLimit, bddXnorLimit, bddExistAbstractLimit, bddAndAbstractLimit): meaning of `limit`
- Doc says: "NULL if the intermediate result blows up or more new nodes than `limit` are required." (src_c/cudd/cuddBddIte.c:337-339 and siblings)
- Issue: "new nodes required" is not observable without implementation knowledge; the doc reads as a hard bound.
- Spec choice: relation "NULL or exactly the unlimited result". The harness also requires success for `limit = 2^20` (no test computation over n <= 8 variables comes close to 2^20 new nodes) and, in `limit/uint_max`, for `limit = UINT_MAX` on 12-variable random functions.
- Status: resolved from C code: the bound is soft. `maxLive = live + limit` (e.g. cuddBddIte.c:356) is checked only in `cuddAllocNode` when the free list is empty (src_c/cudd/cuddTable.c:210-249), i.e. at chunk granularity (`DD_MEM_CHUNK` = 1022 nodes): with `limit = 0` a fresh manager returns non-NULL results needing hundreds of new nodes (observed: 200/200 random n=8 conjunctions, and a 221-node n=12 result). Not counted as a C bug (doc imprecision). However, the sum is computed in `unsigned int` and wraps for `limit` close to `UINT_MAX`, making `maxLive < live`: the function then returns NULL (`CUDD_TOO_MANY_NODES`) as soon as the free list is exhausted. That one *is* counted as a C deviation (see REPORT.md, D-B2).

### B-4. Cudd_bddIntersect: which function
- Doc says: "Returns a function included in the intersection of f and g. The function computed (if not zero) is a witness that the intersection is not empty." (src_c/cudd/cuddBddIte.c:268-271)
- Issue: no shape is promised (not necessarily a cube or a minterm); "if not zero" leaves implicit that it is zero exactly when the intersection is empty.
- Spec choice: `r <= f·g` and (`r = 0` iff `f·g = 0`).
- Status: resolved from the doc (the "iff" follows from "included in the intersection" plus "witness").

### B-5. Cudd_bddBooleanDiff: index outside the manager
- Doc says: "Computes the boolean difference of f with respect to the variable with index x." (src_c/cudd/cuddBddAbs.c:257-258)
- Issue: silent for `x >= Cudd_ReadSize`.
- Spec choice: 0 (f cannot depend on such a variable).
- Status: resolved from C code (cuddBddAbs.c:277: returns logical zero; no variable is created).

### B-6. Cudd_bddVarIsDependent: meaning of "dependent on others"
- Doc says: "Checks whether a variable is dependent on others in a function. ... 1 if the variable is dependent; 0 otherwise." (src_c/cudd/cuddBddAbs.c:294-299)
- Issue: "dependent on others" is undefined (functional dependency? support?).
- Spec choice: on the on-set of f, x_i is a function of the other variables: `f|x_i=1 · f|x_i=0 = 0`. Consequences: constant 0 -> 1, constant 1 -> 0, and a variable f does not depend on (f != 0) -> 0.
- Status: resolved from C code (cuddBddAbs.c:317-346: constant case `f == zero`; `Cudd_bddLeq(ft, Not(fe))` at the variable's level; conjunction over both cofactors above it).

### B-7. Cudd_Cofactor: invalid `g`
- Doc says: "g must be the BDD or the ADD of a cube." (src_c/cudd/cuddCof.c:93)
- Issue: behaviour for `g = 0` and for non-cubes not stated; "ADD of a cube" also allowed.
- Spec choice: defined only for cubes (`cofactor(f, &Cube)`); `g = 0` must give NULL (tested as `cofactor/zero`); non-cube unspecified.
- Status: resolved from C code for `g = 0` (cuddCof.c:108-112, "Invalid restriction 1"). Open for non-cubes: NULL with "Invalid restriction 2" when a node with two non-zero children is reached (cuddCof.c:305-314), but if `f` becomes constant first the recursion returns `f` without noticing (cuddCof.c:264), e.g. `Cudd_Cofactor(x0, x1+x2)` returns `x0`.

### B-8. Cudd_VarsAreSymmetric: kind of symmetry, out-of-range indices
- Doc says: "Checks whether two variables are symmetric in a BDD." (src_c/cudd/cuddCof.c:165)
- Issue: classical (non-equivalence) vs equivalence symmetry not stated; indices >= number of variables not mentioned.
- Spec choice: classical symmetry `f|x_i=1,x_j=0 = f|x_i=0,x_j=1`; an index outside the manager is a variable f does not depend on; `i == j` -> 1.
- Status: resolved from C code (cuddCof.c:182-208 and `ddVarsAreSymmetricBetween`, which compares the (1,0) and (0,1) cofactors).

### B-9. Cudd_bddCompose: index outside the manager
- Doc says: "v is the index of the variable to be substituted." (src_c/cudd/cuddCompose.c:104)
- Issue: silent for invalid `v`.
- Spec choice: NULL (tested as `bdd_compose/out_of_range`).
- Status: resolved from C code (cuddCompose.c:125: `if (v < 0 || v >= dd->size) return(NULL)`; no error code is set).

### B-10. Cudd_SetVarMap / Cudd_bddVarMap: direction of the map
- Doc says: "Registers with the manager a variable mapping described by two sets of variables. ... A typical use of this function is to swap two sets of variables. ... The two sets of variables are normally disjoint, but this restriction is not imposeded by the function." (src_c/cudd/cuddCompose.c:321-322, 356-366)
- Issue: "mapping described by two sets" could mean x -> y only, or a swap x <-> y; for overlapping sets the result depends on the update order.
- Spec choice: swap; `map[x[k]] = y[k]; map[y[k]] = x[k]` applied for k = 0.. in order (later pairs override), identity elsewhere; `bdd_var_map` = simultaneous substitution by this map (also when it is not a permutation).
- Status: resolved from C code (cuddCompose.c:403-406). (Also: `Cudd_bddVarMap` returns NULL when no map is registered, cuddCompose.c:339.)

### B-11. Cudd_bddAdjPermuteX: what "rearranges" means
- Doc says: "Rearranges a set of variables in the BDD B. The size of the set is given by n. This procedure is intended for the `randomization' of the priority functions." (src_c/cudd/cuddCompose.c:461-464)
- Issue: no semantics given at all.
- Spec choice: swaps `x[3k]` and `x[3k+1]` for every k with `3k+2 < n` (i.e. it assumes the x[0] y[0] z[0] x[1] ... interleaving of the priority functions); `x[3k+2]` and a trailing incomplete triple are untouched.
- Status: resolved from C code (cuddCompose.c:491: `for (i = 0; i < n-2; i += 3)` swapping `x[i]`, `x[i+1]`).

### B-12. Cudd_FindEssential vs Cudd_bddIsVarEssential on the constant 0
- Doc says: "Returns the cube of the essential variables. A positive literal means that the variable must be set to 1 for the function to be 1." (src_c/cudd/cuddEssent.c:161-163); IsVarEssential: "Returns 1 if phase == 1 and f-->x_id" (cuddEssent.c:196-197).
- Issue: for f = 0 every literal is vacuously implied; the two functions disagree on this case.
- Spec choice: `find_essential(0)` = empty cube (1); `bdd_is_var_essential(0, i, p)` = true (`0 <= literal`).
- Status: resolved from C code (cuddEssent.c:460: "If f is constant the set of essential variables is empty"; IsVarEssential is `Cudd_bddLeq(f, literal)`).

### B-13. Cudd_FindTwoLiteralClauses / Cudd_ReadIthClause: which clauses, encoding
- Doc says: "Returns the one- and two-literal clauses of a DD. For a constant DD, the empty set of clauses is returned. ... only those clauses containing variables in the support of the function are considered." (src_c/cudd/cuddEssent.c:228-233); ReadIthClause returns "the four components of a clause" (cuddEssent.c:322).
- Issue: (a) does "the clauses" mean all implied 1- and 2-literal clauses, a minimal subset, or those visible in the BDD? (b) the meaning of `phase` (1 = positive or negated literal?) and how a one-literal clause is encoded are undocumented.
- Spec choice: relation: every reported clause is implied by f and uses distinct support variables; every implied unit clause over the support is reported; every implied two-literal clause over the support is reported unless one of its literals is a (reported) unit clause. Encoding: phase 1 = complemented literal; `var2 == CUDD_MAXINDEX` marks a one-literal clause.
- Status: encoding resolved from C code (`Cudd_PrintTwoLiteralClauses` prints `~` when the phase bit is 1 and treats `vars[i+1] == CUDD_MAXINDEX` as a unit clause, cuddEssent.c:376-395). Completeness is our reading of "the clauses"; C satisfies it on all random tests (open as a documentation question).

### B-14. Bit order of N-bit numbers (Xgty, Xeqy, Dxygtdxz, Dxygtdyz, Inequality, Disequality, bddInterval)
- Doc says: "x[0] x[1] ... x[N-1] ... with 0 the most significant bit" (src_c/cudd/cuddPriority.c:225-226 and siblings; for bddInterval "(important!)", cuddPriority.c:1060).
- Issue: Xeqy does not state it (irrelevant for equality); Inequality/Disequality do not say that `x - y` is integer (not modular) arithmetic with a signed `c`; Xgty's `z` is "not used" but must still be a valid array argument.
- Spec choice: x[0] is the MSB everywhere; `x - y` in the integers; bounds of bddInterval truncated to their N least significant bits as documented; z omitted for Xgty (the adapter passes y).
- Status: resolved from the doc; integer semantics resolved from C code (cuddPriority.c:737-738 terminal tests against +-(2^N - 1)).

### B-15. Cudd_CProjection: definition of "compatible projection"
- Doc says: "Computes the compatible projection of relation R with respect to cube Y." (src_c/cudd/cuddPriority.c:1139-1140); the PrioritySelect doc mentions "the all-zero minterm as reference minterm" (cuddPriority.c:111-112).
- Issue: "compatible projection" is not defined in the docs (it comes from Lin, Coudert, Madre); the role of the cube's phases (reference minterm) and the dependence on the variable order are not stated; Y non-cube behaviour not stated.
- Spec choice: y-variables = support of Y, everything else is x; for each x with some R(x,y), keep exactly the y that is lexicographically closest to the reference minterm given by Y's literal phases, comparing y variables from the top of the order (i.e. minimizing `num(y XOR ref)` with the highest y variable as MSB). Order-dependent: `c_projection(r, y, order)`.
- Status: resolved from C code (cuddCProjectionRecur, cuddPriority.c:1386-1535: prefers the cofactor matching the cube's literal at the top y variable whenever `∃ rest-y` of it is non-zero). Non-cube Y -> NULL with `CUDD_INVALID_ARG` (cuddPriority.c:1159-1163), tested as `c_projection/noncube`.

### B-16. Cudd_PrioritySelect: selection rule, Pifunc argument order, the CProjection claim
- Doc says: "Selects pairs from a relation R(x,y) ... in such a way that a given x appears in one pair only. Uses a priority function to determine which y should be paired to a given x. ... Pifunc should have the same interface as the standard priority functions (e.g., Cudd_Dxygtdxz). ... calling Cudd_PrioritySelect with Cudd_Xgty as Pifunc produces the same result as calling Cudd_CProjection with the all-zero minterm as reference minterm." (src_c/cudd/cuddPriority.c:94-112)
- Issue: the selection rule is not given; "one pair only" holds only if Pi is a strict total order on y; Pifunc is called as `Pifunc(dd, n, x, y, z)` while `Cudd_Xgty`'s parameters are `(dd, N, z, x, y)`, so passing Cudd_Xgty yields Pi = [y > z] (which is what makes the claim true); the claim additionally needs y[0] to be the topmost y variable (CProjection weights y variables by level, Xgty by array position).
- Spec choice: `priority_select = R · ¬∃z (R[y:=z] · Pi(x,y,z))`; checked with Pifunc = Cudd_Xgty and explicit z (no new variables). The documented claim is checked separately (`priority_select/cprojection_claim`) when the y array is in increasing level order.
- Status: resolved from C code (cuddPriority.c:170, 189-199). Claim holds on all tests under that order condition.

### B-17. Cudd_bddClosestCube: empty arguments, ties
- Doc says: "Finds a cube of f at minimum Hamming distance from the minterms of g. All the minterms of the cube are at the minimum distance. If the distance is 0, the cube belongs to the intersection of f and g." (src_c/cudd/cuddPriority.c:1297-1301)
- Issue: silent when f = 0 or g = 0 (no such cube exists); which cube among ties is not specified.
- Spec choice: relation for non-zero f and g (any cube of f all of whose minterms are at the minimum distance); empty arguments unspecified (not tested).
- Status: open. Observed: for f = 0 or g = 0 C returns the logical zero (not a cube) and `*distance = (int)(CUDD_CONST_INDEX + 1.0)` (cuddPriority.c:1323, 1363), i.e. a double -> int conversion of 2^31, which is undefined behaviour in C (yields INT_MIN on x86-64).

### B-18. Cudd_SolveEqn / Cudd_VerifySol: polarity of the consistency condition, order of yIndex and of substitution
- Doc says: "Implements the solution of F(x,y) = 0. The return value is the consistency condition. ... Cudd_SolveEqn allocates an array and fills it with the indices of the unknowns." (src_c/cudd/cuddSolve.c:88-93); VerifySol "substitutes the solution components for the unknowns of F and returns the resulting BDD for F" and "Frees the memory pointed by yIndex" (cuddSolve.c:139-142).
- Issue: (a) polarity: is the returned function the condition under which a solution exists, or its negation? (b) order of `yIndex`; (c) the solution components G[i] may depend on y variables (parametric solution), so the order of substitution in VerifySol matters; (d) `n` must equal the number of variables of Y; Y must be a positive cube (B-1).
- Spec choice: consistency condition = `∀y F` (the equation is solvable at x iff it is **0**); `yIndex` lists Y's variables from the top of the order down; VerifySol composes `G[j]` for `x_{yIndex[j]}` one at a time for j = n-1 down to 0; the relation requires `verify_sol(F, G, yIndex) <= ∀y F` (hence `=`).
- Status: resolved from C code (cuddSolve.c:208-210 base case returns the universally abstracted F; 213-224; cuddVerifySol loops `j = n-1 .. 0`). VerifySol's freeing of `yIndex` means the caller must pass a `malloc`'d array.

### B-19. Cudd_Inequality with N = 0
- Doc says: "Generates a BDD for the function x - y >= c." (src_c/cudd/cuddPriority.c:682-684)
- Issue: with no bits both operands are 0; the doc formula gives `0 >= c`.
- Spec choice: constant `c <= 0` (doc formula).
- Status: C code deviates: cuddPriority.c:730-733 ("If there are no bits, both operands are 0. The result depends on c.") returns 1 iff `c >= 0`. Counted as a C bug (REPORT.md D-B1). (Cudd_Disequality's N = 0 case, cuddPriority.c:918-921, is correct.)

### B-20. Cudd_bddNewVar: "largest previous index plus 1"
- Doc says: "The new variable has an index equal to the largest previous index plus 1." (src_c/cudd/cuddAPI.c:169-170)
- Issue: with no variables there is no "largest previous index".
- Spec choice: the new index is the number of variables before the call (0 for an empty manager).
- Status: resolved from C code (cuddAPI.c:189: `cuddUniqueInter(dd, dd->size, ...)`).

### B-21. Cudd_bddIsVar: complemented arguments
- Doc says: "Returns 1 if the given node is a BDD variable; 0 otherwise." (src_c/cudd/cuddAPI.c:230)
- Issue: whether `x'` (complemented projection) counts as a "BDD variable"; behaviour on constants.
- Spec choice: only positive projection functions.
- Status: resolved from C code, with a caveat: cuddAPI.c:241 evaluates `cuddT(f)`/`cuddE(f)` without `Cudd_Regular`, so for a complemented pointer it reads the node through a misaligned address (undefined behaviour; returns 0 in practice), and for constants it reads the value union as child pointers (returns 0 in practice). All tests pass.

### B-22. Cudd_MinHammingDist: empty f, encoding of the minterm, upper bound 0
- Doc says: "the minterm is given as an array of integers, one for each variable in the manager. ... the minimum distance if it is less than the upper bound; the upper bound if the minimum distance is at least as large" (src_c/cudd/cuddPriority.c:1258-1262)
- Issue: values of the minterm array (0/1?), result for f = 0 (distance infinite) not stated.
- Spec choice: entries 0/1 (`minterm[i] == 0` means x_i = 0); f = 0 gives the upper bound.
- Status: resolved from C code (cuddMinHammingDistRecur: `upperBound == 0 -> 0`; `f == background || f == zero -> upperBound`; `minterm[F->index] == 0` selects the else branch). Note the side effect: the manager's epsilon is temporarily set to 0.

### B-23. Cudd_bddTransfer: how variables correspond
- Doc says: "Convert a BDD from a manager to another one. The orders of the variables in the two managers may be different." (src_c/cudd/cuddBridge.c:367-370)
- Issue: silent on whether variables are matched by index or by level.
- Spec choice: by index (the function over the same variable indices is preserved).
- Status: resolved from C code (cuddBddTransferRecur builds `cuddUniqueInter(ddD, index, one, zero)` with the source node's index, cuddBridge.c:946-963). Checked with a randomly shuffled destination order.

## BDD utilities, counting, support, generalized cofactors (`spec::bdd_util`)

### U-1. Cudd_DagSize / Cudd_SharingSize: what is counted
- Doc says: "Counts the number of nodes in a DD." (src_c/cudd/cuddUtil.c:426-428)
- Issue: whether the constant node is counted, and whether `f` and `f'` (complement arcs) are distinct.
- Spec choice: node count of the canonical complement-arc BDD with its single constant node included (`G-1`); SharingSize counts shared nodes once.
- Status: resolved from C code (`ddDagInt` counts every regular node reached, constants included).

### U-2. Cudd_CountMinterm / ApaCountMinterm / EpdCountMinterm / Density: `nvars` smaller than the support
- Doc says: "The function is assumed to depend on `nvars` variables." (src_c/cudd/cuddUtil.c:561-563; cuddApa.c:746-750)
- Issue: silent when the assumption is false (nvars < support size, or nvars > manager size).
- Spec choice: `|f| * 2^nvars / 2^n` (the scaled fraction, possibly non-integer) for the double versions; the APA version is checked only for `nvars >= |supp(f)|`.
- Status: resolved from C code (the count is computed as a fraction of `2^nvars`). EpdCountMinterm of the constant 0 is a C deviation (tiny non-zero value, see REPORT).

### U-3. Cudd_CountPath / CountPathsToNonZero on BDDs
- Doc says: "Paths to all terminal nodes are counted." / "Counts the paths to a non-zero terminal" (src_c/cudd/cuddUtil.c:624-626, 788)
- Issue: with complement arcs there is one terminal; "non-zero terminal" must be read through the complement parity.
- Spec choice: CountPath = number of root-to-constant paths of the complement-arc BDD; CountPathsToNonZero = paths along which the function value is 1.
- Status: resolved from C code.

### U-4. Cudd_CountLeaves on a BDD
- Doc says: "Counts the number of leaves in a DD." (src_c/cudd/cuddUtil.c:1271)
- Issue: "leaves" of a complement-arc BDD.
- Spec choice: always 1 (one constant node).
- Status: resolved from C code.

### U-5. Cudd_CofMinterm: array positions
- Doc says: "The array has as many positions as there are BDD variables in the manager plus one ... The other positions of the array hold the variable signatures." (src_c/cudd/cuddSign.c:85-92)
- Issue: whether position `i` is a variable index or a level.
- Spec choice: variable index.
- Status: resolved from C code. For constants with more than one variable the C code reads out of bounds (C deviation, fixed in the Rust port).

### U-6. Positional cube arrays (BddToCubeArray, CubeArrayToBdd, PickOneCube, ForeachCube, ForeachPrime)
- Doc says: "1 ... true form; 0 ... complemented form; 2 ... does not appear" (src_c/cudd/cuddUtil.c:2407-2414)
- Issue: PickOneCube says only "array of characters"; it does not repeat the encoding.
- Spec choice: the same 0/1/2 encoding everywhere, indexed by variable index.
- Status: resolved from C code.

### U-7. Support arrays: order and length
- Doc says: SupportIndices "The indices of the support variables are returned as side effects" (src_c/cudd/cuddUtil.c:821-827); SupportIndex "an index array of the variables".
- Issue: order of SupportIndices not stated; length of SupportIndex (BDD size or max(BDD, ZDD size)).
- Spec choice: increasing indices; SupportIndex has (at least) one entry per BDD variable, 1 = in support.
- Status: resolved from C code (sorted with `util_qsort`; array of `max(size, sizeZ)` entries).

### U-8. Cudd_BddToCubeArray of constants
- Doc says: "@return 1 if successful (the BDD is indeed a cube); 0 otherwise." (src_c/cudd/cuddUtil.c:2414)
- Issue: is 1 a cube? is 0?
- Spec choice: 1 is the empty cube (all 2s); 0 is not a cube.
- Status: resolved from C code.

### U-9. Cudd_IndicesToCube: phase and duplicates
- Doc says: "Builds a cube of BDD variables from an array of indices." (src_c/cudd/cuddUtil.c:2611)
- Issue: phase of the literals not stated.
- Spec choice: positive cube.
- Status: resolved from C code.

### U-10. Cudd_Eval: values other than 0/1
- Doc says: "should specify a zero or a one for each variable in the support" (src_c/cudd/cuddSat.c:105-109)
- Issue: other values.
- Spec choice: only 0/1 are generated; the model reads `== 1` as true.
- Status: resolved from C code (C tests `inputs[index] == 1`).

### U-11. Cudd_bddPickOneCube on 0
- Doc says: "@return 1 if successful; 0 otherwise." (src_c/cudd/cuddUtil.c:1295-1300)
- Issue: the zero function is not mentioned.
- Spec choice: failure.
- Status: resolved from C code.

### U-12. Cudd_bddPickOneMinterm when supp(f) is not contained in vars
- Doc says: "if this condition is not met the minterm built by this procedure may not be contained in f" and "NULL ... the minterm may not be contained in f" (src_c/cudd/cuddUtil.c:1358-1370)
- Issue: self-contradictory (a non-implicant minterm may be returned, or NULL).
- Spec choice: any cube over exactly `vars`, or NULL.
- Status: open (doc contradiction).

### U-13. Cudd_bddPickArbitraryMinterms: k larger than the on-set; "evenly distributed"
- Doc says: "Picks k on-set minterms evenly distributed from given DD." (src_c/cudd/cuddUtil.c:1458-1471)
- Issue: k > |f| not mentioned; "evenly distributed" undefined.
- Spec choice: NULL when k exceeds the minterm count over vars; distribution not formalised.
- Status: resolved from C code for k > |f| (returns NULL); open for the distribution.

### U-14. Cudd_SubsetWithMaskVars: branch rules
- Doc says: the 4-step procedure (src_c/cudd/cuddUtil.c:1668-1679).
- Issue: (a) branch at non-mask variables, (b) preferred branch leading to 0, (c) don't-care mask variable with weight 0, (d) role of `vars`.
- Spec choice: literal reading: weight > 0 prefers THEN, <= 0 ELSE; preferred branch must reach 1; (c) either.
- Status: open for (a)-(d). C deviates even on what the doc fixes: weights are computed per position of `maskVars` but looked up by variable index (cuddUtil.c:1719-1728 vs 3991) and weight 0 prefers THEN (see REPORT).

### U-15. Cudd_SplitSet: m larger than the minterms of S
- Doc says: "@return a BDD with m minterms of the on-set of S if successful; NULL otherwise." (src_c/cudd/cuddSplit.c:93-99)
- Issue: infeasible m not mentioned.
- Spec choice: NULL.
- Status: open; the C code recurses without bound and overflows the stack (crash test kept in a child process).

### U-16. Cudd_ForeachPrime: irredundant or not
- Doc says: "The enumeration produces a prime and irredundant cover" (src_c/cudd/cuddUtil.c:2089-2091) vs "a prime, but not necessarily irredundant, cover" (src_c/cudd/cudd.h:403-404).
- Issue: contradiction.
- Spec choice: prime cover required (`foreach_prime`); irredundancy recorded separately (`foreach_prime_irredundant`, fails 7/280 in C and Rust).
- Status: open (doc contradiction); the code matches cudd.h.

### U-17. Cudd_ForeachNode: which nodes
- Doc says: "reverse topological order" (src_c/cudd/cuddUtil.c:2461-2464) vs "seemingly random order" (cudd.h:441).
- Issue: order wording differs; whether every node is enumerated once is implicit.
- Spec choice: children before parents, every node exactly once (count = DagSize).
- Status: resolved from C code.

### U-18. Shortest path family on f = 0; NULL weights
- Doc says: ShortestLength "a large number if the function is identically 0" (src_c/cudd/cuddSat.c:315-322); ShortestPath "If weight is NULL, then unit weights are assumed" (cuddSat.c:145-158).
- Issue: "large number" unspecified; ShortestLength does not repeat the NULL-weight rule; ShortestPath/LargestCube on 0 not described.
- Spec choice: "large" = larger than the sum of |weights| (C uses DD_BIGGY); NULL = unit THEN weights; result on 0 = the zero BDD.
- Status: resolved from C code.

### U-19. Cudd_ShortestPath: `support` array
- Doc says: "support contains on return the true support of f" (src_c/cudd/cuddSat.c:155-156).
- Issue: encoding not stated.
- Spec choice: 0/1 per variable index.
- Status: resolved from C code.

### U-20. Cudd_bddMakePrime: constant 0 as cube
- Doc says: "NULL is returned if cube is not a real cube or is not an implicant of f." (src_c/cudd/cuddSat.c:821-825)
- Issue: is 0 a "real cube"?
- Spec choice: no (NULL).
- Status: resolved from C code (`Cudd_CheckCube`).

### U-21. Cudd_bddMaximallyExpand: lb not contained in ub
- Doc says: "Assumes that lb is contained in ub." (src_c/cudd/cuddSat.c:855-861)
- Issue: violation behaviour.
- Spec choice: NULL.
- Status: resolved from C code (returns NULL after a `Cudd_bddLeq` test).

### U-22. Cudd_bddLargestPrimeUnate: phase cube and f = 0
- Doc says: "The behavior is undefined if f is not unate. The third argument is used to determine whether f is unate positive ... or negative" (src_c/cudd/cuddSat.c:895-900).
- Issue: format of the phase cube and the f = 0 case are not described.
- Spec choice: phase has the positive literal iff f is increasing in the variable; f = 0 gives 0.
- Status: open for f = 0: C returns the constant 1, which is not an implicant of 0 (reported as a C deviation).

### U-23. Cudd_bddConstrain: definition
- Doc says: canonical form and the list of special cases (src_c/cudd/cuddGenCof.c:112-121).
- Issue: the general definition is only by reference to Coudert-Madre.
- Spec choice: the generalized cofactor `f(π(x))` with `π(x)` the minterm of `c` nearest in the level-weighted distance; `f @ 0 = 0`.
- Status: resolved (literature definition; C and Rust agree on every case).

### U-24. Cudd_bddRestrict: what is promised
- Doc says: "If application of restrict results in a BDD larger than the input BDD, the input BDD is returned." (src_c/cudd/cuddGenCof.c:154-158)
- Issue: result not determined beyond "agrees with f on c".
- Spec choice: relation: agreement on c and size <= size(f).
- Status: resolved from the doc.

### U-25. Cudd_bddNPAnd: which variables are quantified
- Doc says: "existentially quantifying the top variable of the second operand if it does not appear in the first. Therefore, the variables that appear in the result also appear in f." (src_c/cudd/cuddGenCof.c:241-246)
- Issue: "the top variable" (one) vs "the variables that appear in the result also appear in f" (all).
- Spec choice: supp(result) ⊆ supp(f) and f·g <= result <= f.
- Status: C follows neither strong reading: after the first quantification it recurses with plain AND (cuddGenCof.c:1160), and NPAnd(f, f) returns 1 (cuddGenCof.c:1086-1088). Reported as a C deviation.

### U-26. Cudd_bddConstrainDecomp on f = 0
- Doc says: "an array with one entry for each BDD variable in the manager" (src_c/cudd/cuddGenCof.c:317-326)
- Issue: the zero function is not mentioned; a decomposition's conjunction should be f.
- Spec choice: conjunction of the components = f.
- Status: C returns all-1 components for f = 0 (cuddGenCof.c:1520); reported as a C deviation.

### U-27. Cudd_bddCharToVect: size bound
- Doc says: "Each BDD in the vector is not larger than the BDD of the given characteristic function." (src_c/cudd/cuddGenCof.c:461-470)
- Issue: the bound is a strong claim; behaviour for a manager with 0 variables.
- Spec choice: as documented.
- Status: C violates the size bound (e.g. f = 1 gives projections of size 2 > 1) and returns NULL with 0 variables; reported as a C deviation.

### U-28. Cudd_bddSqueeze / Cudd_bddMinimize / LICompaction / Interpolate: "small"
- Doc says: "a function within the interval with a small BDD" (src_c/cudd/cuddGenCof.c:563-565), "Finds a small BDD that agrees with f over c" (cuddGenCof.c:655).
- Issue: "small" unquantified.
- Spec choice: interval / agreement only.
- Status: open (unquantifiable).

## ADD operations (`spec::add`)

### A-1. Cudd_addApply and all ADD operators: pointwise semantics and constant identity
- Doc says: "Applies op to the corresponding discriminants of f and g." (src_c/cudd/cuddAddApply.c:87); "Epsilon: This constant, initially set to 10^-12, is used in comparing floating point values for equality." (src_c/doc/cudd.tex.in:385-386)
- Issue: the operator docs (`@return NULL if not a terminal case; f op g otherwise`) describe terminal rules, and several operators also test whole-diagram identities (`F == G`, `F == DD_ZERO`, `F == background`). Whether these are pointwise is not said. Also not said: how close values are identified. C maps every value with `|v| < epsilon` to 0.0 when creating a constant, and merges a new value with an existing constant within epsilon only if it lands in the same hash bucket (cuddTable.c:1542-1558).
- Spec choice: result(m) = terminal rule (leaf values of f and g at m). The identities in the code all hold pointwise, so they become part of the terminal rule (see A-3, A-4). Spec results are compared after `flush_epsilon(·, 1e-12)` (values below epsilon become 0). Tests avoid values that differ by less than epsilon.
- Status: resolved from C code (cuddAddApply.c:131-660, cuddTable.c:1542-1558). Underflow to 0 shows up in practice: `Cudd_addUnivAbstract` of the constant 0.5 over 6 variables gives 0 instead of 0.5^64.

### A-2. Cudd_addExistAbstract / UnivAbstract / OrAbstract: what "cube" means
- Doc says: "Existentially Abstracts all the variables in cube from f." (src_c/cudd/cuddAddAbs.c:89). The others are similar (cuddAddAbs.c:129, 169-170).
- Issue: the doc does not say whether `cube` is a BDD or an ADD, whether negative literals are allowed, or what happens otherwise.
- Spec choice: `cube` must be the 0-1 ADD of a conjunction of *positive* literals; the constant 1 is the empty cube. Any other argument gives `None` (NULL). That includes a BDD cube (complemented arcs), a cube with a negative literal, and the constant 0.
- Status: resolved from C code (`addCheckPositiveCube`, cuddAddAbs.c:531-543, and the wrappers at cuddAddAbs.c:110-113, 150-153, 191-194, which also print "Error: Can only abstract cubes" to the manager's stderr).

### A-3. Cudd_addTimes / Cudd_addMinus with infinities
- Doc says: "Integer and floating point multiplication." (cuddAddApply.c:159); "Integer and floating point subtraction." (cuddAddApply.c:297)
- Issue: IEEE gives `0·∞ = NaN` and `∞ - ∞ = NaN`. The doc does not say what CUDD returns.
- Spec choice: `0 · x = 0` for every x; `x - x = 0` for every x (also ±∞).
- Status: resolved from C code (cuddAddApply.c:182 `F == DD_ZERO || G == DD_ZERO`, cuddAddApply.c:317 `F == G`).

### A-4. Cudd_addDivide: zero dividend and zero divisor
- Doc says: "Integer and floating point division." (cuddAddApply.c:262)
- Issue: the results of `0/0` and `x/0` are not given.
- Spec choice: a zero dividend gives 0 (so `0/0 = 0`). Otherwise IEEE `f/g`, so `x/0 = ±∞`.
- Status: resolved from C code (cuddAddApply.c:284 `if (F == DD_ZERO(dd)) return(DD_ZERO(dd))`).

### A-5. Cudd_addAgreement: "background"
- Doc says: "f if f==g; background if f!=g." (cuddAddApply.c:495)
- Issue: "background" is the manager's background value (cudd.tex.in:393-419). It is 0 after `Cudd_Init` and can be changed with `Cudd_SetBackground`. The operator doc does not cross-reference this.
- Spec choice: the spec takes `background` as a parameter. The adapter passes `Cudd_ReadBackground`.
- Status: resolved from C code (cuddAddApply.c:515-517 uses `dd->background`).

### A-6. Cudd_addOr / Nand / Nor / Xor / Xnor on ADDs that are not 0-1
- Doc says: "Disjunction of two 0-1 ADDs." (cuddAddApply.c:524), and likewise for the others.
- Issue: nothing is said for other inputs. The C terminal rules there are not pointwise. For example, `Cudd_addOr` returns `G` whenever `F` is any constant other than 1 (cuddAddApply.c:543-544), so the result depends on which operand becomes constant first.
- Spec choice: defined (and tested) only for 0-1 operands. Inputs that are not 0-1 are outside the spec.
- Status: open (out-of-domain behaviour is undefined by the doc and structure-dependent in C).

### A-7. Cudd_addIthBit / Cudd_addBddIthBit: bit numbering, negative and fractional values
- Doc says: "The i-th bit refers to the integer representation of the leaf value. If the value has a fractional part, it is ignored." (cuddAddFind.c:175-177; cuddBridge.c:258-260)
- Issue: the doc does not say which end is bit 0, how negative numbers are represented, or whether "ignored" means truncation or floor.
- Spec choice: bit 0 is the least significant bit. The value is truncated toward zero, then taken in 32-bit two's complement (`(unsigned)(int)v`). For example, bit 5 of -1.0 is 1 and bit 0 of -2.5 is 0. This is defined only for `|v| < 2^31` and `bit < 32`; outside that range C's cast/shift is undefined behaviour.
- Status: resolved from C code (cuddAddFind.c:257-259; cuddBridge.c:770-772).

### A-8. Cudd_addScalarInverse: "smaller than epsilon"
- Doc says: "Returns NULL if any discriminants smaller than epsilon is encountered." (cuddAddInv.c:95-96)
- Issue: "smaller" could be signed (then every negative value fails) or in absolute value. `epsilon` is passed as an ADD. The doc does not say it must be a constant.
- Spec choice: `None` iff some discriminant has `|v| < epsilon`. `epsilon` must be a constant ADD; a non-constant `epsilon` (C returns NULL after printing "Invalid epsilon") is not tested.
- Status: resolved from C code (cuddAddInv.c:149 `ddAbs(cuddV(f)) < cuddV(epsilon)`, cuddAddInv.c:109-112).

### A-9. Cudd_addIteConstant: what may be returned
- Doc says: "a pointer to the resulting ADD (which may or may not be constant) or DD_NON_CONSTANT." (cuddAddIte.c:131-132); "can be used ... to check that g has a constant value (specified by h) whenever f is 1." (cuddAddIte.c:126-128)
- Issue: it is not stated when a non-constant ADD is returned, or whether DD_NON_CONSTANT may be returned when ITE(f,g,h) is in fact constant (an incomplete check).
- Spec choice (relation): a returned ADD equals ITE(f,g,h). DD_NON_CONSTANT is returned only if ITE is not constant. If ITE is constant, that constant must be returned (completeness). C returns a non-constant ADD in the trivial cases f ≡ 1, f ≡ 0 and g == h.
- Status: resolved from C code (cuddAddIte.c:150-221). C satisfies the complete version.

### A-10. Cudd_addEvalConst: return value when f ≡ 0, and non-constant returns
- Doc says: "If f is identically 0, the check is assumed to be successful, and the background value is returned." (cuddAddIte.c:224-225); "a pointer to the resulting ADD (which may or may not be constant) or DD_NON_CONSTANT." (cuddAddIte.c:228-229)
- Issue: C first tests `f == DD_ONE || cuddIsConstant(g)` and returns `g` in both cases (cuddAddIte.c:252-254). So with f ≡ 0 and a constant g, C returns g, not the background. A non-constant result happens only for f ≡ 1.
- Spec choice (relation): f ≡ 0 gives the background constant (as documented). If g is constant c on the on-set of f, the result is c. Otherwise the result is DD_NON_CONSTANT, or an ADD that agrees with g on the on-set of f.
- Status: resolved from C code. C deviates in the f ≡ 0 / constant-g corner (see REPORT, deviation "add_eval_const@f_zero").

### A-11. Cudd_addRoundOff: rounding direction (and caching)
- Doc says: "The discriminants are rounded off to N digits after the decimal." (cuddAddNeg.c:119-120)
- Issue: "rounded off" usually means round-to-nearest. C computes `ceil(v·10^N)/10^N` (cuddAddNeg.c:234), i.e. it rounds up; for example -1.25 with N=1 gives -1.2 and 0.123 with N=0 gives 1.0. The doc says nothing about negative N.
- Spec choice (relation): each result value is on the 10^-N grid and is the input rounded either down or up to N decimals. `add_round_off_c_reference` records C's ceiling rule for reference.
- Status: resolved from C code (direction). Separately, C caches results keyed on f only (cuddAddNeg.c:238-239), so a second call with a different N returns the first result. That is a C deviation ("add_round_off@second_n").

### A-12. Cudd_addWalsh: which matrix, and the variable arrays
- Doc says: "Generates a Walsh matrix in ADD form." (cuddAddWalsh.c:92)
- Issue: the doc does not define the entries, the order of rows and columns, the type of variables in `x` and `y` (ADD or BDD), or how `x[i]` and `y[i]` correspond.
- Spec choice: `W(x,y) = (-1)^(Σ_i x_i·y_i)` (the Sylvester-Hadamard matrix), with `x[i]` paired with `y[i]`. `x` and `y` are arrays of ADD projection functions, and n = 0 gives the constant 1.
- Status: resolved from C code (addWalshInt, cuddAddWalsh.c:266-375, uses `Cudd_addIte` with `x[i]`, `y[i]` as 0-1 conditions).

### A-13. Cudd_addResidue: "on top", the variables used, argument checks, two's complement
- Doc says: "Parameter options specifies whether the MSB should be on top or the LSB ... CUDD_RESIDUE_DEFAULT specifies LSB on top and unsigned number." (cuddAddWalsh.c:124-130)
- Issue: (a) The doc does not say which variables hold the number. C uses indices `top .. top+n-1` and creates them if needed. (b) "On top" refers to index order: with LSB on top, bit k is variable `top+k`; with MSB on top, it is `top+n-1-k`. (c) The precondition test is `if (n < 1 && m < 2) return NULL` (cuddAddWalsh.c:154), i.e. `&&` where the documented precondition implies `||`: n = 0 gives the constant 0, and m = 0 divides by zero. (d) The residue is the non-negative representative in 0..m-1.
- Spec choice: as in (a), (b) and (d). Only n ≥ 1 and m ≥ 2 are tested. With TC, the MSB weight is -2^(n-1).
- Status: resolved from C code (cuddAddWalsh.c:154-245). The TC option has no effect in C (deviation "add_residue@tc"). (c) is open: it is a robustness bug outside the documented domain.

### A-14. Cudd_addMatrixMultiply / TimesPlus: inputs outside the x/z/y assumption, and caching
- Doc says: "A is assumed to depend on variables x (rows) and z (columns). B is assumed to depend on variables z (rows) and y (columns)." (cuddMatMult.c:96-98)
- Issue: the doc does not say what happens when A or B also depends on the other group. It does not say whether `z` holds ADD or BDD variables (only the indices are used). The result is also not specified when z is empty.
- Spec choice: `Σ_{z} A·B` for arbitrary A and B (summation over all assignments to the z variables, the other variables pointwise). C satisfies this also when the x/z/y assumption is violated.
- Status: resolved from C code (addMMRecur, cuddMatMult.c:318-509). C's computed table is keyed on (A, B) only (cuddMatMult.c:378-380), so a later call on the same A and B with a different z can return the earlier result. That is a C deviation ("add_matrix_multiply@reuse").

### A-15. Cudd_addTriangle: infinities
- Doc says: "Implements the semiring multiplication algorithm used in the triangulation step for the shortest path computation." (cuddMatMult.c:208-210)
- Issue: the semiring is not named, and `+∞ + -∞` is not covered.
- Spec choice: the (min,+) product `min_z (f + g)`, with `+∞` absorbing in the sum. Only values in `(-∞, +∞]` are tested.
- Status: resolved from C code (cuddMatMult.c:539-547, 590).

### A-16. Cudd_addOuterSum: argument roles
- Doc says: "Takes the pointwise minimum of a matrix and the outer sum of two vectors." (cuddMatMult.c:268-269)
- Issue: the doc does not say which variables r and c depend on, and the meaning when they share variables is unclear.
- Spec choice: pointwise `min(M, r + c)`, with `+∞` in r or c giving M. This holds for arbitrary r and c.
- Status: resolved from C code (cuddMatMult.c:632-650).

### A-17. Cudd_addGeneralVectorCompose: semantics for non-complementary on/off pairs
- Doc says: "vectorOn contains ADDs to be substituted for the x_v and vectorOff the ADDs to be substituted for x_v'." (cuddCompose.c:571-573)
- Issue: substituting for both x_v and x_v' is only well defined relative to a representation of f as a polynomial in the literals. C rewrites every node `x_v·T + x_v'·E` of the reduced ADD as `on[v]·T' + off[v]·E'`. When `on[v] + off[v] ≠ 1`, the result therefore depends on which variables label nodes, and so on the variable order.
- Spec choice: recursive Shannon rewrite over the reduced ADD under `order` (a variable is expanded only where the current cofactor depends on it).
- Status: resolved from C code (cuddCompose.c:1348-1402).

### A-18. Cudd_addNonSimCompose: composition order
- Doc says: "The variables farther from the roots in the order are substituted first." (cuddCompose.c:640-641)
- Issue: none in the doc itself. The doc does not say that the vector entries must be 0-1 ADDs, though the brief does ("Composes an ADD with a vector of 0-1 ADDs").
- Spec choice: `f[x_{v_k} := g_{v_k}]...[x_{v_1} := g_{v_1}]`, folding from the deepest level up.
- Status: resolved from the doc. C deviates (see REPORT): both branches of a substituted variable share one computed-table key (cuddCompose.c:1494-1506 makes `key1 == key0`; cache lookup at 1464).

### A-19. Cudd_addConstrain: definition beyond the special cases, and the 1 @ 0 conflict
- Doc says: "Computes f constrain c (f @ c) ... List of special cases: F @ 0 = 0, F @ 1 = F, 0 @ c = 0, 1 @ c = 1, F @ F = 1" (cuddGenCof.c:279-287)
- Issue: the doc defines constrain only by its special cases. Also "1 @ c = 1" and "F @ 0 = 0" conflict at (1, 0).
- Spec choice: the Coudert-Madre generalized cofactor `f(π_c(x))`, where π_c(x) is the minterm of c closest to x in the order-weighted distance (top variable most significant). `F @ 0 = 0` takes precedence. The result depends on the variable order.
- Status: resolved from C code (cuddAddConstrainRecur, cuddGenCof.c:1212-1300; `c == zero` (line 1228) is tested before `cuddIsConstant(f)`).

### A-20. Cudd_addRestrict: what is promised
- Doc says: "ADD restrict according to Coudert and Madre's algorithm (ICCAD90)." (cuddGenCof.c:382-383); "If application of restrict results in an ADD larger than the input ADD, the input ADD is returned." (cuddGenCof.c:385-386)
- Issue: only the size guarantee is explicit. Agreement with f on the care set comes from the cited algorithm. The case c ≡ 0 is not covered.
- Spec choice (relation): the result agrees with f wherever c = 1, and its DAG size under the current order is at most that of f.
- Status: resolved from the doc (plus the standard meaning of restrict).

### A-21. Cudd_addHamming / Cudd_addXeqy: variable kinds
- Doc says: "The two vectors xVars and yVars identify the variables that form the two arguments." (cuddPriority.c:1197-1198); `Cudd_addXeqy`: "Both x and y are N-bit numbers" (cuddPriority.c:353-354)
- Issue: `Cudd_addHamming` builds its terms with `Cudd_bddIte(xVars[i], Cudd_Not(yVars[i]), yVars[i])`, so it needs **BDD** variables. `Cudd_addXeqy` uses `Cudd_addIte(y[N-1], ...)`, so it needs **ADD** variables, and it reads `y[N-1]`, so N ≥ 1. Neither requirement is documented.
- Spec choice: as in C. The adapter passes BDD projections to addHamming and ADD projections to addXeqy, and N ≥ 1 for addXeqy.
- Status: resolved from C code (cuddPriority.c:1221, 378).

### A-22. Cudd_CountMinterm / CountPath / CountPathsToNonZero / CountLeaves on ADDs
- Doc says: "Counts the minterms of an ADD or BDD." (cuddUtil.c:561); "The background value affects ... procedures that count minterms (Cudd_CountMinterm)." (cudd.tex.in:412-419)
- Issue: "minterm of an ADD" is not defined in the function doc; C counts the minterms whose value is not the background (identity of the constant node). The path counts are properties of the reduced diagram, not of the function alone.
- Spec choice: `count_minterm_add` = #{m : f(m) ≠ background}·2^(nvars-n). The path counts are taken on the reduced ADD under the current order; `count_leaves_add` = number of distinct values.
- Status: resolved from C code (ddCountMintermAux, cuddUtil.c:3499-3505). C bug: `Cudd_CountMinterm` sets epsilon to 0 while it stores scaled counts as constants (cuddUtil.c:604-607). These constants (about 1e-305) stay in the constant table, and afterwards `Cudd_addConst(0.0)` can return one of them instead of the arithmetic zero (cuddTable.c:1542-1558). See REPORT ("count_minterm_add@constant_table").

### A-23. Cudd_EqualSupNorm: "less than or equal" vs C's strict test; tolerance and caching
- Doc says: "Two ADDs are reported to be equal if the maximum difference between them (the sup norm of their difference) is less than or equal to the tolerance parameter." (cuddSat.c:755-757)
- Issue: C uses `ddEqualVal(f, g, tolerance)`, which is `|f-g| < tolerance` (cuddInt.h:893). Successful comparisons are also cached keyed on (f, g) without the tolerance (cuddSat.c:796-801).
- Spec choice: as documented (`<=`).
- Status: resolved from C code. Two C deviations: "@boundary" and "@reuse".

### A-24. Cudd_addNewVarAtLevel: level beyond the current number of variables
- Doc says: "The new variable has an index equal to the largest previous index plus 1 and is positioned at the specified level in the order." (cuddAPI.c:130-131)
- Issue: the doc does not say what happens for level > size. C returns `Cudd_addIthVar(dd, level)`, which creates every variable up to index `level` and returns the variable with index `level` (cuddAPI.c:151).
- Spec choice: the index is always `n` (the documented promise), with the level clamped to n.
- Status: resolved from C code. C deviates for level > size; this is recorded separately ("add_new_var_at_level@beyond") because it could also be read as an unchecked precondition.

### A-25. Cudd_addIte / Cudd_addIteConstant / Cudd_addEvalConst / Cudd_addCompose / VectorCompose: "0-1 ADD" preconditions
- Doc says: "This procedure assumes that f is a 0-1 ADD." (cuddAddIte.c:92); "g must be a 0-1 ADD." (cuddCompose.c:144)
- Issue: the doc does not say what happens for other inputs (C treats any constant other than 1 as false in some places, but not consistently).
- Spec choice: the condition / substituted functions are 0-1 ADDs, and only such inputs are tested.
- Status: open (outside the documented domain).

### A-26. Cudd_addNonSimCompose / Cudd_addGeneralVectorCompose under reordering (index vs level)
- Doc says: (none)
- Issue: `Cudd_addNonSimCompose` sizes its cofactor vectors by `lastsub` = (largest substituted *index*) + 1, but it walks variables by *level*, and it writes `vect1[index] = NULL` for the current variable (cuddCompose.c:1519-1547). Under a non-identity order, a variable with index ≥ lastsub can sit above a substituted one, and the write would go out of bounds. This is not exercised here (identity order).
- Spec choice: not applicable; the spec is order-parametric.
- Status: open (possible C memory bug after reordering; not tested).

### A-27. Cudd_addWalsh: error path
- Doc says: (none)
- Issue: in addWalshInt, the NULL check after `t = Cudd_addIte(...)` tests `u` instead of `t` (cuddAddWalsh.c:356-358). An out-of-memory failure there is not detected.
- Spec choice: not applicable (affects only out-of-memory behaviour).
- Status: open (C robustness bug, not testable functionally).

## ZDD (`spec::zdd`)

### Z-1. ZDDs as functions: which universe?
- Doc says: "For ZDDs, its meaning depends on the number of variables: It is the conjunction of the complements of all variables." (src_c/doc/cudd.tex.in:357-358); "If a third variable is added, say x2, then the ZDD represents g = (x0 + x1) x2' instead." (src_c/doc/cudd.tex.in:716-718)
- Issue: the API docs talk about ZDDs both as "sets of combinations" and as Boolean functions; the function denoted depends on the number of ZDD variables in the manager at the time of reading.
- Spec choice: a ZDD denotes a `Family` over the manager's current `nz` ZDD variables; its function is the characteristic function over all `nz` variables (`Family::to_tt`). Operations defined on functions (`zdd_ite`, `zdd_ith_var`, `read_zdd_one`, ports) use that reading.
- Status: resolved from C code (cuddZddSetop.c `cuddZddIte` uses `dd->univ[top]` as tautology; cuddAPI.c `Cudd_zddIthVar` builds the projection over all `sizeZ` variables).

### Z-2. Cover encoding (which ZDD variable is which literal; contradictory cubes)
- Doc says: "One ZDD variable is associated with the positive literal of the BDD variable, while the other ZDD variable is associated with the negative literal. A call to Cudd_zddVarsFromBddVars with multiplicity equal to 2 will associate to BDD variable i the two ZDD variables 2i and 2i+1." (src_c/doc/cudd.tex.in:700-705); "The two ZDD variables corresponding to BDD variable i should have indices 2i and 2i+1." (src_c/cudd/cuddZddIsop.c:94-96)
- Issue: the docs never say which of `2i`, `2i+1` is the positive literal, nor what a set containing both means.
- Spec choice: `2i` = positive literal `x_i`, `2i+1` = negative literal `x_i'`; a set with both denotes the empty cube (contributes nothing). `cover_fn` = OR of cubes.
- Status: resolved from C code (cuddZddFuncs.c `cuddZddGetPosVarIndex` = `index & ~1`, `cuddZddGetNegVarIndex` = `index | 1`; `cuddZddGetCofactors3` drops sets containing both literals; cuddZddIsop.c `cuddMakeBddFromZddCover` maps ZDD index `v` to BDD index `v/2`).

### Z-3. Binate cover operations on non-consistent covers
- Doc says: "The covers on which Cudd_zddProduct operates use two ZDD variables for each function variable" (src_c/cudd/cuddZddFuncs.c:90-92; same for WeakDiv at :160-162).
- Issue: behaviour on families containing a set with both literals of a variable is not documented.
- Spec choice: `zdd_product`, `zdd_weak_div`, `zdd_weak_div_f` are specified for consistent covers only (precondition; generators produce consistent covers). In C, such sets are silently dropped by `cuddZddGetCofactors3` except on terminal shortcuts (e.g. `Product({∅}, G) = G` returns `G` unfiltered), so no clean semantics exists for them.
- Status: resolved from C code (cuddZddFuncs.c `cuddZddProduct` terminal cases, `cuddZddGetCofactors3`).

### Z-4. Cudd_ReadZddOne: index or level; out-of-range argument
- Doc says: "The index of the topmost variable in the support is given as argument i." (src_c/cudd/cuddAPI.c:1299-1300)
- Issue: the doc says *index*; out-of-range `i` is not documented.
- Spec choice: `i` is a *level*: result = all subsets of the variables at levels `>= i`; `i >= nz` gives `{∅}`; `i < 0` gives NULL. (Identical to the index reading under the identity order used by the tests.)
- Status: resolved from C code (cuddAPI.c `Cudd_ReadZddOne`: `i < dd->sizeZ ? dd->univ[i] : DD_ONE(dd)`, `univ` is indexed by level; `i < 0` returns NULL).

### Z-5. Cudd_zddIthVar depends on the number of ZDD variables
- Doc says: "Returns the ZDD variable with index i." / "Retrieves the ZDD variable with index i if it already exists, or creates a new ZDD variable." (src_c/cudd/cuddAPI.c:323-326)
- Issue: the result is the projection function over *all* current ZDD variables (n+1 nodes), and changes meaning when variables are added (manual :476-483); `i >= nz` grows the manager.
- Spec choice: `zdd_ith_var(nz, i)` = all subsets of `{0..nz-1}` containing `i`, for `i < nz` only.
- Status: resolved from C code (cuddAPI.c `Cudd_zddIthVar`: node at level of `i` with then-child `univ[perm(i)+1]`, filler nodes above).

### Z-6. Cudd_zddVarsFromBddVars: resulting order; no BDD variables
- Doc says: "If some ZDD variables already exist, only the missing variables are created. [...] The order of the BDD variables is transferred to the ZDD variables." (src_c/cudd/cuddAPI.c:395-400)
- Issue: (a) where pre-existing ZDD variables beyond `n*m` go; (b) multiplicity < 1; (c) a manager with 0 BDD variables.
- Spec choice: ZDD variable `i*m+j` at level `level(i)*m+j`, extra variables `>= n*m` keep their relative order after them; `None` for `m < 1`; with 0 BDD variables the result is `(nz_old, identity)`.
- Status: resolved from C code (cuddAPI.c:459-486; `multiplicity < 1` sets `CUDD_INVALID_ARG`, returns 0). (c) is a **C bug**: with `dd->size == 0` and `m > 1`, cuddAPI.c:474 reads `invpermZ[0]` of an empty array and `addMultiplicityGroups` (cuddAPI.c:4751) walks a tree node with an uninitialised index; valgrind reports uninitialised reads and the process may segfault (see REPORT).

### Z-7. Cudd_zddIte semantics
- Doc says: "Computes the ITE of three ZDDs." (src_c/cudd/cuddZddSetop.c:91)
- Issue: ITE of *families* is not defined in the docs.
- Spec choice: characteristic-function ITE over the `nz` variables: `(F ∩ G) ∪ (H \ F)`.
- Status: resolved from C code (cuddZddSetop.c `cuddZddIte`, tautology = `dd->univ[top]`).

### Z-8. Cudd_zddDiffConst: meaning of the non-empty return value
- Doc says: "@return empty if true; a valid pointer different from empty or DD_NON_CONSTANT otherwise." (src_c/cudd/cuddZddSetop.c:208-209)
- Issue: when `P ⊄ Q`, the returned pointer may be a ZDD (which one?) or `DD_NON_CONSTANT` (not a node; must not be referenced).
- Spec choice: relation on emptiness only: result is the empty ZDD iff `P ⊆ Q`.
- Status: resolved from C code (returns `P` when `Q` is empty, a cached `cuddZddDiff` result, or `DD_NON_CONSTANT`). Note **C bug**: the function inserts `DD_NON_CONSTANT` into the computed table under the tag of `cuddZddDiff` (cuddZddSetop.c:259); the next lookup of the same pair, by `Cudd_zddDiffConst` or `Cudd_zddDiff`, dereferences `Cudd_Regular(DD_NON_CONSTANT) == NULL` in `cuddCacheLookup2Zdd` and segfaults (see REPORT).

### Z-9. "Irredundant" (ISOP, Complement); primality
- Doc says: "Computes an irredundant sum of products (ISOP) in ZDD form from BDDs." (src_c/cudd/cuddZddIsop.c:89-90); "builds a ZDD representing an irredundant sum of products for the incompletely specified function defined by the two BDDs L and U" (src_c/doc/cudd.tex.in:643-645)
- Issue: irredundant w.r.t. what (the chosen function, or the interval)? Are cubes prime?
- Spec choice: irredundant w.r.t. the interval's lower bound `L` (removing any cube leaves a cover not containing `L`; this implies plain irredundancy). Primality (each cube a prime implicant of `U`) is not documented; it is checked separately under the name `zdd_isop (undocumented: prime cubes)` and holds in all tested cases. For `Cudd_zddComplement` (ISOP with `L = U = ¬f`) both readings coincide.
- Status: open (documentation); the stronger reading is satisfied by C in all tests.

### Z-10. Cudd_zddSubset1: is the variable kept?
- Doc says: "In terms of combinations, the result is the set of all combinations in which the variable is asserted." (src_c/cudd/cuddZddSetop.c:269-270)
- Issue: "combinations in which the variable is asserted" suggests the sets still contain the variable.
- Spec choice: the sets containing `var`, **with `var` removed** (the positive cofactor).
- Status: resolved from C code (cuddZddSetop.c `zdd_subset1_aux` returns `cuddT(P)` at the variable's level).

### Z-11. Cudd_zddChange
- Doc says: "Substitutes a variable with its complement in a ZDD." (src_c/cudd/cuddZddSetop.c:335)
- Issue: "complement" of a variable in a family is not defined.
- Spec choice: toggles membership of `var` in every set.
- Status: resolved from C code (cuddZddSetop.c `cuddZddChangeAux` swaps then/else at the variable's level).

### Z-12. Cudd_zddProduct / Cudd_zddUnateProduct: what "product of covers" means
- Doc says: "Computes the product of two covers represented by ZDDs." (src_c/cudd/cuddZddFuncs.c:88); "Computes the product of two unate covers represented as ZDDs." (:123)
- Issue: product of covers = pairwise cube conjunction; what happens to contradictory products?
- Spec choice: binate: `{a ∪ b}` over all pairs, dropping those that contain both literals of a variable (the cube is 0); unate: `{a ∪ b}` over all pairs.
- Status: resolved from C code (cuddZddFuncs.c `cuddZddProduct` never combines `f1` with `g0` or `f0` with `g1`).

### Z-13. Division (WeakDiv, Divide, F-variants): definition; empty divisor
- Doc says: "Applies weak division to two covers." (src_c/cudd/cuddZddFuncs.c:156); "Computes the quotient of two unate covers." (:193)
- Issue: the quotient is never defined; division by the empty family is not addressed.
- Spec choice: algebraic division `F/G = ⋂_{g∈G} {f \ g : f ∈ F, g ⊆ f}`; precondition `G ≠ ∅`. (Derived from the C recursions: `Q(F,G) = Q(F1,G1) ∩ Q(F0,G0)` for the top variable of `G`, terminals `F/{∅} = F`, `∅/G = {∅}/G = ∅`, `F/F = {∅}`.)
- Status: resolved from C code (cuddZddFuncs.c `cuddZddWeakDiv`, `cuddZddDivide`); with `G = ∅` C indexes `permZ[CUDD_CONST_INDEX]` (out of bounds), so the precondition is real.

### Z-14. Cudd_zddWeakDiv: "depends on the variable order"
- Doc says: "The result of weak division depends on the variable order." (src_c/cudd/cuddZddFuncs.c:159)
- Issue: for consistent covers with adjacent literal pairs, the recursion computes the order-independent quotient of Z-13 (proof sketch: every branch `Q(F_x, G_x)` equals the restriction of `Q(F, x·G_x)` to sets without the pair's literals).
- Spec choice: order-independent `family_quotient`. Only the identity ZDD order is tested.
- Status: open (doc claim not reproduced; non-identity orders not tested).

### Z-15. Cudd_zddWeakDivF / Cudd_zddDivideF
- Doc says: "Modified version of Cudd_zddWeakDiv." / "Modified version of Cudd_zddDivide." / "This function may disappear in future releases." (src_c/cudd/cuddZddFuncs.c:227-229, 257-259)
- Issue: the modification is not described.
- Spec choice: same result as the unmodified functions. (`cuddZddDivideF` is a copy of `cuddZddDivide` with its own cache tag; `cuddZddWeakDivF` adds a shortcut when the top of `f` lies above all of `g`, which yields the same quotient.)
- Status: resolved from C code (cuddZddFuncs.c).

### Z-16. Cudd_zddComplement: input and output
- Doc says: "Computes a complement cover for a ZDD node." / "[...] then make the complement of the ZDD cover from the complement of the BDD node by using ISOP." (src_c/cudd/cuddZddFuncs.c:285-290)
- Issue: which function is complemented (needs the cover reading, Z-2); properties of the result.
- Spec choice: result is a consistent cover of `¬cover_fn(F)`, irredundant (it is an ISOP). Inputs may be any family (contradictory cubes count as 0, as in `Cudd_MakeBddFromZddCover`).
- Status: resolved from C code (cuddZddFuncs.c `Cudd_zddComplement` = `Cudd_MakeBddFromZddCover` + `Cudd_zddIsop(¬b, ¬b)`).

### Z-17. ISOP precondition L <= U
- Doc says: "The two BDDs L and U represent the lower bound and the upper bound, respectively, of the function." (src_c/cudd/cuddZddIsop.c:90-91)
- Issue: the precondition `L <= U` is implicit; violating it is not documented.
- Spec choice: precondition; generators only produce `L <= U`.
- Status: resolved from C code: when the violation is detected (`U == 0` or `L == 1` in a recursive call) `cuddZddIsop` prints "*** ERROR : illegal condition for ISOP (U < L)." and calls `exit(1)` (cuddZddIsop.c, start of `cuddZddIsop`), terminating the host process.

### Z-18. Cudd_bddIsop vs Cudd_zddIsop
- Doc says: "This procedure is similar to Cudd_zddIsop, but it does not return the ZDD for the cover." (src_c/cudd/cuddZddIsop.c:140-141)
- Issue: "similar": same function?
- Spec choice: `bdd_isop_ok` = `L <= f <= U`; the check additionally requires the same BDD as `Cudd_zddIsop` on the same interval.
- Status: resolved from C code (both use the same Minato–Morreale recursion); holds in all tests.

### Z-19. Cudd_zddCount: "minterms"; overflow
- Doc says: "Counts the number of minterms in a ZDD." / "Returns an integer representing the number of minterms in a ZDD." (src_c/cudd/cuddZddCount.c:92-95)
- Issue: "minterms" of a ZDD = number of sets (cf. "The number of minterms is also the number of combinations in the set.", cuddZddUtil.c:162-163); `int` overflow for more than `INT_MAX` sets is not documented.
- Spec choice: number of sets; overflow out of scope (`nz <= 12`).
- Status: resolved from C code (cuddZddCount.c `cuddZddCountStep` sums path counts in `int`).

### Z-20. Cudd_zddCountMinterm: the `path` parameter
- Doc says: "This procedure takes a parameter path that specifies how many variables are in the support of the function." (src_c/cudd/cuddZddMisc.c:121-123)
- Issue: the relation between `path`, the number of sets and "minterms" is not given.
- Spec choice: `|P| / 2^(nz - path)` (with `nz` the number of ZDD variables in the manager).
- Status: resolved from C code (cuddZddMisc.c `Cudd_zddCountMinterm`).

### Z-21. Cudd_zddDagSize vs Cudd_DagSize
- Doc says: "Counts the number of nodes in a ZDD." / "@deprecated This function duplicates Cudd_DagSize and is only retained for compatibility." (src_c/cudd/cuddZddMisc.c:91-94)
- Issue: `Cudd_DagSize` counts the terminal nodes; `Cudd_zddDagSize` does not (`cuddZddDagInt` returns 0 on constants, cuddZddMisc.c:226-227).
- Spec choice: per the doc, equal to `Cudd_DagSize` (`Family::dag_size`). C deviates (documentation error; see REPORT); the C semantics is checked separately as `zdd_dag_size (C semantics: internal nodes)`.
- Status: resolved from C code — doc/C mismatch.

### Z-22. Cudd_zddPortFromBdd / Cudd_zddPortToBdd variable mapping
- Doc says: "This function assumes that there is a one-to-one correspondence between the BDD variables and the ZDD variables, and that the variable order is the same for both types of variables." (src_c/cudd/cuddZddPort.c:93-96)
- Issue: behaviour when `nz != n` is undefined; PortToBdd's doc has no details (and says it returns "the resulting ZDD").
- Spec choice: precondition `nz == n`, BDD index `i` ↔ ZDD index `i`; PortFromBdd = minterms of `f`, PortToBdd = characteristic function.
- Status: resolved from C code (cuddZddPort.c: `zddPortFromBddStep` uses `dd->univ[expected]` for BDD 1 (so extra ZDD variables become don't-cares); `zddPortToBddStep` creates BDD variables `invpermZ[depth]` for every ZDD level). The "@return ... resulting ZDD" of Cudd_zddPortToBdd (cuddZddPort.c:129) is a doc typo (it returns a BDD).

### Z-23. Cudd_zddSupport returns a BDD indexed by ZDD indices
- Doc says: "@return a BDD consisting of the product of the variables if successful" (src_c/cudd/cuddZddUtil.c:486-487)
- Issue: the BDD variables used are the ones with the ZDD indices; if `nz > n` new BDD variables are created as a side effect.
- Spec choice: positive cube of BDD variables with the same indices as the ZDD support; precondition `n >= nz` (tests use `n == nz`).
- Status: resolved from C code (cuddZddUtil.c `Cudd_zddSupport`: `cuddUniqueInter(dd, i, one, ¬one)` for ZDD index `i`).

### Z-24. Cudd_zddFirstPath / NextPath: encoding and enumeration order
- Doc says: "0 represents an else arc out of a node, 1 represents a then arc out of a node, and 2 stands for the absence of a node. The size of the array equals the number of variables in the manager at the time Cudd_zddFirstCube is called." (src_c/cudd/cuddZddUtil.c:221-225)
- Issue: the array is indexed by variable index (not level); the order of enumeration is unspecified; "Cudd_zddFirstCube" is a typo for Cudd_zddFirstPath; a `2` means the variable is absent from the set (zero-suppressed), so each path is exactly one set.
- Spec choice: relation: the paths are, without repetition and in any order, the canonical paths of the sets of `P` (`zdd_path_of`).
- Status: resolved from C code (cuddZddUtil.c `Cudd_zddFirstPath`: `cube[index]`, else branch first).

### Z-25. Cudd_zddCoverPathToString: characters, odd sizes
- Doc says: "Converts a path of a ZDD representing a cover to a string." / "The string represents an implicant of the cover." (src_c/cudd/cuddZddUtil.c:422-425)
- Issue: the alphabet and the treatment of both literals present / odd number of ZDD variables are undocumented.
- Spec choice: `'1'` (positive literal only), `'0'` (negative only), `'-'` (neither), `'?'` (both), NULL for odd `nz`.
- Status: resolved from C code (cuddZddUtil.c `Cudd_zddCoverPathToString`).

### Z-26. Cudd_zddDivide / Cudd_zddDivideF leave the manager inconsistent
- Doc says: (nothing about manager consistency; `Cudd_DebugCheck` is the documented consistency check)
- Issue: after some calls `Cudd_DebugCheck` reports "wrong number of dead nodes in ZDD". Cause: `cuddZddGetCofactors2` (cuddZddFuncs.c:1437-1454) does not reference `*f1` before computing `*f0`; when both cofactors are the same new node, `cuddUniqueInterZdd` finds it with `ref == 0` and calls `cuddReclaimZdd` on a node that was never dead, decrementing the dead counters.
- Spec choice: results are checked against `family_quotient` (they are correct); the invariant violation is reported as a C bug.
- Status: resolved from C code (C bug).

## Approximation, subsetting, clipping, decomposition (`spec::approx`, IDs P-n)

Sizes below: `DagSize` = `Cudd_DagSize` (counts the constant node); "internal nodes" = `DagSize - 1`.

### P-1. Cudd_UnderApprox / Cudd_RemapUnderApprox / Cudd_BiasedUnderApprox: meaning of `threshold`
- Doc says: only the parameter annotation `threshold` "when to stop approximation" (src_c/cudd/cuddApprox.c:202, 298, 396); the internal functions say "threshold under which approximation stops" (cuddApprox.c:497, 586, 676). The `@details` text never mentions it.
- Issue: is `threshold` a bound on the result size? Is it compared with `Cudd_DagSize` (with the constant) or with internal nodes? What if `f` is already small?
- Spec choice: no size bound on the result. Stop rule: if `DagSize(f) <= threshold` the result is `f` itself. Result must be a subset (`r <= f`).
- Status: resolved from C code. The marking loops start from `info->size = Cudd_DagSize(f)` (cuddApprox.c:909, constant included) and stop as soon as `info->size <= threshold` (cuddApprox.c:1176, 1400, 1701). `info->size` is a *prediction* that is decreased by the estimated savings of each accepted replacement. Nothing guarantees that the prediction is reached or that the real result is that small: the loop also ends when the queue is empty, and all three procedures print "Wrong prediction" when the real size exceeds it (cuddApprox.c:536-538, 625-627, 730-732). Tests: the stop rule held in all cases. `DagSize(r) <= DagSize(f)` also held in all cases; it is recorded as informative only, because it is not promised.

### P-2. All subsetting/supersetting functions: constant inputs
- Doc says: nothing about constant `f`.
- Issue: what do the functions return for 0 and 1?
- Spec choice: a constant `f` is returned unchanged. This is consistent with the subset/superset relations, because for a constant the only subset of 1 that is "approximated" would also be 1; the choice is made explicit in the relations.
- Status: resolved from C code. `if (Cudd_IsConstantInt(f)) return(f);` at cuddApprox.c:510, 599, 691, cuddSubsetHB.c:311 and cuddSubsetSP.c:312 (in cuddSubsetSP.c only after the `threshold` adjustment of P-8).

### P-3. All `numVars` / `nvars` parameters
- Doc says: "The parameter numVars is the maximum number of variables to be used in minterm calculation. The optimal number should be as close as possible to the size of the support of f. However, it is safe to pass the value returned by Cudd_ReadSize for numVars when the number of variables is under 1023 [...] If a 0 parameter is passed then the procedure will compute a value which will avoid overflow" (cuddApprox.c:179-187, and the same text in every sibling). For the short-path functions: "If 0 is passed, then the value returned by Cudd_ReadSize is used." (cuddSubsetSP.c:174-175). The annotation calls it "number of variables in the support of f" (cuddApprox.c:201).
- Issue: it is a heuristic parameter (minterms are counted out of `2^numVars`), but the docs do not say whether values below the support size are legal.
- Spec choice: `numVars` does not constrain the result. Tests use `numVars` in {0, n, |supp f|, n+2}, never a value below the support size.
- Status: open (doc silent on `numVars < |supp f|`). From C code: `info->max = pow(2, numVars)`, with 0 mapped to `DBL_MAX_EXP - 1` (cuddApprox.c:898-907, cuddSubsetHB.c:306-309). For the short-path functions, 0 is mapped to `Cudd_ReadSize` (cuddSubsetSP.c:299-302). There `pathLengthArray` has `numVars+1` entries (cuddSubsetSP.c:315) and is indexed by path lengths (cuddSubsetSP.c:936-945). A `numVars` smaller than the longest root-to-constant path length therefore writes out of bounds, so the C behaviour is undefined. A scratch probe with `numVars=1` on a 3-variable `f` returned NULL instead of crashing.

### P-4. Cudd_UnderApprox / Cudd_OverApprox: `safe` and `quality`
- Doc says: annotations only: `safe` "enforce safe approximation", `quality` "minimum improvement for accepted changes" (cuddApprox.c:203-204).
- Issue: the docs never say what "safe" means (a guaranteed size bound? a guaranteed subset?), or what unit `quality` is in.
- Spec choice: neither parameter constrains the result.
- Status: resolved from C code (semantics), open (intent). A candidate node replacement is accepted iff `(1 - numOnset/minterms) > quality * (1 - savings/size)` (cuddApprox.c:1200-1201). So `quality = 1` accepts only density-increasing replacements, and larger values accept fewer. With `safe`, nodes reached through both parities (`parity == 3`) are never replaced (cuddApprox.c:1182-1185, parity gathered by `gatherInfo(dd, f, numVars, safe)` at cuddApprox.c:515). This presumably prevents the result from growing because both polarities of a node are rebuilt separately. The Remap and Biased variants always gather parity (cuddApprox.c:604, 696) and have no `safe` parameter. Observed: the result was never larger than `f`, with either value of `safe`.

### P-5. Over/superset variants: exact duality with the subset variants
- Doc says: "The procedure is identical to the underapproximation procedure except for the fact that it works on the complement of the given function. Extracting the subset of the complement function is equivalent to extracting the superset of the function." (cuddApprox.c:225-228, 320-323, 420-423; cuddSubsetHB.c:205-208; cuddSubsetSP.c:209-212).
- Issue: does "identical" mean `Over(f) == not(Under(not f))` with the same parameters (an exact functional relation), or only that the method is analogous?
- Spec choice: exact: `over(f, p) == not(under(not f, p))`. This is checked as part of each over/superset item (functions `over_approx`, `remap_over_approx`, `biased_over_approx`, `superset_heavy_branch`, `superset_short_paths`). For `Cudd_SupersetCompress` the doc does not say it (cuddGenCof.c:743-749), so the duality is checked as informative only.
- Status: resolved from C code. Each wrapper returns `Cudd_NotCond(sub(Cudd_Not(f), ..), subset != NULL)` (cuddApprox.c:257-266, 351-360, 455-464; cuddSubsetHB.c:240-248; cuddSubsetSP.c:245-253; cuddGenCof.c:768-770). All dualities held in every test. Doc defect: the `@see` of `Cudd_SupersetCompress` names `Cudd_SupersetRemap`, which does not exist; it should be `Cudd_RemapOverApprox` (cuddGenCof.c:755).

### P-6. Cudd_BiasedUnderApprox / Cudd_BiasedOverApprox: the bias function
- Doc says: "The bias is a function. This procedure tries to approximate where the bias is 0 and preserve the given function where the bias is 1." (cuddApprox.c:370-372). `quality1` / `quality0` are "minimum improvement for accepted changes when b=1 / b=0" (cuddApprox.c:397-398).
- Issue: is `r & b == f & b` guaranteed? For the over variant, is `b` complemented together with `f`?
- Spec choice: preservation on `b` is not required, because the doc says "tries". The over variant uses the same `b` (not complemented).
- Status: resolved from C code. `cuddBiasedUnderApprox(dd, Cudd_Not(f), b, ...)` (cuddApprox.c:457) passes `b` unchanged. The bias only selects which quality threshold applies to a node (`BAapplyBias`, `BAmarkNodes`). Observed: `r & b != f & b` in about 5% of random cases. This is recorded as informative `biased_under_approx/informative:preserves-f-on-b` and is not a deviation.

### P-7. Cudd_SubsetHeavyBranch / Cudd_SupersetHeavyBranch: `threshold`
- Doc says: annotation `threshold` "maximum number of nodes in the subset" (cuddSubsetHB.c:184; "superset" at :235). Body: "throwing away one of the children of each node, starting from the root, until the result is small enough" (cuddSubsetHB.c:158-160).
- Issue: is `threshold` a hard upper bound on the result size? Does it count the constant node?
- Spec choice: no size bound. Stop rule: if `f` has at most `threshold` *internal* nodes, the result is `f`.
- Status: resolved from C code. Node counts exclude constants (`SubsetCountNodesAux` returns 0 for constants, cuddSubsetHB.c:860). Building stops as soon as the running estimate `*size <= threshold` (cuddSubsetHB.c:1155). The heavy-branch walk always keeps at least one path of `f`, so small thresholds cannot be met. Observed:
  - internal nodes of the result were at most `threshold` in every case with `threshold > n`;
  - the bound was exceeded in about 15% of cases with smaller thresholds (informative).
  - The counting convention differs from P-1 (cuddApprox.c counts the constant node).

### P-8. Cudd_SubsetShortPaths / Cudd_SupersetShortPaths: `threshold`, `hardlimit`, `numVars`
- Doc says: "the threshold may not be strictly adhered to [...] The hardlimit specifies whether threshold needs to be strictly adhered to. If it is set to 1, the procedure ensures that result is never larger than the specified limit but may be considerably less than the threshold." (cuddSubsetSP.c:165-171). Annotation: `threshold` "maximum number of nodes in the subset" (cuddSubsetSP.c:190; the superset copy also says "subset", :242). The internal function's comment says "If the threshold is larger than the size of the original BDD, the original BDD is returned." (cuddSubsetSP.c:269-270).
- Issue: does "nodes" include the constant? Are all thresholds legal? Is the hard limit unconditional?
- Spec choice: read the limit as leniently as possible. With `hardlimit` set, the result has at most `threshold` internal nodes (`DagSize - 1 <= threshold`). This is always achievable, because the constant 0 is a subset with no internal node. Any `threshold >= 0` is legal, so NULL counts as a failure.
- Status: resolved from C code, plus two C deviations (see REPORT):
  - **Counting.** The hard-limit counter counts non-constant nodes only (`st_count(subsetNodeTable)` after skipping constants, cuddSubsetSP.c:1524-1531).
  - **Hidden threshold adjustment (undocumented).** If `threshold > numVars`, then `threshold -= numVars` (cuddSubsetSP.c:304-306), after `numVars = 0` has been mapped to `Cudd_ReadSize`. Consequently "threshold larger than the size of f => f is returned" holds only for the adjusted threshold. Observed: `f` was *not* returned in about 10% of cases where `DagSize(f) <= threshold` (informative `unchanged-if-size<=threshold`).
  - **Hard limit is not hard.** `hardlimit` only stops adding more "maxpath" nodes once the count exceeds the threshold (cuddSubsetSP.c:1531-1533). Nodes on shorter paths are always kept, so the result can be larger than `threshold`. The comment of the static `BuildSubsetBdd` admits it: "The procedure may cause the subset to have a larger or smaller number of nodes than the specified threshold" (cuddSubsetSP.c:1193-1195). This contradicts the public doc.
  - **threshold = 0.** C returns NULL with `CUDD_INTERNAL_ERROR` and prints "All computations are bogus, since root has path length greater than max path length within threshold" (cuddSubsetSP.c:384, after `AssessPathLength`). The public doc does not restrict `threshold`.

### P-9. Cudd_SubsetCompress / Cudd_SupersetCompress
- Doc says: "Uses several techniques in series. [...] See Cudd_SubsetShortPaths for a description of the threshold and nvars parameters." (cuddGenCof.c:697-700). Annotation: `threshold` "maximum number of nodes in the subset" (cuddGenCof.c:715).
- Issue: Cudd_SubsetShortPaths has a `hardlimit` flag and Compress does not, so is Compress's threshold a hard limit or not?
- Spec choice: there is no size bound (no hard limit); the result is a subset (superset) of `f`.
- Status: resolved from C code: `Cudd_SubsetShortPaths(dd, f, nvars, threshold, 0)` (no hard limit), then `Cudd_RemapUnderApprox(dd, tmp1, nvars, 0, 0.95)`, then `Cudd_bddSqueeze(dd, tmp2, f)` (cuddGenCof.c:719-729). So the result lies between the remapped subset and `f`. Because of the first step, these functions inherit the threshold-0 NULL failure of P-8.

### P-10. Cudd_bddClippingAnd / Cudd_bddClippingAndAbstract: `direction`
- Doc says: brief "Approximates the conjunction of two BDDs f and g" (cuddClip.c:91). Annotation: `direction` "under (0) or over (1) approximation" (cuddClip.c:107, 144). Nothing else.
- Issue: the brief does not say which way the approximation goes, and the effect of values other than 0 and 1 is not stated.
- Spec choice: `direction == 0` means `r <= f&g` (resp. `r <= ∃cube. f&g`); `direction == 1` means `r >= ...`. Only 0 and 1 are specified and tested.
- Status: resolved from C code. At depth 0 the result is `Cudd_NotCond(one, direction == 0)`: 0 for an under-approximation, 1 for an over-approximation (cuddClip.c:271, 408). The cache tag selects on `direction ?` (cuddClip.c:286, 420). So any nonzero value acts as "over", except that `cuddBddClipAndAbsRecur` passes `(direction == 0)` to the OR step (cuddClip.c:498), which is also consistent with "nonzero = over". Abstraction is done as `not(Clip(not t, not e, !direction))`, which preserves the direction. All tests passed.

### P-11. Cudd_bddClippingAnd / Cudd_bddClippingAndAbstract: `maxDepth` and history dependence
- Doc says: `maxDepth` "maximum recursion depth" (cuddClip.c:106, 143).
- Issue: is the result exact when `maxDepth` is at least the number of variables? Is the result a function of the arguments only?
- Spec choice: exactness is not required. Only the direction relation (P-10) is checked.
- Status: resolved from C code. The remaining depth is decremented at each variable split, and at depth 0 the code returns a constant or one of the operands (cuddClip.c:261-272). The computed-table key, however, is only `(f, g)` (and `cube`); it does **not** include the remaining depth (`cuddCacheLookup2(manager, cacheOp, f, g)`, cuddClip.c:285-290; `cuddCacheLookup(manager, cacheTag, f, g, cube)`, cuddClip.c:420-425). A result cached by an earlier, shallower call is therefore reused by a later deeper call. The result is still a correct approximation in the requested direction, but it depends on the call history in the same manager. It is not exact even when `maxDepth >= n`. Observed once, with seed 7: `f = x3`, `g = not(x1' x2' ...)`, `vars = {}`, `maxDepth = 4 = n`, `direction = 1` returned a strict over-approximation. This matters for differential testing: a port must reproduce the cache to reproduce the results.

### P-12. Cudd_bddClippingAndAbstract: the `cube` argument
- Doc says: `cube` "cube of variables to be abstracted" (cuddClip.c:142). The brief says "The variables are existentially abstracted" (cuddClip.c:127).
- Issue: must the cube be positive? What happens with negative literals or with a non-cube?
- Spec choice: `cube` is the positive cube of a set of variables, and the spec takes the set as a bitmask. Only positive cubes are tested.
- Status: open. Unlike `Cudd_bddExistAbstract`, the clipping code does not validate the cube. It walks `cuddT(cube)` (cuddClip.c:441, 471), so negative literals are silently treated as positive ones, and a non-cube `cube` gives undefined results.

### P-13. Decompositions: return value, array, and order of parts
- Doc says: "the number of conjuncts produced, that is, 2 if successful; 1 if no meaningful decomposition was found; 0 otherwise. [...] If the function returns 0, the array for the conjuncts is not allocated. If the function returns 1, the only factor equals the function to be decomposed." (cuddDecomp.c:136-144, and in all 8 functions).
- Issue: which conjunct is first? Can 0 occur for valid input?
- Spec choice: the parts are unordered. A return value of 0 is rejected (it signals failure).
- Status: resolved from C code. For the conjunctive variants, `[0]` is the refined superset factor (`glocal`) and `[1]` the minimised factor (`hlocal`). The disjunctive variants are `not` of the conjunctive decomposition of `not f` (cuddDecomp.c:257, 439, 557, 718), so their parts come in the same positions. Only out-of-memory paths return 0. All decompositions satisfied the relation in all tests.

### P-14. Decompositions: what is a "meaningful" decomposition
- Doc says: "1 if no meaningful decomposition was found" (cuddDecomp.c:137).
- Issue: "meaningful" is undefined. With two parts, may one of them be the constant 1 (for conjunctions) or 0 (for disjunctions)? May a part equal `f`?
- Spec choice: with two parts, the conjunction (disjunction) of the parts equals `f`, and no part is 1 (resp. 0). A part equal to `f` is allowed.
- Status: resolved from C code. All variants return 2 exactly when both factors differ from `DD_ONE` (cuddDecomp.c:191, 373, 491, 649). The resulting notion of "meaningful" is weak and inconsistent across variants. On `f = 0`:
  - `Cudd_bddApproxConjDecomp` and `Cudd_bddIterConjDecomp` return 2 parts `[0, 0]`;
  - `Cudd_bddGenConjDecomp` and `Cudd_bddVarConjDecomp` return 1 part `[0]`.
  Dually, on `f = 1`, ApproxDisj and IterDisj return `[1, 1]` (scratch probe).

### P-15. Cudd_bddVarConjDecomp / Cudd_bddVarDisjDecomp: the variable and the order
- Doc says: "the decomposition is (f+x)(f+x'). The variable is chosen so as to balance the sizes of the two conjuncts and to keep them small." (cuddDecomp.c:571-573); and "f*x + f*x'" for the disjunctive variant (cuddDecomp.c:692-694).
- Issue: must `x` be in the support of `f`? In which order are the parts returned?
- Spec choice: with two parts, they are `{f+x, f+x'}` (resp. `{f x, f x'}`) for some variable `x`, in either order. That `x` is in the support of `f` is checked as informative only.
- Status: resolved from C code. The candidates are the variables of `Cudd_Support(f)` (cuddDecomp.c:600-630); a constant `f` gives 1 part. The order is `[f+x, f+x']`. Because VarDisj is the complement of VarConj applied to `not f`, it returns `[f x', f x]`, which is the reverse of the doc's formula order. Observed: `x` was always in the support.

## Variable reordering and the order API (`spec::order`, IDs O-n)

### O-1. What reordering promises
- Doc says: "Main dynamic reordering routine." / "@sideeffect Changes the variable order for all diagrams and clears the cache." (src_c/cudd/cuddReorder.c:100-125).
- Issue: no method promises a particular order or size; that functions are preserved is implicit.
- Spec choice: properties only. Every DD keeps its function, the order is a permutation, `ReadPerm`/`ReadInvPerm` are inverse, and `Cudd_ShuffleHeap` gives exactly the requested order. Sizes and specific orders are never compared.
- Status: resolved (convention).

### O-2. Undocumented methods: linear sifting and lazy sifting
- Doc says: the user manual lists the methods from `CUDD_REORDER_NONE` to `CUDD_REORDER_EXACT` (src_c/doc/cudd.tex.in:760-863). `CUDD_REORDER_LINEAR`, `CUDD_REORDER_LINEAR_CONVERGE` and `CUDD_REORDER_LAZY_SIFT` exist only in cudd.h.
- Issue: are the undocumented methods valid arguments, and do they preserve functions?
- Spec choice: they are checked like the documented methods (functions preserved).
- Status: resolved from C code, **corrected 2026-12-14 (META)**. Lazy sifting preserves BDDs and ADDs. Linear
  sifting (`CUDD_REORDER_LINEAR`, `CUDD_REORDER_LINEAR_CONVERGE`) does **not** preserve them in terms of the
  original variables. It applies linear (XOR) transformations, so afterwards a node's index denotes a linear
  combination of the original variables, and the projection functions `dd->vars[i]` are rewritten to match (see
  CD-086). As a result, `Cudd_Eval` with an assignment to the original variables can disagree with the function
  built before the reordering: 164 of 5,760 points in META's test. C and the port give exactly the same results
  (`difftest/tests/meta_c_classify.rs::linear_sifting_eval_matches_c`, on trans-v2-meta). Inside the manager,
  the transformed world stays consistent: rebuilding a function from the projection functions gives the same
  handle (115/115). This is CUDD's linear-transform semantics, not a defect. The earlier statement "all three
  preserve BDDs and ADDs" was wrong for the linear methods. Linear sifting does preserve the variable flags
  (`var_flags@reorder`).

### O-3. Return value of symmetric sifting
- Doc says: "@return 1 in case of success; 0 otherwise. In the case of symmetric sifting (with and without convergence) returns 1 plus the number of symmetric variables, in case of success." (cuddReorder.c:119-121; ZDD: cuddZddReord.c:120-122).
- Issue: "number of symmetric variables" is not defined for partially symmetric functions.
- Spec choice: checked only on totally symmetric functions with full support (every variable is symmetric), where the count is `n`.
- Status: resolved from C code: C returns 1 (`cuddTreeSifting` discards the count). This is a deviation (`reduce_heap@symm_return`, `zdd_reduce_heap@symm_return`).

### O-4. Group constraints of Cudd_MakeTreeNode
- Doc says: "MTR_FIXED: ... the variables in the group must stay contiguous and in the same relative order"; MTR_DEFAULT groups may be reordered internally (src_c/cudd/cuddAPI.c, Cudd_MakeTreeNode; mtr.h).
- Issue: what "same relative order" means for a fixed group that contains subgroups.
- Spec choice: every group stays contiguous. A fixed group keeps the relative order of its blocks, where a block is a maximal proper subgroup or a single variable outside every subgroup.
- Status: resolved from C code (all group methods satisfy it).

### O-5. Cudd_ShuffleHeap with a group tree
- Doc says: "Reorders variables according to given permutation." (cuddReorder.c:279-284). Groups are not mentioned.
- Issue: may ShuffleHeap break a group?
- Spec choice: either the order becomes exactly the permutation, or the call returns 0, leaves the order unchanged, and the permutation breaks a group.
- Status: resolved from C code (`ddCheckPermuation`).

### O-6. Cudd_ReadReorderings: which calls count
- Doc says: "The number includes both the calls to Cudd_ReduceHeap from the application program and those automatically performed by the package. However, calls that do not even initiate reordering are not counted." (cuddAPI.c:1917-1923).
- Issue: does `CUDD_REORDER_NONE` or the `minsize` early return "initiate" reordering?
- Spec choice: NONE and the `minsize` early return are not counted; every real method is counted once.
- Status: resolved from C code.

### O-7. ZDD realignment: which ZDD variables belong to BDD variable i
- Doc says: "the ZDD variables from M*i to (M+1)*i-1 are reagarded as corresponding to BDD variable i" (cuddAPI.c:1163-1165).
- Issue: `(M+1)*i-1` is a typo. For `i = 0` it is `-1`.
- Spec choice: the ZDD variables of BDD variable `i` are `M*i .. M*i+M-1`, as `Cudd_zddVarsFromBddVars` creates them.
- Status: resolved from C code (cuddZddAlignToBdd).

### O-8. Automatic reordering: when exactly it triggers
- Doc says: "Sets the threshold for the next dynamic reordering. The threshold is in terms of number of nodes and is in effect only if reordering is enabled." (cuddAPI.c:4086-4089).
- Issue: is the comparison `>=` or `>`, before or after the node is created? Are dead nodes counted?
- Spec choice: a pre-reordering hook sees `keys - dead >= threshold`. Without a reordering, the live count may end exactly at the threshold, because the test runs before a node is created.
- Status: resolved from C code (cuddTable.c:1188-1190). Deviation: with fewer than 10 live nodes, the automatic call `Cudd_ReduceHeap(..., 10)` returns early and the operation returns NULL with `CUDD_NO_ERROR` (`autodyn@small_threshold`).

### O-9. Methods accepted by Cudd_zddReduceHeap
- Doc says: the ZDD methods are "CUDD_REORDER_SIFT; CUDD_REORDER_SIFT_CONVERGE; CUDD_REORDER_SYMM_SIFT; CUDD_REORDER_SYMM_SIFT_CONV" plus random and pivot (src_c/doc/cudd.tex.in:948-961).
- Issue: what an unsupported method does.
- Spec choice: an unsupported method either returns 0 and changes nothing, or works like a supported method (families preserved).
- Status: resolved from C code. C also accepts the linear methods, which change the families (deviation `zdd_reduce_heap@linear`).

### O-10. Cudd_SetMaxReorderings: what it limits
- Doc says: "Sets the maximum number of times reordering may be invoked. The default value is (practically) infinite." (cuddAPI.c:1958-1960).
- Issue: explicit calls or automatic ones? BDD and ZDD alike?
- Spec choice: automatic reorderings of BDDs and ZDDs are limited; explicit `Cudd_ReduceHeap` calls are not.
- Status: resolved from C code. Only BDD autodyn decrements the counter, so ZDD autodyn ignores the limit (deviation `max_reorderings_zdd`).

### O-11. ZDD realignment after Cudd_ShuffleHeap
- Doc says: "Enables realignment of the ZDD variable order to the BDD variable order after the BDDs and ADDs have been reordered." (cuddAPI.c:1158-1159). The condition sentence names only `Cudd_ReduceHeap` (cuddAPI.c:1161-1162).
- Issue: `Cudd_ShuffleHeap` also reorders the BDDs. Does it realign?
- Spec choice: it does ("after the BDDs ... have been reordered").
- Status: open. C realigns only in `Cudd_ReduceHeap` (cuddReorder.c:245), so `zdd_realign@shuffle_heap` fails.

## dddmp (`spec::dddmp`, IDs D-n)

### D-1. Where the dddmp documentation is
- Doc says: the doc comments of `src_c/dddmp/*.c`. `dddmpDoc.txt` is corrupted, and the HTML manual is generated from the comments.
- Spec choice: the comments are the reference.
- Status: resolved.

### D-2. ADD store/load modes
- Doc says: "Dumping is either in text or binary form." (dddmpStoreBdd.c:115-116). The ADD functions say the same through `DddmpCuddDdArrayStoreBdd`.
- Issue: ADD binary mode is not implemented ("ADD store is supported only in text mode").
- Spec choice: ADD round trips are checked in text mode only.
- Status: resolved from C code.

### D-3. The variable-matching modes
- Doc says: "varMatchMode=DDDMP_VAR_MATCHIDS has a meaning similar to DDDMP_VAR_MATCHNAMES, but integer auxiliary IDs are used instead of strings" (dddmpLoad.c:162-165).
- Issue: `DDDMP_VAR_MATCHIDS` is listed twice. The second mention means `DDDMP_VAR_MATCHAUXIDS`.
- Spec choice: `varmatchauxids[j]` is the aux id of reading-manager variable `j`, by analogy with `varmatchnames`.
- Status: resolved. C builds the inverse table only for the reading variables whose index is in the file's support (deviation `dddmp_load@matchauxids_*`).

### D-4. DDDMP_VAR_COMPOSEIDS: how the array is indexed
- Doc says: "uses the additional varcomposeids parameter is used as array of variable ids to be composed with ids stored in file ... All arrays are sorted according to IDs." (dddmpLoad.c:167-176).
- Issue: indexed by stored id or by reading id?
- Spec choice: `composeids[i]` is the new index of stored variable `i`.
- Status: resolved from C code (checks pass).

### D-5. Header fields
- Doc says: "Returns main information regarding DD type stored in the file, the variable ordering used, the number of variables, etc." (dddmpLoad.c:369-372).
- Issue: is `varIds` the support or all variables? In what order?
- Spec choice: the support indices of all roots together, increasing; `nVars` is the size of the storing manager.
- Status: resolved from C code.

### D-6. CNF store: what the clauses denote
- Doc says: "Three methods are allowed: NodeByNode ...; MaxtermByMaxterm ...; Best ..." (dddmpStoreCnf.c:136-144). "OUT: number of clause stored", "OUT: number of new variable created" (196-197).
- Issue: the semantics of the auxiliary variables and the output format are not stated.
- Spec choice: DIMACS. `f(x) = ∃aux. CNF(x, aux)`. `clauseN` is the number of clauses, the `p cnf` line agrees, and auxiliary ids are below `idInitial + varNewN`.
- Status: resolved. Deviations: node mode is wrong when the order is not the identity, and constants give `p cnf -1 0` (`dddmp_store_cnf@node`, `@constant`).

### D-7. CNF load modes
- Doc says: "IFF mode == 0 Return the Clauses without Conjunction; IFF mode == 1 Return the sets of BDDs without Quantification; IFF mode == 2 Return the sets of BDDs AFTER Existential Quantification" (dddmpLoadCnf.c:79-85).
- Issue: the number of roots, and the variables the auxiliary CNF ids map to, are not stated.
- Spec choice: mode 2 returns `f`; mode 1 returns one BDD `g` with `∃aux. g = f`; mode 0 returns clause BDDs whose conjunction, after quantification, is `f`. Auxiliary variables are new manager variables.
- Status: resolved. Mode 0 returns success with a NULL root array (deviation `dddmp_load_cnf@mode0`).

## Printing and dumping (`spec::io`, IDs I-n)

### I-1. Output syntax is not documented
- Doc says: the functions describe *what* is printed, not the syntax.
- Spec choice: parse leniently, following the token layout C uses, and check the documented claim semantically. Default input names (when `inames` is NULL) are accepted as `i` (dot, BLIF), `x<i>` (factored forms) and `v<i>` (DDcal).
- Status: resolved (convention).

### I-2. Minterm patterns: by index or by level
- Doc says: "Prints a disjoint sum of product cover" (cuddUtil.c:128-131).
- Spec choice: character `i` of a pattern is the variable with index `i`.
- Status: resolved from C code.

### I-3. Cudd_bddPrintCover: what a "prime implicant" is
- Doc says: "Each product is a prime implicant obtained by expanding the product corresponding to a path from node to the constant one." (cuddUtil.c:163-166).
- Spec choice: each product is a prime implicant of `u`, and `l <= union <= u`.
- Status: resolved from C code (checks pass).

### I-4. Cudd_zddPrintMinterm patterns
- Doc says: "Prints a disjoint sum of product form for a ZDD." (cuddZddUtil.c:94).
- Spec choice: position `i` is ZDD variable `i`; a product denotes the sets whose characteristic vectors match it.
- Status: resolved from C code.

### I-5. Cudd_PrintDebug: the "list of nodes"
- Doc says: "pr = 3 : prints counts + list of nodes" (cuddUtil.c:288-291).
- Issue: are constants listed?
- Spec choice: the internal nodes, or the constant itself for a constant DD.
- Status: resolved from C code.

### I-6. Cudd_PrintTwoLiteralClauses format
- Doc says: "The argument "names" can be NULL, in which case the variable indices are printed." (cuddEssent.c:349-352).
- Spec choice: one clause per line, `[~]i` or `[~]i | [~]j`. The clauses must satisfy the `Cudd_FindTwoLiteralClauses` relation (B-13).
- Status: resolved from C code.

### I-7. Dot output and its arc convention
- Doc says: "solid line: THEN arcs; dotted line: complement arcs; dashed line: regular ELSE arcs." (cuddExport.c:289-293). The ZDD version has no dotted arcs (cuddZddUtil.c:566-569).
- Spec choice: parse the CUDD layout (level chain, rank groups, output edges, constant labels). An arc without a style is solid.
- Status: resolved from C code.

### I-8. DDcal syntax
- Doc says: "Writes a DDcal file representing the argument BDDs." (cuddExport.c:690-695).
- Spec choice: `*`, `+`, postfix `'`. The first line lists the inputs, separated by ` * `. It is absent when there are no variables (C then prints nothing, not even a newline).
- Status: resolved from C code.

### I-9. Constants in factored forms
- Doc says: nothing about constant outputs.
- Spec choice: `CONST1`/`CONST0` (`Cudd_DumpFactoredForm`) and `true`/`false` (`Cudd_FactoredFormString`) are accepted.
- Status: resolved from C code.

### I-10. Cudd_PrintDebug of the zero DD
- Doc says: "The statistics are printed if pr > 0." (cuddUtil.c:286).
- Issue: C prints `: is the zero DD` instead of the statistics for the zero BDD/ADD (cuddUtil.c:329-333).
- Spec choice: the documented statistics (1 node, 1 leaf, 0 minterms) are required.
- Status: open, kept as a deviation (`print_debug@zero`).

## Manager, limits, hooks, parameters (`spec::mgr`, IDs M-n)

### M-1. The error code is sticky
- Doc says: "Returns the code of the last error." (cuddAPI.c:3951-3952).
- Spec choice: a successful call does not clear the code; only `Cudd_ClearErrorCode` does.
- Status: resolved from C code.

### M-2. Cudd_SetMaxLive and the *Limit functions: how hard the limit is
- Doc says: "When this number is exceeded, the package returns NULL." (cuddAPI.c:4168-4170). "NULL if the intermediate result blows up or more new nodes than `limit` are required." (cuddBddIte.c:337-339).
- Issue: C checks the limit only when the free list of nodes is empty (cuddTable.c:234-249), so results can exceed the limit by up to a memory chunk.
- Spec choice: hard limit. A non-NULL result may not need more nodes than allowed, and NULL comes with `CUDD_TOO_MANY_NODES`.
- Status: open. The C behaviour is a deviation (`bdd_and_limit`, `max_live`).

### M-3. Cudd_SetMaxMemory: which error code
- Doc says: "When this number is exceeded, the package returns NULL." (cuddAPI.c:4207-4209).
- Spec choice: a NULL result comes with `CUDD_MAX_MEM_EXCEEDED` or `CUDD_MEMORY_OUT`. The setter returns the previous limit.
- Status: resolved from C code.

### M-4. Termination callback and time limit: "from time to time"
- Doc says: "called from time to time to decide whether computation should be abandoned" (cuddAPI.c:852-854). "CUDD checks for expiration from time to time." (cudd.tex.in:1022-1026).
- Spec choice: a result is either exact, or NULL with `CUDD_TERMINATION` (resp. `CUDD_TIMEOUT_EXPIRED`) and a consistent manager. Abandoning is not required.
- Status: resolved from C code.

### M-5. Hook arguments
- Doc says: "The second argument is one of "DD," "BDD," and "ZDD."" (cudd.tex.in:997-999).
- Spec choice: reordering hooks receive "BDD" (`Cudd_ReduceHeap`) or "ZDD" (`Cudd_zddReduceHeap`), and the method as the third argument (pre hooks). GC hooks receive "DD". Rounds are complete: all pre functions, then all post functions, in insertion order.
- Status: resolved from C code. GC hooks are called even when there is nothing to collect.

### M-6. Cudd_SetMinHit units
- Doc says: "Sets the hit rate that causes resizinig of the computed table." (cuddAPI.c:1551-1552).
- Spec choice: a percentage. The getter returns the value set (C converts it to a ratio and back).
- Status: resolved from C code.

### M-7. Do variable flags follow the variable through reordering?
- Doc says: "Sets a variable type to primary input", "Prevents sifting of a variable" (cuddAPI.c:4228-4560). The flags are properties of variables, but C stores them per level (`subtables[perm[index]]`).
- Spec choice: they follow the variable. Every predicate answers the same for each index before and after any reordering.
- Status: resolved from C code. Swaps move the flags, including in linear sifting (`var_flags@reorder` passes).

### M-8. Cudd_IncreaseTimeLimit without a limit
- Doc says: "Increases the time limit for the manager." (cuddAPI.c:790-792).
- Issue: what happens when no limit is set.
- Spec choice: the limit becomes the increment.
- Status: resolved from C code (cuddAPI.c:805-806).

### M-9. Cudd_bddVarIsBound: polarity
- Doc says: "@brief Tells whether a variable can be sifted. @details This function returns 1 if a variable is enabled for sifting. Initially all variables can be sifted. This function returns 0 if there has been a previous call to Cudd_bddBindVar for that variable not followed by a call to Cudd_bddUnbindVar." (cuddAPI.c:4283-4291).
- Issue: the function's name suggests the opposite ("is bound").
- Spec choice: the doc text: 1 = can be sifted.
- Status: open, kept as a deviation. C returns the `bindVar` flag (1 after `Cudd_bddBindVar`) (`bdd_var_is_bound`).

## Remaining documented functions (`spec::extra`, IDs X-n)

### X-1. Cudd_addRead / Cudd_bddRead: indices and unlisted entries
- Doc says: "The first line of the input contains the numbers of rows and columns. ... Each foreground element is described by two integers, i.e., the row and column number, and a real number" and "On output, they hold the numbers of row and column variables actually used by the matrix" (cuddRead.c:91-104).
- Issue: the doc does not say whether row and column numbers start at 0 or 1, how many variables "actually used" means, or what the ADD is at codes beyond the matrix (`m` not a power of 2).
- Spec choice: indices from 0; `nx` is the smallest `k` with `2^k >= m` (0 for one row); the background everywhere that is not listed, including codes beyond the matrix.
- Status: resolved from C code ("row and column numbers start from 0", cuddRead.c:172-176).

### X-2. Cudd_DumpDaVinci: the term format and the edge colours
- Doc says: "Writes a daVinci file representing the argument BDDs. ... uses a minimal unique subset of the hexadecimal address of a node as name for it." (cuddExport.c:571-577).
- Issue: the daVinci term syntax is external, and the doc does not say how THEN/ELSE edges and complement arcs are shown.
- Spec choice: `l(id, n("internal", [a("OBJECT", var), ...], [e("then", ...), e("else", ...)]))`, `n("constant", [a("OBJECT", value)])`, `r(id)` for a repeated node, one root `n("root", ...)` per output; a red edge is complemented (blue THEN, green regular ELSE). The read-back function is compared, not the text.
- Status: resolved from C code (cuddExport.c:640-650, 1160-1205).

### X-3. Cudd_zddPrintCover: encoding, and covers with redundant cubes
- Doc says: "Prints a sum of products from a ZDD representing a cover." (cuddZddUtil.c:120).
- Issue: the cover encoding is documented elsewhere (`Cudd_zddIsop`, `Cudd_MakeBddFromZddCover`: two ZDD variables per BDD variable); the doc does not say what is printed for a set of cubes where one cube contains another (a ZDD node with equal children).
- Spec choice: ZDD variable 2i is the positive and 2i+1 the negative literal of BDD variable i; one line per cube, one character per BDD variable, value 1, for every set of cubes.
- Status: partly open. C prints `@` ("should never happen") for a node with equal children (`zdd_print_cover`, deviation).

### X-4. Reordering reports: format and sizes
- Doc says: `Cudd_StdPreReordHook` "Prints on the manager's stdout reordering method and initial size."; `Cudd_StdPostReordHook` "Prints on the manager's stdout final size and reordering time." (cuddAPI.c:3602, 3694).
- Issue: the text, the method names and the meaning of "size" are not documented.
- Spec choice: `<BDD|ZDD> reordering with <method>: from <initial> to ... <final> nodes in <t> sec`, the method names of the C switch (`converging` prefix for the converging variants), sizes as `Cudd_ReadNodeCount` / `Cudd_zddReadNodeCount` before and after.
- Status: resolved from C code (cuddAPI.c:3611-3720).

### X-5. Enabling or disabling reporting twice
- Doc says: "Enables reporting of reordering stats. ... Installs functions in the pre-reordering and post-reordering hooks." (cuddAPI.c:3726-3731); `Cudd_ReorderingReporting` "Returns 1 if reporting of reordering stats is enabled" (cuddAPI.c:3778).
- Issue: a second enable installs nothing new (`Cudd_AddHook` returns 2 for a hook already present) and a disable without enable fails; the doc is silent on both.
- Spec choice: only alternating sequences starting with enable are checked; the last call decides the state.
- Status: resolved from C code (cuddAPI.c:3736-3790, Cudd_AddHook).

### X-6. Default names of the dddmp prefix, BLIF and SMV stores
- Doc says: "If the argument inputNames is non-null, it is assumed to hold the pointers to the names of the inputs. Similarly for outputNames." (dddmpStoreMisc.c:467-469).
- Issue: the names used without them are not documented.
- Spec choice: `inNode<i>` for variable index i, `outNode<i>` for root i.
- Status: resolved from C code (dddmpStoreMisc.c:549, 571).

### X-7. The prefix notation
- Doc says: "(OR f (AND v T) (AND (NOT v) E)) ... Comments (COMMENT) are added at the beginning ... A buffer (BUF) is add on the output to cope with complemented functions." (dddmpStoreMisc.c:470-479).
- Issue: constants are not described.
- Spec choice: `vss` is 0 and `vdd` is 1 (`(OR node vss vdd)` for the constant 1); `(AND f a b)` and `(OR f a b)` define `f`.
- Status: resolved from C code (dddmpStoreMisc.c:745-765).

### X-8. "SMV notation"
- Doc says: "Writes a dump file representing the argument BDD in a SMV notation." (dddmpStoreMisc.c:1167-1168).
- Issue: SMV requires every `DEFINE` assignment to end with `;`; C writes `;` only after the constant's definition.
- Spec choice: the expressions are read back leniently (`dddmp_store_smv`), and the terminator is checked separately (`dddmp_store_smv@syntax`).
- Status: open, kept as a deviation (`dddmp_store_smv@syntax`).

### X-9. Dddmp_Text2Bin / Dddmp_Bin2Text
- Doc says: "Converts from ASCII to binary format. A BDD array is loaded and and stored to the target file." (dddmpConvert.c:66-69).
- Issue: variable matching and the header of the result are not documented.
- Spec choice: loading the result by IDs gives the stored roots in order, and the header names the target mode (`.mode B` / `.mode A`).
- Status: resolved from C code (dddmpConvert.c:88-104: MATCHIDS load, `DDDMP_VARIDS` store).

### X-10. Cudd_addHarwell: indices and variable order
- Doc says: "Reads in a matrix in the format of the Harwell-Boeing benchmark suite. The variables are ordered as follows: x\[0\] y\[0\] x\[1\] y\[1\] ... 0 is the most significant bit." (cuddHarwell.c:87-94).
- Issue: the function also takes `bx, sx, by, sy` like `Cudd_addRead`, which contradicts a fixed interleaving. The doc does not say which Harwell-Boeing types are accepted, nor that the file's 1-based indices become 0-based codes.
- Spec choice: the variable of x\[i\] is `bx + i*sx` and of y\[i\] `by + i*sy`; the documented order is the case `bx = 0, sx = 2, by = 1, sy = 2`. Only `RUA` matrices without right-hand sides are checked, row i of the file being code i-1, and absent entries are 0.
- Status: resolved from C code (cuddHarwell.c:196-201 type checks, 303-350 variable creation, 405 `rowind[i] = u - 1`).

### X-11. Cudd_PrintGroupedOrder: the list syntax
- Doc says: "Prints on the manager's stdout a parenthesized list that describes the variable groups." (cuddAPI.c:3799-3800); `Mtr_PrintGroupedOrder`: "After each group, the group's flag are printed, preceded by a `|'." (mtrGroup.c:614).
- Issue: the separator between members and the place of the flags are not documented.
- Spec choice: members (variable indices by level, or groups) separated by `,`; flags `|F`, `|N`, `|S` inside the group's parentheses, before `)`; no tree: one flat list.
- Status: resolved from C code (cuddAPI.c:3819-3828, mtrGroup.c:643-690). C omits the `,` after a group that is followed by exactly one level (`print_grouped_order`, deviation).
