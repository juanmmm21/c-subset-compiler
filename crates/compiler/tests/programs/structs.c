#include <ctype.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct point { int x, y; };
typedef struct point Point;
typedef struct node { int value; struct node *next; } Node;
struct mixed { char a; long b; char c; short d; int e; char f[3]; };
struct line { Point from, to; const char *name; };
struct tree { struct tree *left, *right; int key; };
struct line lines[2] = {{{1, 2}, {3, 4}, "first"}, {{5, 6}, {7}, "second"}};
Point origin = {10, 20};
Node *push(Node *list, int value) {
    Node *node = malloc(sizeof(Node));
    node->value = value;
    node->next = list;
    return node;
}
struct tree *insert(struct tree *tree, int key) {
    if (!tree) {
        tree = calloc(1, sizeof *tree);
        tree->key = key;
    } else if (key < tree->key) tree->left = insert(tree->left, key);
    else tree->right = insert(tree->right, key);
    return tree;
}
void walk(struct tree *tree, int depth) {
    if (!tree) return;
    walk(tree->left, depth + 1);
    printf("%d:%d ", tree->key, depth);
    walk(tree->right, depth + 1);
}
int area(const struct line *line) {
    return (line->to.x - line->from.x) * (line->to.y - line->from.y);
}
int main(void) {
    printf("%d %d %d\n", (int)sizeof(struct mixed), (int)sizeof(struct line), (int)sizeof(Node));
    struct mixed m;
    m.a = 'a'; m.b = -5; m.c = 'c'; m.d = -300; m.e = 70000; m.f[2] = 'z';
    printf("%c %ld %c %d %d %c\n", m.a, m.b, m.c, m.d, m.e, m.f[2]);
    printf("%d %d\n", (int)((char *)&m.d - (char *)&m), (int)((char *)&m.f - (char *)&m));
    Point p = {3, 4}, *pp = &p;
    pp->x += 10; (*pp).y--;
    printf("%d %d\n", p.x, p.y);
    p = origin;
    origin.x = 0;
    printf("%d %d %d\n", p.x, p.y, origin.x);
    struct line copy = lines[0];
    copy.to.x = 100;
    printf("%d %d %s\n", area(&copy), area(lines), lines[1].name);
    lines[1] = copy;
    printf("%d %d %s\n", lines[1].to.x, lines[1].from.y, lines[1].name);
    Point corners[3] = {{1, 2}, p, *pp};
    corners[0] = corners[2];
    *pp = corners[1];
    struct odd { char bytes[13]; } odd = {{1, 2, 3}}, other = odd, *third = &other;
    other.bytes[12] = 7;
    odd = *third;
    printf("%d %d %d %d %d\n", corners[0].x, pp->x, odd.bytes[12], odd.bytes[2], (int)sizeof(odd));
    Node *list = NULL;
    for (int i = 0; i < 6; i++) list = push(list, i * i);
    for (Node *at = list; at; at = at->next) printf("%d ", at->value);
    printf("%d\n", list->next->next->value);
    Node *before = NULL;
    while (list) { Node *next = list->next; list->next = before; before = list; list = next; }
    for (Node *at = before; at; ) { printf("%d ", at->value); Node *old = at; at = at->next; free(old); }
    putchar('\n');
    struct tree *root = NULL;
    int keys[] = {50, 20, 70, 10, 30, 60, 80, 25};
    for (int i = 0; i < 8; i++) root = insert(root, keys[i]);
    walk(root, 0);
    putchar('\n');
    Point many[5];
    for (int i = 0; i < 5; i++) { many[i].x = i; many[i].y = -i; }
    Point *last = &many[4];
    printf("%d %d %d\n", (last - 2)->y, last[-1].x, (int)(last - many));
    struct three { int a, b, c; } threes[6], *end = &threes[5];
    printf("%d %d\n", (int)(end - threes), (int)(threes - end));
    Point *none = many[1].x ? (void *)0 : many, *some = many[0].x ? (void *)0 : many;
    printf("%d %d\n", none == NULL, some == many);
    struct { int id; Point place[2]; } nameless;
    nameless.place[1].y = 6; nameless.id = 1;
    printf("%d\n", nameless.place[nameless.id].y++ + nameless.place[1].y);
    return 0;
}
