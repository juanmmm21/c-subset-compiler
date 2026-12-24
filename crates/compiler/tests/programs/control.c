#include <ctype.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int calls;
int yes(void) { calls++; return 1; }
int no(void) { calls++; return 0; }
const char *name(int day) {
    switch (day) {
        case 0: return "monday";
        case 1: return "tuesday";
        case 2:
        case 3: return "midweek";
        case -5: return "before";
        case 'x': return "letter";
        default: return "other";
    }
}
int through(int from) {
    int total = 0;
    switch (from) {
        default: total += 1000;
        case 1: total += 1;
        case 2: total += 2; break;
        case 3: { total += 3; }
        case 4: total += 4;
    }
    return total;
}
int loops(void) {
    int total = 0;
    for (int i = 0; i < 10; i++) {
        if (i == 3) continue;
        for (int j = 0; ; j++) {
            if (j > i) break;
            if (j % 2) continue;
            total += i * j;
        }
        if (i == 8) break;
    }
    return total;
}
int main(void) {
    for (int i = -6; i < 6; i++) printf("%s ", name(i));
    puts(name('x'));
    for (int i = 0; i < 6; i++) printf("%d ", through(i));
    putchar('\n');
    printf("%d\n", loops());
    if (yes() || no()) printf("or %d\n", calls);
    if (no() && yes()) printf("never\n"); else printf("and %d\n", calls);
    if (!(yes() && (no() || yes()))) printf("never\n");
    int value = yes() && yes(), other = no() || no();
    printf("%d %d %d\n", value, other, calls);
    int n = 0;
    do { n++; if (n == 3) continue; } while (n < 5);
    printf("%d\n", n);
    while (n--) if (n == 2) break;
    printf("%d\n", n);
    int a = 5, b = 9;
    int most = a > b ? a : b, least = a < b ? a : b;
    printf("%d %d %d\n", most, least, a == 5 ? b == 9 ? 1 : 2 : 3);
    (a = 1, b = 2);
    printf("%d\n", (a++, a + b));
    for (int i = 0, j = 10; i < j; i++, j--) printf("%d%c", i * j, i + 1 < j - 1 ? ' ' : '\n');
    int x, y, z;
    x = y = z = 4;
    printf("%d %d %d\n", x, y, z);
    if (a) if (!b) puts("no"); else puts("dangling");
    {
        int a = 50;
        { int a = 60; printf("%d ", a); }
        printf("%d ", a);
    }
    printf("%d\n", a);
    for (;;) { if (++a > 20) break; }
    int is = (a > 3) + (a < 100) * 2 + (a == 21) * 4 + !a * 8;
    printf("%d %d\n", a, is);
    char *p = NULL, *q = "q";
    printf("%d %d %d %d\n", !p, !q, p || q, p && *p);
    p ? puts("p") : puts("not p");
    switch (a) { case 21: for (;;) { break; } puts("after"); }
    switch (3) { case 1: ; }
    enum { RED, GREEN = 5, BLUE };
    enum colour { ONE = 1 << 3, TWO = GREEN + BLUE, THREE };
    enum colour paint = THREE;
    printf("%d %d %d %d\n", RED, BLUE, ONE, paint);
    return calls;
}
