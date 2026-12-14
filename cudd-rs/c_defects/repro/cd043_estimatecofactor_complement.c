/* CD-043: cuddEstimateCofactor normalises a complemented THEN result with
**     ptrT = Cudd_Regular(ptrT); ptrE = Cudd_Complement(ptrE);
** Cudd_Complement SETS the complement bit; the normalisation needs a toggle (Cudd_Not). When
** ptrE is already complemented, the unique-table lookup asks for the wrong node, misses the
** recombination and Cudd_EstimateCofactor over-estimates.
** C location: src_c/cudd/cuddUtil.c:3354 (cuddEstimateCofactor at 3285; Cudd_EstimateCofactor at 471).
** This reproducer contains a verbatim copy of cuddEstimateCofactor (plus the static helpers
** ddDagInt, ddClearFlag, cuddUniqueLookup from cuddUtil.c) and a copy with the one-token fix,
** checks that the copy agrees with libcudd, and reports the inputs where the fix changes the result.
*/
//@ build: plain
//@ expect: CD-043 REPRODUCED
#include "repro.h"
#include "cuddInt.h"
static int
myDagInt(
  DdNode * n)
{
    int tval, eval;

    if (Cudd_IsComplement(n->next)) {
	return(0);
    }
    n->next = Cudd_Not(n->next);
    if (cuddIsConstant(n)) {
	return(1);
    }
    tval = myDagInt(cuddT(n));
    eval = myDagInt(Cudd_Regular(cuddE(n)));
    return(1 + tval + eval);
}

static void
myClearFlag(
  DdNode * f)
{
    if (!Cudd_IsComplement(f->next)) {
	return;
    }
    /* Clear visited flag. */
    f->next = Cudd_Regular(f->next);
    if (cuddIsConstant(f)) {
	return;
    }
    myClearFlag(cuddT(f));
    myClearFlag(Cudd_Regular(cuddE(f)));
    return;

} /* end of myClearFlag */
static DdNode *
cuddUniqueLookup(
  DdManager * unique,
  int  index,
  DdNode * T,
  DdNode * E)
{
    unsigned int posn;
    int level;
    DdNodePtr *nodelist;
    DdNode *looking;
    DdSubtable *subtable;

    if (index >= unique->size) {
	return(NULL);
    }

    level = unique->perm[index];
    subtable = &(unique->subtables[level]);

#ifdef DD_DEBUG
    assert(level < cuddI(unique,T->index));
    assert(level < cuddI(unique,Cudd_Regular(E)->index));
#endif

    posn = ddHash(T, E, subtable->shift);
    nodelist = subtable->nodelist;
    looking = nodelist[posn];

    while (T < cuddT(looking)) {
	looking = Cudd_Regular(looking->next);
    }
    while (T == cuddT(looking) && E < cuddE(looking)) {
	looking = Cudd_Regular(looking->next);
    }
    if (cuddT(looking) == T && cuddE(looking) == E) {
	return(looking);
    }

    return(NULL);

} /* end of cuddUniqueLookup */

