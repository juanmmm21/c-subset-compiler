#include <ctype.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void) {
    int n = 42;
    printf("[%5d][%-5d][%05d][%+d][% d][%+5d]\n", n, n, n, n, n, -n);
    printf("[%x][%X][%#x][%08x][%#010x][%o][%#o]\n", 48879, 48879, 255, 255, 255, 8, 8);
    printf("[%s][%10s][%-10s][%.2s][%10.3s]\n", "word", "word", "word", "word", "word");
    printf("[%c][%3c][%-3c][%%]\n", 'a', 'b', 'c');
    printf("[%ld][%lu][%lx][%li]\n", LONG_MIN, ULONG_MAX, ULONG_MAX, 5l);
    printf("[%.5d][%8.5d][%-8.5d][%.0d][%.0d]\n", n, n, n, 0, 1);
    printf("[%*d][%-*d][%.*s]\n", 6, n, 6, n, 2, "cut");
    printf("[%u][%d][%i]\n", -1, INT_MIN, 7);
    printf("[%hhd][%hd][%hhu][%hu]\n", 200, 40000, 300, 70000);
    printf("[%zu][%x][%#x][%#o]\n", sizeof n, 0, 0, 0);
    printf("[%05d][%-05d][%05s]\n", -7, -7, "s");
    printf("%s%s%s%s%s%s%s\n", "a", "b", "c", "d", "e", "f", "g");
    printf("%d%%\n", 100);
    printf("no arguments\n");
    printf("");
    printf("%d\n", printf("count\n"));
    printf("%.3x|%6.3x|%-6x|\n", 10, 10, 10);
    printf("a much longer line that goes on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on\n");
    printf("without an end");
    return 0;
}
