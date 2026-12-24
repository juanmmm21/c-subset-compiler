#include <ctype.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct counter { char pad; int n; unsigned short small; long wide; };
int list[10] = {1, 2, 3, 4, 5, 6, 7, 8, 9, 10};
struct counter counters[4];
int global = 6;
int slot(int n) { return n % 4; }
int id(int n) { return n; }
/* Ocupa la pila con otra cosa, para que lo que no se ponga a cero se note. */
int dirty(int n) { int trash[600]; for (int i = 0; i < 600; i++) trash[i] = n + i; return trash[599]; }
int clean(void) {
    char wide[100] = {1}, thin[13] = {2};
    long longs[40] = {3};
    int total = 0;
    for (int i = 0; i < 100; i++) total += wide[i];
    for (int i = 0; i < 13; i++) total += thin[i];
    for (int i = 0; i < 40; i++) total += longs[i];
    return total;
}
int main(void) {
    int a = 5, b = 7;
    /* Cambios a la izquierda, a la derecha y cada vez más adentro. */
    int s = id(1) + (id(2) * (id(3) + (id(4) - (id(5) ^ (id(6) + (id(7) * list[slot(3)]++))))));
    printf("%d %d\n", s, list[3]);
    s = id(1) + (id(2) * (id(3) + (id(4) - (id(5) ^ (id(6) + (id(7) * ++list[slot(3)]))))));
    printf("%d %d\n", s, list[3]);
    s = id(1) + (id(2) * (id(3) + (id(4) - (id(5) ^ (list[slot(2)] *= id(3) + id(2))))));
    printf("%d %d\n", s, list[2]);
    s = id(1) + (id(2) * (id(3) + (id(4) - (id(5) ^ (id(6) + (list[slot(5)] = id(9) + id(8)))))));
    printf("%d %d\n", s, list[1]);
    s = id(1) + (id(2) * (id(3) + (id(4) - (id(5) ^ (id(6) + (id(7) * a++))))));
    printf("%d %d\n", s, a);
    s = id(1) + (id(2) * (id(3) + (id(4) - (id(5) ^ (id(6) + (id(7) * --a))))));
    printf("%d %d\n", s, a);
    s = id(1) + (id(2) * (id(3) + (id(4) - (id(5) ^ (id(6) + (id(7) * (id(8) + (id(9) - b--))))))));
    printf("%d %d\n", s, b);
    s = id(1) + (id(2) * (id(3) + (id(4) - (id(5) ^ (id(6) + (id(7) * (id(8) + (id(9) - global++))))))));
    printf("%d %d\n", s, global);
    /* Uno dentro de otro, con el sitio calculado por una función. */
    list[slot(1)] += list[slot(2)]++ * (list[slot(3)] -= id(2));
    printf("%d %d %d\n", list[1], list[2], list[3]);
    counters[slot(1)].n += id(4);
    counters[slot(5)].small -= id(1);
    int old = counters[slot(1)].small++, now = ++counters[slot(1)].small;
    printf("%d %d %d\n", counters[1].n, old, now);
    counters[slot(2)].wide = (counters[slot(2)].n = (counters[slot(2)].small = 70000)) + 1;
    printf("%ld %d %d\n", counters[2].wide, counters[2].n, counters[2].small);
    char *text = "abc", **where = &text;
    char first = *(*where)++, second = *++*where;
    printf("%c %c\n", first, second);

    signed char s8 = -1;
    short s16 = -2;
    unsigned short u16 = s8;
    unsigned char u8 = s16;
    unsigned u32 = s8;
    unsigned long u64 = s16;
    printf("%d %d %u %lu\n", u16, u8, u32, u64);
    printf("%d %d %d\n", (unsigned short)s8, (int)(signed char)u8, (int)(short)(unsigned short)s8);
    int minus = id(-1);
    unsigned most = minus;
    long far = LONG_MAX;
    printf("%d %d %d %d\n", most <= 0xffffffffu, minus <= -1, far <= LONG_MAX, (unsigned long)far <= ULONG_MAX);
    printf("%d %d %d\n", minus <= 7, most <= 7, id(8) <= 7);
    char *last = (char *)-1, *zero = (char *)16;
    printf("%d %d\n", last > zero, zero <= last);
    printf("%d %d %d\n", (a < b) == 0, (a < b) != 0, !(a < b));
    if ((a < b) == 0) puts("not less"); else puts("less");
    if (a == 0) puts("zero");
    if (!(a && !b) != 0) puts("fine");
    dirty(3);
    printf("%d\n", clean());

    printf("%d\n", calloc(1ul << 62, 4) == NULL);
    int *hole = malloc(8), *wall = malloc(8), *much = malloc(80);
    for (int i = 0; i < 20; i++) much[i] = i + 5;
    wall[0] = 77;
    free(hole);
    much = realloc(much, 8);
    printf("%d %d %d\n", much[0], much[1], wall[0]);
    int *big = malloc(400), *next = malloc(40);
    for (int i = 0; i < 10; i++) next[i] = i;
    for (int i = 0; i < 100; i++) big[i] = 1000 + i;
    int *less = realloc(big, 8), *after = malloc(8);
    after[0] = 1;
    printf("%d %d %d %d\n", less[0], less[1], next[0], next[9]);
    return 0;
}