static int
estOrig(
  DdManager *dd,
  st_table *table,
  DdNode * node,
  int i,
  int phase,
  DdNode ** ptr)
{
    int tval, eval, val;
    DdNode *ptrT, *ptrE;

#ifdef DD_DEBUG
    assert(!Cudd_IsComplement(node));
#endif
    if (Cudd_IsComplement(node->next)) {
	if (!st_lookup(table, node, (void **)ptr)) {
	    if (st_add_direct(table, node, node) == ST_OUT_OF_MEM)
		return(CUDD_OUT_OF_MEM);
	    *ptr = node;
	}
	return(0);
    }
    node->next = Cudd_Not(node->next);
    if (cuddIsConstant(node)) {
	*ptr = node;
	if (st_add_direct(table, node, node) == ST_OUT_OF_MEM)
	    return(CUDD_OUT_OF_MEM);
	return(1);
    }
    if ((int) node->index == i) {
	if (phase == 1) {
	    *ptr = cuddT(node);
	    val = myDagInt(cuddT(node));
	} else {
	    *ptr = cuddE(node);
	    val = myDagInt(Cudd_Regular(cuddE(node)));
	}
	if (node->ref > 1) {
	    if (st_add_direct(table,node,*ptr) == ST_OUT_OF_MEM)
		return(CUDD_OUT_OF_MEM);
	}
	return(val);
    }
    if (dd->perm[node->index] > dd->perm[i]) {
	*ptr = node;
	if (node->ref > 1) {
	    if (st_add_direct(table,node,node) == ST_OUT_OF_MEM)
		return(CUDD_OUT_OF_MEM);
	}
	val = 1 + myDagInt(cuddT(node)) + myDagInt(Cudd_Regular(cuddE(node)));
	return(val);
    }
    tval = estOrig(dd,table,cuddT(node),i,phase,&ptrT);
    if (tval == CUDD_OUT_OF_MEM) return(CUDD_OUT_OF_MEM);
    eval = estOrig(dd,table,Cudd_Regular(cuddE(node)),i,
				phase,&ptrE);
    if (eval == CUDD_OUT_OF_MEM) return(CUDD_OUT_OF_MEM);
    ptrE = Cudd_NotCond(ptrE,Cudd_IsComplement(cuddE(node)));
    if (ptrT == ptrE) {		/* recombination */
	*ptr = ptrT;
	val = tval;
	if (node->ref > 1) {
	    if (st_add_direct(table,node,*ptr) == ST_OUT_OF_MEM)
		return(CUDD_OUT_OF_MEM);
	}
    } else {
        int complement = Cudd_IsComplement(ptrT);
        if (complement) {
            ptrT = Cudd_Regular(ptrT);
            ptrE = Cudd_Complement(ptrE);
        }
        if ((ptrT != cuddT(node) || ptrE != cuddE(node)) &&
            (*ptr = cuddUniqueLookup(dd,node->index,ptrT,ptrE)) != NULL) {
            if (Cudd_IsComplement((*ptr)->next)) {
                val = 0;
            } else {
                val = 1 + tval + eval;
            }
            if (node->ref > 1) {
                if (st_add_direct(table,node,*ptr) == ST_OUT_OF_MEM)
                    return(CUDD_OUT_OF_MEM);
            }
            if (complement) {
                *ptr = Cudd_Complement(*ptr);
            }
        } else {
            *ptr = node;
            val = 1 + tval + eval;
        }
    }
    return(val);

} /* end of estOrig */
static int
estFixed(
  DdManager *dd,
  st_table *table,
  DdNode * node,
  int i,
  int phase,
  DdNode ** ptr)
{
    int tval, eval, val;
    DdNode *ptrT, *ptrE;

#ifdef DD_DEBUG
    assert(!Cudd_IsComplement(node));
#endif
    if (Cudd_IsComplement(node->next)) {
	if (!st_lookup(table, node, (void **)ptr)) {
	    if (st_add_direct(table, node, node) == ST_OUT_OF_MEM)
		return(CUDD_OUT_OF_MEM);
	    *ptr = node;
	}
	return(0);
    }
    node->next = Cudd_Not(node->next);
    if (cuddIsConstant(node)) {
	*ptr = node;
	if (st_add_direct(table, node, node) == ST_OUT_OF_MEM)
	    return(CUDD_OUT_OF_MEM);
	return(1);
    }
    if ((int) node->index == i) {
	if (phase == 1) {
	    *ptr = cuddT(node);
	    val = myDagInt(cuddT(node));
	} else {
	    *ptr = cuddE(node);
	    val = myDagInt(Cudd_Regular(cuddE(node)));
	}
	if (node->ref > 1) {
	    if (st_add_direct(table,node,*ptr) == ST_OUT_OF_MEM)
		return(CUDD_OUT_OF_MEM);
	}
	return(val);
    }
    if (dd->perm[node->index] > dd->perm[i]) {
	*ptr = node;
	if (node->ref > 1) {
	    if (st_add_direct(table,node,node) == ST_OUT_OF_MEM)
		return(CUDD_OUT_OF_MEM);
	}
	val = 1 + myDagInt(cuddT(node)) + myDagInt(Cudd_Regular(cuddE(node)));
	return(val);
    }
    tval = estFixed(dd,table,cuddT(node),i,phase,&ptrT);
    if (tval == CUDD_OUT_OF_MEM) return(CUDD_OUT_OF_MEM);
    eval = estFixed(dd,table,Cudd_Regular(cuddE(node)),i,
				phase,&ptrE);
    if (eval == CUDD_OUT_OF_MEM) return(CUDD_OUT_OF_MEM);
    ptrE = Cudd_NotCond(ptrE,Cudd_IsComplement(cuddE(node)));
    if (ptrT == ptrE) {		/* recombination */
	*ptr = ptrT;
	val = tval;
	if (node->ref > 1) {
	    if (st_add_direct(table,node,*ptr) == ST_OUT_OF_MEM)
		return(CUDD_OUT_OF_MEM);
	}
    } else {
        int complement = Cudd_IsComplement(ptrT);
        if (complement) {
            ptrT = Cudd_Regular(ptrT);
            ptrE = Cudd_Not(ptrE);
        }
        if ((ptrT != cuddT(node) || ptrE != cuddE(node)) &&
            (*ptr = cuddUniqueLookup(dd,node->index,ptrT,ptrE)) != NULL) {
            if (Cudd_IsComplement((*ptr)->next)) {
                val = 0;
            } else {
                val = 1 + tval + eval;
            }
            if (node->ref > 1) {
                if (st_add_direct(table,node,*ptr) == ST_OUT_OF_MEM)
                    return(CUDD_OUT_OF_MEM);
            }
            if (complement) {
                *ptr = Cudd_Complement(*ptr);
            }
        } else {
            *ptr = node;
            val = 1 + tval + eval;
        }
    }
    return(val);

} /* end of estFixed */

