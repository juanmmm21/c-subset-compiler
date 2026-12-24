#include <ctype.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int sign(int n) { return (n > 0) - (n < 0); }
int main(void) {
    char a[40], b[40];
    strcpy(a, "Hello");
    strcat(a, ", world");
    printf("%s %d\n", a, (int)strlen(a));
    printf("%d %d %d\n", sign(strcmp("abc", "abd")), sign(strcmp("b", "abc")), strcmp("same", "same"));
    printf("%d %d %d\n", strncmp("abcd", "abxx", 2), sign(strncmp("abcd", "abxx", 3)), strncmp("a", "a", 9));
    memset(b, 'z', 40);
    strncpy(b, "hi", 5);
    printf("%s %d %d %c\n", b, b[2], b[4], b[5]);
    strncpy(b, "longer", 3);
    printf("%c%c%c %d\n", b[0], b[1], b[2], b[3]);
    puts(strchr(a, 'o')); puts(strrchr(a, 'o')); puts(strstr(a, "wor")); puts(strstr(a, ""));
    printf("%d %d %d\n", strchr(a, 'q') == NULL, strstr(a, "xyz") == NULL, (int)(strchr(a, 0) - a));
    memmove(a + 2, a, 6); a[8] = 0; puts(a);
    memmove(a, a + 2, 6); puts(a);
    memcpy(b, "copy me", 8); puts(b);
    printf("%d %d\n", memcmp("abc", "abc", 3), sign(memcmp("abc", "abz", 3)));
    printf("%d %d %d %ld\n", atoi("  42abc"), atoi("-17"), atoi("+8"), atol("9999999999"));
    printf("%d %ld\n", abs(-5), labs(-5000000000l));
    for (int c = 0; c < 128; c++) {
        int is = !!isdigit(c) | !!isalpha(c) << 1 | !!isalnum(c) << 2 | !!isspace(c) << 3 | !!isupper(c) << 4
            | !!islower(c) << 5 | !!isprint(c) << 6 | !!ispunct(c) << 7 | !!isxdigit(c) << 8;
        printf("%x,%c%c ", is, isprint(toupper(c)) ? toupper(c) : '.', isprint(tolower(c)) ? tolower(c) : '.');
    }
    putchar('\n');
    char *places[20];
    for (int round = 0; round < 30; round++) {
        for (int i = 0; i < 20; i++) {
            places[i] = malloc(i * 37 + 1);
            if (!places[i]) { puts("no room"); return 1; }
            memset(places[i], i, i * 37 + 1);
        }
        for (int i = 0; i < 20; i++)
            for (int j = 0; j < i * 37 + 1; j++)
                if (places[i][j] != i) { puts("overlap"); return 1; }
        for (int i = 0; i < 20; i += 2) free(places[i]);
        for (int i = 19; i > 0; i -= 2) free(places[i]);
    }
    char *whole = malloc(60000);
    printf("%d\n", whole != NULL);
    free(whole); free(NULL);
    int *grown = malloc(4 * sizeof(int));
    for (int i = 0; i < 4; i++) grown[i] = i + 1;
    grown = realloc(grown, 100 * sizeof(int));
    printf("%d %d\n", grown[0], grown[3]);
    int *clean = calloc(10, 4);
    int total = 0;
    for (int i = 0; i < 10; i++) total += clean[i];
    printf("%d\n", total);
    srand(3);
    int first = rand(), second = rand();
    srand(3);
    int again = rand();
    printf("%d %d %d\n", again == first, rand() == second, first >= 0 && first != second);
    printf("%d\n", snprintf(b, 5, "%d-%s", 123, "abc"));
    puts(b);
    printf("%d %s\n", sprintf(a, "%c%c", 'x', 'y'), a);
    printf("%d\n", snprintf(NULL, 0, "%d", 12345));
    exit(3);
    puts("never");
}
