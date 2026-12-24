#include <ctype.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int one = 1, zero, minus = -1;
long far = 1l << 40;
unsigned char small = 300;
char text[] = "text", room[10] = "ab";
const char *message = "a message" " in two";
int numbers[] = {1, 2, 3 * 4, sizeof(int)};
int part[6] = {7, 8};
int table[2][3] = {{1, 2}, {3}};
int flat[2][2] = {{1, 2}, {3, 4}};
int *inside = &numbers[2];
char *third = text + 2;
int *all = numbers;
static short halves[3] = {-1, 40000, 3};
char names[3][6] = {"ann", "bob", "carol"};
struct pair { const char *key; int value; } pairs[] = {{"a", 1}, {"b", 2}, {"c", 3}};
enum { SIZE = 4 };
int sized[SIZE * 2];
int counter(void) { static int count = 10; return count++; }
int other(void) { static int count; return ++count; }
int main(void) {
    printf("%d %d %d %ld %d\n", one, zero, minus, far, small);
    printf("%s %s %s %d\n", text, room, message, room[9]);
    for (int i = 0; i < 4; i++) printf("%d ", numbers[i]);
    for (int i = 0; i < 6; i++) printf("%d ", part[i]);
    printf("\n%d %d %d %d\n", table[0][2], table[1][0], table[1][2], flat[1][0]);
    printf("%d %s %d %d\n", *inside, third, all[1], halves[1]);
    printf("%s %s %d\n", names[1], names[2], (int)sizeof(names));
    for (int i = 0; i < (int)(sizeof(pairs) / sizeof(pairs[0])); i++) printf("%s=%d ", pairs[i].key, pairs[i].value);
    printf("%d\n", (int)sizeof(sized));
    for (int round = 0; round < 3; round++) {
        int local[5] = {round, round + 1};
        char word[8] = "hey";
        int grid[2][2] = {{round}, {1, round * 2}};
        struct pair pair = {word, 7};
        printf("%d %d %d %s %d\n", local[0], local[1], local[4], pair.key, pair.value);
        printf("%d %d %d\n", grid[0][0], grid[0][1], grid[1][1]);
        local[4] = 9; word[5] = 'x'; grid[0][1] = 5;
    }
    counter(); counter(); other();
    printf("%d %d\n", counter(), other());
    printf("%d\n", "indexed"[3]);
    return 0;
}
