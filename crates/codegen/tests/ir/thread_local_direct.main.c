// Drives thread_local_direct.ll, in two threads: each has its own.
#include <pthread.h>
#include <stdio.h>
int step(int);
long where(void);
extern _Thread_local int a;
static void *run(void *name) {
    printf("%s:", (char *)name);
    for (int k = 0; k < 10; k += 3) printf(" %d", step(k));
    printf(" %d %d\n", a, where() == (long)&a);
    return 0;
}
int main(void) {
    pthread_t t;
    run("main");
    pthread_create(&t, 0, run, "thread");
    pthread_join(t, 0);
    run("main");
    return 0;
}
