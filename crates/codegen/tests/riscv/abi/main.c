// Always built by clang: prints what each of caller.c's functions returns,
// and has the variadic functions, which we do not define for RISC-V yet.
#include <stdarg.h>
#include <stdio.h>

#include "abi.h"

double note(double x) {
    printf("note %g\n", x);
    return x + 0.5;
}

double variadic1(int n, ...) {
    va_list ap;
    va_start(ap, n);
    double s = 0;
    for (int k = 0; k < n; k++) s = s * 2 + va_arg(ap, double);
    va_end(ap);
    return s;
}

double variadic9(double a, double b, double c, double d, double e, double f, double g, double h, double i, int n, ...) {
    va_list ap;
    va_start(ap, n);
    double s = MIX8(a, b, c, d, e, f, g, h) * 3 + i;
    for (int k = 0; k < n; k++) s = s * 2 + va_arg(ap, double);
    va_end(ap);
    return s;
}

int main(void) {
    printf("doubles9 %.17g\n", call_doubles9(1.25));
    printf("floats9 %.17g\n", call_floats9(1.25f));
    printf("doubles19 %.17g\n", call_doubles19(2.5));
    printf("floats19 %.17g\n", call_floats19(2.5f));
    printf("mixed %.17g\n", call_mixed(3.75, 41));
    printf("ints_first %.17g\n", call_ints_first(4.5, 1000));
    printf("live_across %.17g\n", call_live_across(5.25));
    printf("forward %.17g\n", forward(1, 2, 3, 4, 5, 6, 7, 8, 9.5, 10.25));
    printf("forward_floats %.17g\n", forward_floats(1, 2, 3, 4, 5, 6, 7, 8, 9.5f));
    printf("indirect %.17g\n", indirect(doubles9, 6.5));
    printf("variadic %.17g\n", call_variadic(7.25, 10));
    printf("split_pair %.17g\n", call_split_pair(8.75, 30));
    printf("split_longs %ld\n", call_split_longs(50));
    return 0;
}
