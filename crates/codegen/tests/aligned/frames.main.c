#include <stdio.h>
#include <unwind.h>

long longs(int, ...);
double doubles(int, ...);
double saved(double, double, double, double, double, double, double, double, long, long, long);
long distant(long, long, long, long, long, long, long, long, long, long);
long huge(long);
long huge_aligned(long);
long pages(long, long, long, long, long, long, long, long, long);
long leaf(int, long);
long outgoing(long, long, long, long, long, long, long, long, long, long);
long passes(long);

long eleven(long a, long b, long c, long d, long e, long f, long g, long h, long i, long j, long k) {
    return a + b * 2 + c * 3 + d * 4 + e * 5 + f * 6 + g * 7 + h * 8 + i * 9 + j * 10 + k * 11;
}

long see(const void *p, int align) {
    if ((unsigned long)p % align) printf("misaligned (%d)\n", align);
    return *(const signed char *)p;
}

// How many frames up main is.
static _Unwind_Reason_Code step(struct _Unwind_Context *c, void *n) {
    extern int main(void);
    ++*(int *)n;
    return _Unwind_FindEnclosingFunction((void *)_Unwind_GetIP(c)) == (void *)main ? _URC_NORMAL_STOP : _URC_NO_REASON;
}
int depth(void) {
    int n = 0;
    _Unwind_Backtrace(step, &n);
    return n;
}

int main(void) {
    for (int k = 0; k < 9; k++) {
        volatile char *p = __builtin_alloca(k * 16 + 1);
        p[0] = k;
        // Values kept over the calls, in registers the callees save.
        double d = k * 1.5 + 1, d2 = d * 3;
        long a = k * 7 + 1, b = a * 3;
#ifndef __riscv
        printf("%ld %g\n", longs(12, 1L, 2L, 3L, 4L, 5L, 6L, 7L, 8L, 9L, 10L, 11L, (long)k),
               doubles(11, 1., 2., 3., 4., 5., 6., 7., 8., 9., 10., d));
#endif
        printf("%g %ld %ld %ld\n", saved(1, 2, 3, 4, 5, 6, 7, 8, 9, a, k), distant(1, 2, 3, 4, 5, 6, 7, 8, 9, k),
               huge(k), huge_aligned(k));
        printf("%ld %ld %ld %ld\n", pages(1, 2, 3, 4, 5, 6, 7, 8, k), leaf(k & 7, k),
               outgoing(k * 3 + 1, k, 1, 2, 3, 4, 5, 6, 7, 8), passes(k));
        printf("%ld %ld %g %g\n", a, b, d, d2);
    }
}
