#define MIX8(a, b, c, d, e, f, g, h) \
    ((a) + (b) * 2 - (c) * 3 + (d) * 4 - (e) * 5 + (f) * 6 - (g) * 7 + (h) * 8)

// main.c
double note(double x);
double variadic1(int n, ...);
double variadic9(double a, double b, double c, double d, double e, double f, double g, double h, double i, int n, ...);

struct pair {
    double a, b;
};
struct longs {
    long a, b;
};

// callee.c
double doubles9(double, double, double, double, double, double, double, double, double);
float floats9(float, float, float, float, float, float, float, float, float);
double doubles19(double, double, double, double, double, double, double, double, double, double, double, double, double,
                 double, double, double, double, double, double);
float floats19(float, float, float, float, float, float, float, float, float, float, float, float, float, float, float,
               float, float, float, float);
double mixed(int, double, float, double, long, float, double, float, double, float, double, signed char, float, double,
             long, double, float, int, double);
double ints_first(long, long, long, long, long, long, long, long, double, double, double, double, double, double,
                  double, double, double, float, long);
double live_across(double, double, double, double, double, double, double, double, double, float, double, float, double,
                   float, double, float, double, float);
double split_pair(double, double, double, double, double, double, double, double, long, long, long, long, long, double,
                  float, struct pair, double);
long split_longs(long, long, long, long, long, long, long, struct longs, long);

// caller.c
double call_doubles9(double);
float call_floats9(float);
double call_doubles19(double);
float call_floats19(float);
double call_mixed(double, long);
double call_ints_first(double, long);
double call_live_across(double);
double forward(double, double, double, double, double, double, double, double, double, double);
float forward_floats(float, float, float, float, float, float, float, float, float);
double indirect(double (*)(double, double, double, double, double, double, double, double, double), double);
double call_variadic(double, int);
double call_split_pair(double, long);
long call_split_longs(long);
