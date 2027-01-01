// Calls of callee.c's functions, and of main.c's variadic ones.
#include "abi.h"

double call_doubles9(double x) { return doubles9(x, x + 1, x + 2, x + 3, x + 4, x + 5, x + 6, x + 7, x + 8); }

float call_floats9(float x) { return floats9(x, x + 1, x + 2, x + 3, x + 4, x + 5, x + 6, x + 7, x + 8); }

double call_doubles19(double x) {
    return doubles19(x, x + 1, x + 2, x + 3, x + 4, x + 5, x + 6, x + 7, x + 8, x + 9, x + 10, x + 11, x + 12, x + 13,
                     x + 14, x + 15, x + 16, x + 17, x + 18) + 1;
}

float call_floats19(float x) {
    return floats19(x, x + 1, x + 2, x + 3, x + 4, x + 5, x + 6, x + 7, x + 8, x + 9, x + 10, x + 11, x + 12, x + 13,
                    x + 14, x + 15, x + 16, x + 17, x + 18) + 1;
}

double call_mixed(double x, long n) {
    return mixed(n, x, x + 1, x + 2, n + 1, x + 3, x + 4, x + 5, x + 6, x + 7, x + 8, -n, x + 9, x + 10, n + 2, x + 11,
                 x + 12, n + 3, x + 13);
}

double call_ints_first(double x, long n) {
    return ints_first(n, n + 1, n + 2, n + 3, n + 4, n + 5, n + 6, n + 7, x, x + 1, x + 2, x + 3, x + 4, x + 5, x + 6,
                      x + 7, x + 8, x + 9, n + 8);
}

double call_live_across(double x) {
    return live_across(x, x + 1, x + 2, x + 3, x + 4, x + 5, x + 6, x + 7, x + 8, x + 9, x + 10, x + 11, x + 12, x + 13,
                       x + 14, x + 15, x + 16, x + 17);
}

// What came in an integer register goes on in others, and back in fa0-fa7.
double forward(double a, double b, double c, double d, double e, double f, double g, double h, double i, double j) {
    return doubles19(a, b, c, d, e, f, g, h, i, i, j, i, j, j, a, i, j, i, b) +
           doubles9(i, j, c, d, e, f, g, h, a);
}

float forward_floats(float a, float b, float c, float d, float e, float f, float g, float h, float i) {
    return floats19(a, b, c, d, e, f, g, h, i, i, i, a, b, i, c, i, i, d, i);
}

// Through a pointer.
double indirect(double (*to)(double, double, double, double, double, double, double, double, double), double x) {
    return to(x, x + 1, x + 2, x + 3, x + 4, x + 5, x + 6, x + 7, x + 8) + 1;
}

// The variable arguments are in integer registers whatever is left of
// fa0-fa7, after the named ones that overflowed into them.
double call_variadic(double x, int n) {
    return variadic1(5, x, x + 1, x + 2, x + 3, x + 4) +
           variadic9(x, x + 1, x + 2, x + 3, x + 4, x + 5, x + 6, x + 7, x + 8, n, x + 9, x + 10, x + 11, x + 12, x + 13,
                     x + 14, x + 15, x + 16, x + 17, x + 18);
}

double call_split_pair(double x, long n) {
    struct pair p = {x + 10, x + 11};
    return split_pair(x, x + 1, x + 2, x + 3, x + 4, x + 5, x + 6, x + 7, n, n + 1, n + 2, n + 3, n + 4, x + 8, x + 9, p,
                      x + 12);
}

long call_split_longs(long n) {
    struct longs p = {n + 7, n + 8};
    return split_longs(n, n + 1, n + 2, n + 3, n + 4, n + 5, n + 6, p, n + 9);
}
