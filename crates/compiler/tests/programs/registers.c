#include <ctype.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

long eight(long a, long b, long c, long d, long e, long f, long g, long h) {
    return a + 2 * b + 3 * c + 4 * d + 5 * e + 6 * f + 7 * g + 8 * h;
}
int two(int a, int b) { return a * 10 + b; }
int deep(int n) {
    return n + (n * 2 + (n * 3 + (n * 4 + (n * 5 + (n * 6 + (n * 7 + (n * 8 + (n * 9 + (n * 10 + two(n, n))))))))));
}
int calls(int n) {
    return two(n, two(n + 1, two(n + 2, 3))) + two(two(1, 2), two(3, n)) * (two(4, 5) - (n + two(n, 6)));
}
int many(int a, int b) {
    int c = a + b, d = a - b, e = a * b, f = a ^ b, g = a & b, h = a | b, i = a << 2, j = b << 3;
    int k = c + d, l = e + f, m = g + h, n = i + j, o = k * l, p = m * n, q = o - p, r = ~q;
    int s = two(c, d), t = two(e, f), u = two(g, h), v = two(i, j);
    for (int w = 0; w < 5; w++) { c += d; d ^= e; e -= f; f += g * w; g = h - g; h += i; i ^= j; j += c; }
    printf("%d %d %d %d %d\n", c, d, e, f, g);
    printf("%d %d %d %d %d\n", h, i, j, k, l);
    printf("%d %d %d %d %d\n", m, n, o, p, q);
    return r + s + t + u + v;
}
int locals(void) {
    char big[3000];
    int far = 5, *p = &far;
    long wide[300];
    for (int i = 0; i < 3000; i++) big[i] = i;
    for (int i = 0; i < 300; i++) wide[i] = i * 3;
    *p += big[2999] + wide[299];
    return far + (int)sizeof big;
}
void reuse(int a, int b, int c) {
    int t = a; a = b; b = c; c = t;
    printf("%d %d %d\n", a, b, c);
    if (a > 0) reuse(b - 1, c - 1, a - 1);
}
int address(int a, int *b) { a += *b; b = &a; *b *= 2; return a; }
int main(void) {
    printf("%ld\n", eight(1, 2, 3, 4, 5, 6, 7, 8));
    printf("%ld\n", eight(two(1, 1), two(2, 2), eight(1, 1, 1, 1, 1, 1, 1, 1), 4, two(5, 5), 6, eight(8, 7, 6, 5, 4, 3, 2, 1), two(8, 8)));
    printf("%d %d %d\n", deep(3), calls(2), many(13, 7));
    printf("%d\n", locals());
    reuse(5, 6, 7);
    int x = 4;
    printf("%d\n", address(3, &x));
    printf("%d\n", x);
    int a[4] = {1, 2, 3, 0};
    printf("%d\n", a[a[a[a[0]]] = two(0, 1)] + a[3]);
    printf("%d\n", (x > 3 ? two(x, 1) : two(1, x)) + (x < 3 ? two(x, 1) : two(1, x)) * (x == 4 && two(0, 1)));
    int s = (x + 1) * (x + 2) - (x + 3) * (x + 4) + (x * x - (x + 5) * (x - (x + 6) * (x - 7)));
    printf("%d\n", s);
    return 0;
}
