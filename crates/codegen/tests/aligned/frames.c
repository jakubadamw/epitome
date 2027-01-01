// Locals aligned to more than the stack pointer is, in frames with all else
// a frame may have: variable arguments, floating-point registers saved,
// slots too far for an offset, whole pages, no calls, memory of a size
// known only when it runs beside arguments for calls on the stack, and
// structs passed there that ask for alignment of their own.
#include <stdarg.h>
extern long see(const void *p, int align);
extern int depth(void);
extern long eleven(long, long, long, long, long, long, long, long, long, long, long);

#ifndef __riscv // (Variadic functions are not defined there yet.)
long longs(int n, ...) {
    _Alignas(64) long x[8] = {0};
    va_list ap;
    va_start(ap, n);
    for (int i = 0; i < n; i++) x[i & 7] += va_arg(ap, long);
    va_end(ap);
    long s = see(x, 64);
    for (int i = 0; i < 8; i++) s = s * 3 + x[i];
    return s + depth();
}

double doubles(int n, ...) {
    _Alignas(128) double x[8] = {0};
    va_list ap;
    va_start(ap, n);
    for (int i = 0; i < n; i++) x[i & 7] += va_arg(ap, double);
    va_end(ap);
    double s = see(x, 128);
    for (int i = 0; i < 8; i++) s = s * 3 + x[i];
    return s;
}
#endif

double saved(double a, double b, double c, double d, double e, double f, double g, double h, long i, long j, long k) {
    _Alignas(64) double x[2] = {a, i};
    double s = see(x, 64);
    s += see(x + 1, 8);
    return s + a * b + c * d + e * f + g * h + i * j + k + x[0] + x[1];
}

long distant(long a, long b, long c, long d, long e, long f, long g, long h, long i, long j) {
    _Alignas(256) char x[70000];
    _Alignas(64) long y[3] = {a, i, j};
    x[0] = 2;
    x[5] = 7;
    x[69999] = a;
    long s = see(x, 256) + see(y, 64);
    return s + x[5] + x[69999] + y[0] * b + y[1] * c + y[2] * d + e + f + g + h + i * 10 + j * 100 + depth();
}

// More than AArch64's shifted add reaches: with and without rounding.
long huge(long a) {
    char x[20000000];
    x[0] = a;
    x[sizeof x - 1] = 3;
    return see(x, 1) + x[sizeof x - 1] + depth();
}

long huge_aligned(long a) {
    _Alignas(8192) char x[20000000];
    x[0] = a;
    x[sizeof x - 1] = 3;
    return see(x, 8192) + x[sizeof x - 1] + depth();
}

long pages(long a, long b, long c, long d, long e, long f, long g, long h, long i) {
    _Alignas(4096) char x[10];
    _Alignas(16384) char y[10];
    x[0] = a;
    y[0] = i;
    return see(x, 4096) + see(y, 16384) * b + c + d + e + f + g + h + i + depth();
}

__attribute__((noinline)) long leaf(int k, long v) {
    _Alignas(64) volatile long x[9];
    x[k] = v;
    x[8] = (unsigned long)x % 64;
    return x[k] + x[8] * 1000;
}

long outgoing(long n, long i, long a, long b, long c, long d, long e, long f, long g, long h) {
    _Alignas(64) long x[8] = {a, h};
    char *p = __builtin_alloca(n);
    p[n - 1] = i;
    long s = see(x, 64) + eleven(1, 2, 3, 4, 5, 6, 7, 8, g, h, p[n - 1]);
    {
        char v[n + 3];
        v[0] = 1;
        s += see(v, 1);
    }
    return s + eleven(a, b, c, d, e, f, g, h, x[0], x[1], s) + depth();
}

struct wide {
    _Alignas(32) long v[8];
};

long takes(long a, struct wide b, long c, long d, long e, long f, long g, long h, long i, struct wide k) {
    return see(&b, 32) + see(&k, 32) + b.v[7] + k.v[7] + a + i;
}

long passes(long q) {
    struct wide b = {{q, 2, 3, 4, 5, 6, 7, 8}};
    return takes(1, b, 2, 3, 4, 5, 6, 7, q, b);
}
