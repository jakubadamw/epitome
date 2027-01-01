// Functions of more floating-point arguments than fa0-fa7 hold. Each mixes
// its arguments so that any two exchanged, or one lost, change the result.
#include "abi.h"

double doubles9(double a, double b, double c, double d, double e, double f, double g, double h, double i) {
    return MIX8(a, b, c, d, e, f, g, h) * 3 + i;
}

float floats9(float a, float b, float c, float d, float e, float f, float g, float h, float i) {
    return MIX8(a, b, c, d, e, f, g, h) * 3 + i;
}

// a0-a7 used up too: the last three are on the stack.
double doubles19(double a, double b, double c, double d, double e, double f, double g, double h, double i, double j,
                 double k, double l, double m, double n, double o, double p, double q, double r, double s) {
    return MIX8(a, b, c, d, e, f, g, h) + MIX8(i, j, k, l, m, n, o, p) * 5 + q * 7 - r * 11 + s * 13;
}

float floats19(float a, float b, float c, float d, float e, float f, float g, float h, float i, float j, float k,
               float l, float m, float n, float o, float p, float q, float r, float s) {
    return MIX8(a, b, c, d, e, f, g, h) + MIX8(i, j, k, l, m, n, o, p) * 5 + q * 7 - r * 11 + s * 13;
}

// Integers and floating-point values share a0-a7, in order, past fa7.
double mixed(int a, double b, float c, double d, long e, float f, double g, float h, double i, float j, double k,
             signed char l, float m, double n, long o, double p, float q, int r, double s) {
    return MIX8(b, c, d, f, g, h, i, j) + MIX8(a, k, e, m, l, n, o, p) * 5 + q * 7 - r * 11 + s * 13;
}

// Integers take all of a0-a7 first: the ninth double is on the stack.
double ints_first(long a, long b, long c, long d, long e, long f, long g, long h, double i, double j, double k,
                  double l, double m, double n, double o, double p, double q, float r, long s) {
    return MIX8(a, b, c, d, e, f, g, h) + MIX8(i, j, k, l, m, n, o, p) * 5 + q * 7 - r * 11 + s * 13;
}

// Every argument live across calls, so the ones that came in a0-a7 are
// kept in saved registers or spilled.
double live_across(double a, double b, double c, double d, double e, double f, double g, double h, double i, float j,
                   double k, float l, double m, float n, double o, float p, double q, float r) {
    double x = note(a);
    x += note(i) * 2 + note(j) * 3;
    x += MIX8(a, b, c, d, e, f, g, h) + MIX8(i, j, k, l, m, n, o, p) * 5 + q * 7 - r * 11;
    x += note(x);
    return x + MIX8(p, o, n, m, l, k, j, i) + MIX8(h, g, f, e, d, c, b, a) * 5 + r * 7 - q * 11;
}

// A struct of two registers' size with only a7 left: half of it there, and
// half on the stack.
double split_pair(double a, double b, double c, double d, double e, double f, double g, double h, long i, long j, long k,
                  long l, long m, double n, float o, struct pair p, double q) {
    return MIX8(a, b, c, d, e, f, g, h) + MIX8(i, j, k, l, m, n, o, p.a) * 5 + p.b * 7 - q * 11;
}

long split_longs(long a, long b, long c, long d, long e, long f, long g, struct longs h, long i) {
    return MIX8(a, b, c, d, e, f, g, h.a) + h.b * 5 - i * 7;
}
