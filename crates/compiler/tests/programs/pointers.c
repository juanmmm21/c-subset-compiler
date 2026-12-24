#include <ctype.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int grid[3][4];
int cube[2][3][4];
char *words[] = {"one", "two", "three", "four"};
void swap(int *a, int *b) { int t = *a; *a = *b; *b = t; }
int sum(int *from, int *to) { int total = 0; while (from < to) total += *from++; return total; }
int row(int line[4]) { return line[0] + line[3]; }
int whole(int table[][4], int rows) {
    int total = 0;
    for (int r = 0; r < rows; r++) for (int c = 0; c < 4; c++) total += table[r][c];
    return total;
}
void point(char **where) { *where = words[2] + 1; }
void fill(void *place, int value) { *(int *)place = value; }
int main(void) {
    int a = 1, b = 2, list[8];
    swap(&a, &b);
    printf("%d %d\n", a, b);
    for (int i = 0; i < 8; i++) list[i] = i * i;
    int *p = list + 3, *end = &list[8];
    printf("%d %d %d %d\n", *p, p[1], p[-1], (int)(end - p));
    printf("%d\n", *p++);
    printf("%d\n", *++p);
    printf("%d\n", *--p);
    printf("%d\n", (*p)++);
    printf("%d\n", ++*p);
    printf("%d\n", sum(list, end));
    p += 2; p -= 1;
    printf("%d %d %d\n", *p, p > list, p == &list[5]);
    for (int r = 0; r < 3; r++) for (int c = 0; c < 4; c++) grid[r][c] = r * 10 + c;
    printf("%d %d %d\n", row(grid[2]), whole(grid, 3), *(*(grid + 1) + 2));
    int n = 0;
    for (int i = 0; i < 2; i++) for (int j = 0; j < 3; j++) for (int k = 0; k < 4; k++) cube[i][j][k] = n++;
    printf("%d %d %d\n", cube[1][2][3], cube[0][2][1], *cube[1][1]);
    printf("%d %d %d\n", (int)sizeof(cube), (int)sizeof(cube[0]), (int)sizeof cube[0][0]);
    int *line = grid[1];
    printf("%d %d\n", line[1], (&grid[1])[1][1]);
    printf("%s %c %c %d\n", words[1], *words[3], words[2][4], (int)(sizeof(words) / sizeof(words[0])));
    char *where;
    point(&where);
    puts(where);
    char **pp = words;
    puts(*++pp);
    printf("%c\n", **pp + 1);
    char text[] = "hello";
    for (char *at = text; *at; at++) *at = toupper(*at);
    printf("%s %d\n", text, (int)sizeof text);
    fill(&a, 99);
    printf("%d\n", a);
    long address = (long)&list[2];
    printf("%d\n", *(int *)(address + 4));
    unsigned char *bytes = (unsigned char *)&a;
    a = 0x01020304;
    printf("%d %d %d %d\n", bytes[0], bytes[1], bytes[2], bytes[3]);
    short *halves = (short *)list;
    halves[0] = -1; halves[1] = 0;
    printf("%d\n", list[0]);
    int *none = 0;
    printf("%d %d\n", none == NULL, !none);
    printf("%d\n", 2[list]);
    printf("%d\n", &grid[2] - &grid[0]);
    list[list[2] - 2] = list[1] = 77;
    printf("%d %d\n", list[1], list[2]);
    int index = 0;
    list[index++] += 5; list[index++] *= 2; list[index]++;
    printf("%d %d %d %d\n", index, list[0], list[1], list[2]);
    return 0;
}
