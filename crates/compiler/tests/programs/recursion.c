#include <ctype.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int is_odd(int n);
int is_even(int n) { return n == 0 ? 1 : is_odd(n - 1); }
int is_odd(int n) { return n == 0 ? 0 : is_even(n - 1); }
int fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
int ackermann(int m, int n) {
    if (m == 0) return n + 1;
    if (n == 0) return ackermann(m - 1, 1);
    return ackermann(m - 1, ackermann(m, n - 1));
}
int moves;
void hanoi(int n, char from, char to, char other) {
    if (!n) return;
    hanoi(n - 1, from, other, to);
    moves++;
    if (n > 4) printf("%c>%c ", from, to);
    hanoi(n - 1, other, to, from);
}
void sort(int *list, int low, int high) {
    if (low >= high) return;
    int pivot = list[(low + high) / 2], i = low, j = high;
    while (i <= j) {
        while (list[i] < pivot) i++;
        while (list[j] > pivot) j--;
        if (i <= j) { int t = list[i]; list[i++] = list[j]; list[j--] = t; }
    }
    sort(list, low, j);
    sort(list, i, high);
}
int queens(int row, int *columns, int size) {
    if (row == size) return 1;
    int found = 0;
    for (int c = 0; c < size; c++) {
        int is_free = 1;
        for (int r = 0; r < row && is_free; r++)
            if (columns[r] == c || abs(columns[r] - c) == row - r) is_free = 0;
        if (is_free) { columns[row] = c; found += queens(row + 1, columns, size); }
    }
    return found;
}
int gcd(int a, int b) { return b ? gcd(b, a % b) : a; }
void permute(char *text, int at) {
    if (!text[at]) { printf("%s ", text); return; }
    for (int i = at; text[i]; i++) {
        char t = text[at]; text[at] = text[i]; text[i] = t;
        permute(text, at + 1);
        t = text[at]; text[at] = text[i]; text[i] = t;
    }
}
int main(void) {
    printf("%d %d %d %d\n", is_even(50), is_odd(7), fib(18), ackermann(2, 5));
    hanoi(6, 'A', 'C', 'B');
    printf("%d\n", moves);
    int list[60], columns[8];
    unsigned seed = 7;
    for (int i = 0; i < 60; i++) { seed = seed * 1103515245 + 12345; list[i] = (seed >> 16) % 1000; }
    sort(list, 0, 59);
    for (int i = 0; i < 60; i++) printf("%d%c", list[i], i % 20 == 19 ? '\n' : ' ');
    printf("%d %d\n", queens(0, columns, 6), gcd(1071, 462));
    char text[] = "abcd";
    permute(text, 0);
    return 0;
}