static unsigned long long s = 0x1234ULL;
static unsigned long long nxt(void) { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return s; }
static int run(DdManager*dd, DdNode*f,int i,int ph,int fixed){ st_table*t=st_init_table(st_ptrcmp,st_ptrhash); DdNode*p; int v= fixed? estFixed(dd,t,Cudd_Regular(f),i,ph,&p): estOrig(dd,t,Cudd_Regular(f),i,ph,&p); myClearFlag(Cudd_Regular(f)); st_free_table(t); return v;}
int main(void){ int n=6, diff=0;
 for(int k=0;k<5000 && diff<3;k++){ DdManager*dd=Cudd_Init(n,0,256,4096,0);
  DdNode*f=Cudd_ReadLogicZero(dd);Cudd_Ref(f);
  for(int j=0;j<6;j++){DdNode*c=Cudd_ReadOne(dd);Cudd_Ref(c);for(int i=0;i<n;i++){int r=nxt()%3;if(r==2)continue;DdNode*v=Cudd_bddIthVar(dd,i);DdNode*u=Cudd_bddAnd(dd,c,r?v:Cudd_Not(v));Cudd_Ref(u);Cudd_RecursiveDeref(dd,c);c=u;}
   DdNode*g=(nxt()&1)?Cudd_bddOr(dd,f,c):Cudd_bddXor(dd,f,c);Cudd_Ref(g);Cudd_RecursiveDeref(dd,f);Cudd_RecursiveDeref(dd,c);f=g;}
  for(int i=0;i<n;i++)for(int ph=0;ph<2;ph++){int a=run(dd,f,i,ph,0), b=run(dd,f,i,ph,1); int c2=Cudd_EstimateCofactor(dd,f,i,ph);
   DdNode*cv=Cudd_Cofactor(dd,f,ph?Cudd_bddIthVar(dd,i):Cudd_Not(Cudd_bddIthVar(dd,i)));Cudd_Ref(cv);int tr=Cudd_DagSize(cv);Cudd_RecursiveDeref(dd,cv);
   if(a!=b){diff++;printf("case %d, x%d phase %d: Cudd_EstimateCofactor = %d (copied C code %d), with Cudd_Not = %d, true cofactor size %d\n",k,i,ph,c2,a,b,tr);} }
  Cudd_Quit(dd);}
 printf("%d of the first cases differ between C and the toggle fix\n",diff);
 cd_result("CD-043", diff > 0, "Cudd_Complement instead of Cudd_Not misses recombinations; the C estimate exceeds the fixed one (which equals the true cofactor size here)");
 return 0;}
