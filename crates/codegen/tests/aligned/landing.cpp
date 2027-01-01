// Exceptions thrown through, and caught and cleaned up in, frames with
// locals aligned to more than the stack pointer is and dynamic allocas.
extern "C" {
long see(const void *, int);
void thrower(int);
int depth();
void drop(long);

struct D {
    long v;
    D(long v) : v(v) {}
    ~D() { drop(v); }
};

__attribute__((noinline)) long inner(int n, long a, long b, long c, long d, long e, long f, long g, long h, long i) {
    alignas(128) long x[4] = {n, a, i, h};
    D dd(n + i);
    char *p = (char *)__builtin_alloca(n * 9 + 1);
    p[0] = n;
    long s = see(x, 128) + see(p, 16);
    double q = n * 2.5;
    thrower(n);
    s += see(x, 128);
    return s + x[1] + x[2] + p[0] + (long)q + b + c + d + e + f + g;
}

long outer(int n, long a, long b, long c, long d, long e, long f, long g, long h, long i) {
    alignas(64) long x[4] = {n, a, i, h};
    double q = n * 1.5;
    long s = see(x, 64);
    for (int k = 0; k < 4; k++) {
        char *p = (char *)__builtin_alloca(k * 20 + 1);
        p[0] = k;
        try {
            D dd(k);
            s += inner(n + k, a, b, c, d, e, f, g, h, i);
        } catch (int z) {
            s = s * 3 + z + x[2] + i + see(x, 64) + p[0];
        } catch (...) {
            s = -1;
        }
        q = q * 2 + k;
    }
    return s + (long)q + x[1] + depth();
}
}
