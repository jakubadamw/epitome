#include <stdio.h>

long sv(long, long, long, long, long, long, long, long, long);

long see(const void *p, int align) {
    if ((unsigned long)p % align) printf("misaligned (%d)\n", align);
    return *(const signed char *)p;
}

__attribute__((noinline)) void go(int k) {
    volatile char *p = __builtin_alloca(k * 16 + 1);
    p[0] = k;
    printf("%ld\n", sv(1, 2, 3, 4, 5, 6, 7, 8, k));
}

int main(void) {
    for (int k = 0; k < 9; k++) go(k);
}
