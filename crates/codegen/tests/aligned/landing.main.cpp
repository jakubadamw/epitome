#include <cstdio>
#include <unwind.h>

extern "C" {
long outer(int, long, long, long, long, long, long, long, long, long);

long see(const void *p, int align) {
    if ((unsigned long)p % align) printf("misaligned (%d)\n", align);
    return *(const signed char *)p;
}

static _Unwind_Reason_Code step(struct _Unwind_Context *c, void *n) {
    ++*(int *)n;
    extern int go(int);
    return _Unwind_FindEnclosingFunction((void *)_Unwind_GetIP(c)) == (void *)go ? _URC_NORMAL_STOP : _URC_NO_REASON;
}
int depth() {
    int n = 0;
    _Unwind_Backtrace(step, &n);
    return n;
}

void drop(long v) { printf("~%ld ", v); }

void thrower(int n) {
    if (n > 2) throw n;
    if (n == 0) throw "zero";
}

__attribute__((noinline)) int go(int k) {
    volatile char *p = (char *)__builtin_alloca(k * 16 + 1);
    p[0] = k;
    double d = k * 1.5;
    long a = k ^ 77;
    printf("%ld ", outer(k, 1, 2, 3, 4, 5, 6, 7, 8, k));
    return printf("%g %ld\n", d, a);
}
}

int main() {
    for (int k = 0; k < 9; k++) go(k);
}
