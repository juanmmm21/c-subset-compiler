#include <ctype.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int id(int x) { return x; }
long wide(long x) { return x; }
unsigned mask(unsigned x) { return x; }
unsigned char byte(int x) { return x; }
signed char small(int x) { return x; }
short half(int x) { return x; }
unsigned short uhalf(int x) { return x; }

int main(void) {
    int big = INT_MAX, low = INT_MIN;
    unsigned u = 0x80000000u, max = UINT_MAX;
    long l = LONG_MIN;
    unsigned long ul = ULONG_MAX;
    char c = 200;
    signed char s = (signed char)200;
    short h = (short)40000;
    unsigned short uh = 40000;
    printf("%d %d %u %u\n", big + 1, low - 1, u * 2, max + 1);
    printf("%ld %lu %ld\n", l - 1, ul + 1, l / 2);
    printf("%d %d %d %d\n", c, s, h, uh);
    printf("%d %d %d\n", c + 100, s - 100, h * uh);
    printf("%d %d %d %d\n", -7 / 2, -7 % 2, 7 / -2, 7 % -2);
    printf("%u %u\n", u / 3, u % 7);
    printf("%d %d\n", id(-1) < 1, id(-1) < mask(1));
    printf("%d %d\n", wide(-1) < 1u, wide(-1) < 1ul);
    printf("%d %d %d\n", low >> 3, (int)(u >> 3), id(1) << 31);
    printf("%ld %ld\n", wide(1) << 40, wide(-1) >> 60);
    printf("%lu\n", ul >> 60);
    printf("%d %d %d %d\n", byte(300), small(300), half(70000), uhalf(70000));
    printf("%d %d\n", byte(-1), small(255));
    printf("%d %u %ld\n", ~id(5), ~5u, ~5l);
    printf("%d %d\n", !id(0), !id(9));
    printf("%ld %ld\n", (long)max, (long)(int)max);
    printf("%ld\n", (long)big * 2);
    printf("%ld\n", (long)(big * 2));
    printf("%lu\n", (unsigned long)low);
    printf("%lu\n", (unsigned long)u);
    c += 100; s += 100; h -= 40000; uh *= 2;
    printf("%d %d %d %d\n", c, s, h, uh);
    c++; s--; h++; uh--;
    printf("%d %d %d %d\n", c, s, h, uh);
    c = 255; c++;
    printf("%d\n", c--);
    u >>= 4; u |= 7; u ^= 0xff; u &= ~1u; u <<= 1; u %= 1000; u /= 3; u -= 500;
    printf("%u\n", u);
    big /= -3; big %= 1000; big <<= 3; big >>= 1;
    printf("%d\n", big);
    printf("%d %d %d\n", 'a', '\n', '\x41' + '\101' + '\\' + '\'' + '\0');
    printf("%ld %d %u %d\n", 0x7fffffffffffffffl, 0777, 0xffffffffu, 0x7f);
    printf("%d %d\n", (int)sizeof(2147483648), (int)sizeof(0xffffffff));
    printf("%d %d %d\n", (int)sizeof('a'), (int)sizeof(c), (int)sizeof(c + 0));
    printf("%d\n", 5 > 3 > 1);
    printf("%d %d\n", 6 & 3 == 3, (6 & 3) == 2);
    printf("%d\n", 1 + 2 * 3 - 4 / 2 % 3 << 1 ^ 5 | 8);
    printf("%d %d %d\n", id(-13) / 4, id(-13) / 1, id(-13) % 4);
    printf("%d %d\n", id(low) / 1024, id(low) % 1024);
    printf("%lu %lu\n", ul / 10, ul % 10);
    printf("%u %u %u\n", mask(77) / 8, mask(77) % 8, mask(77) * 16);
    printf("%d %d\n", id(12) * -1, id(12) * 0);
    printf("%d %d\n", id(3) - -4, id(3) + -4096);
    printf("%ld %ld\n", wide(3) + 2048, wide(3) - 2048);
    printf("%d %d %d\n", id(4000) & 0xfff, id(4000) | 0x1000, id(-1) ^ 2047);
    unsigned long hash = 14695981039346656037ul;
    for (int i = 0; i < 20; i++) hash = (hash ^ i) * 1099511628211ul;
    printf("%lx\n", hash);
    return 0;
}
