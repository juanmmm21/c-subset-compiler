#include <ctype.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define SIZE 1000
#define WIDTH 32
char composite[SIZE];
unsigned crc(const char *text) {
    unsigned value = ~0u;
    while (*text) {
        value ^= *text++;
        for (int i = 0; i < 8; i++) value = value & 1 ? value >> 1 ^ 0xedb88320u : value >> 1;
    }
    return ~value;
}
const char *at;
int expression(void);
int factor(void) {
    while (*at == ' ') at++;
    if (*at == '(') { at++; int value = expression(); at++; return value; }
    if (*at == '-') { at++; return -factor(); }
    int value = 0;
    while (*at >= '0' && *at <= '9') value = value * 10 + *at++ - '0';
    while (*at == ' ') at++;
    return value;
}
int term(void) {
    int value = factor();
    for (;;) {
        if (*at == '*') { at++; value *= factor(); }
        else if (*at == '/') { at++; value /= factor(); }
        else return value;
    }
}
int expression(void) {
    int value = term();
    while (*at == '+' || *at == '-') if (*at++ == '+') value += term(); else value -= term();
    return value;
}
int calculate(const char *text) { at = text; return expression(); }
void machine(const char *code) {
    static unsigned char tape[300];
    int cell = 0;
    for (int i = 0; code[i]; i++) {
        switch (code[i]) {
            case '>': cell++; break;
            case '<': cell--; break;
            case '+': tape[cell]++; break;
            case '-': tape[cell]--; break;
            case '.': putchar(tape[cell]); break;
            case '[':
                if (!tape[cell]) for (int depth = 1; depth; ) { i++; if (code[i] == '[') depth++; if (code[i] == ']') depth--; }
                break;
            case ']':
                if (tape[cell]) for (int depth = 1; depth; ) { i--; if (code[i] == ']') depth++; if (code[i] == '[') depth--; }
        }
    }
}
unsigned rotate(unsigned x, int n) { return x >> n | x << (32 - n); }
unsigned k[64];
void sha256(const char *message) {
    unsigned h[8] = {0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19};
    unsigned char block[64];
    int length = strlen(message);
    memset(block, 0, 64);
    memcpy(block, message, length);
    block[length] = 0x80;
    block[63] = length * 8; block[62] = length * 8 >> 8;
    unsigned w[64];
    for (int i = 0; i < 16; i++) w[i] = (unsigned)block[i * 4] << 24 | block[i * 4 + 1] << 16 | block[i * 4 + 2] << 8 | block[i * 4 + 3];
    for (int i = 16; i < 64; i++) {
        unsigned s0 = rotate(w[i - 15], 7) ^ rotate(w[i - 15], 18) ^ w[i - 15] >> 3;
        unsigned s1 = rotate(w[i - 2], 17) ^ rotate(w[i - 2], 19) ^ w[i - 2] >> 10;
        w[i] = w[i - 16] + s0 + w[i - 7] + s1;
    }
    unsigned v[8];
    memcpy(v, h, sizeof h);
    for (int i = 0; i < 64; i++) {
        unsigned one = v[7] + (rotate(v[4], 6) ^ rotate(v[4], 11) ^ rotate(v[4], 25)) + (v[4] & v[5] ^ ~v[4] & v[6]) + k[i] + w[i];
        unsigned two = (rotate(v[0], 2) ^ rotate(v[0], 13) ^ rotate(v[0], 22)) + (v[0] & v[1] ^ v[0] & v[2] ^ v[1] & v[2]);
        for (int j = 7; j > 0; j--) v[j] = v[j - 1];
        v[4] += one;
        v[0] = one + two;
    }
    for (int i = 0; i < 8; i++) printf("%08x", h[i] + v[i]);
    putchar('\n');
}
void power(int n) {
    char digits[80] = {1};
    int length = 1;
    while (n--) {
        int carry = 0;
        for (int i = 0; i < length; i++) { int d = digits[i] * 2 + carry; digits[i] = d % 10; carry = d / 10; }
        if (carry) digits[length++] = carry;
    }
    while (length) putchar('0' + digits[--length]);
    putchar('\n');
}
char board[2][12][WIDTH];
void life(int rounds) {
    for (int i = 0; i < 12 * WIDTH; i++) board[0][i / WIDTH][i % WIDTH] = (i * 7 + i / 5) % 3 == 0;
    int now = 0;
    while (rounds--) {
        for (int y = 0; y < 12; y++) for (int x = 0; x < WIDTH; x++) {
            int near = 0;
            for (int dy = -1; dy <= 1; dy++) for (int dx = -1; dx <= 1; dx++)
                if (dx || dy) near += board[now][(y + dy + 12) % 12][(x + dx + WIDTH) % WIDTH];
            board[!now][y][x] = near == 3 || near == 2 && board[now][y][x];
        }
        now = !now;
    }
    for (int y = 0; y < 12; y++) { for (int x = 0; x < WIDTH; x++) putchar(board[now][y][x] ? '#' : '.'); putchar('\n'); }
}
void mandelbrot(void) {
    for (int y = -12; y <= 12; y++) {
        for (int x = -40; x < 20; x++) {
            long a = 0, b = 0, ca = x * 4096 / 20, cb = y * 4096 / 10;
            int n = 0;
            while (n < 30 && a * a + b * b < 4l * 4096 * 4096) { long t = (a * a - b * b) / 4096 + ca; b = 2 * a * b / 4096 + cb; a = t; n++; }
            putchar(" .:-=+*#%@"[n / 3 % 10]);
        }
        putchar('\n');
    }
}
int main(void) {
    int count = 0;
    for (int i = 2; i < SIZE; i++) {
        if (composite[i]) continue;
        count++;
        for (int j = i * i; j < SIZE; j += i) composite[j] = 1;
    }
    printf("%d primes\n", count);
    printf("%08x\n", crc("The quick brown fox jumps over the lazy dog"));
    printf("%d %d\n", calculate("2 + 3 * (4 - 1) - -5"), calculate("100 / 7 / 2 * (1 + 1)"));
    machine("++++++++[>++++[>++>+++>+++>+<<<<-]>+>+>->>+[<]<-]>>.>---.+++++++..+++.>>.<-.<.+++.------.--------.>>+.>++.");
    int found = 0;
    for (int n = 2; found < 64; n++) {
        int is_prime = 1;
        for (int d = 2; d * d <= n; d++) if (n % d == 0) is_prime = 0;
        if (!is_prime) continue;
        /* La parte decimal de la raíz cúbica, en enteros. */
        long low = 0;
        for (long bit = 1l << 35; bit; bit >>= 1) {
            long t = low + bit, high = t >> 16, less = t & 0xffff;
            long square = high * high * 65536 + 2 * high * less + (less * less >> 16);
            long whole = square >> 16, rest = square & 0xffff;
            if ((whole * t >> 32) + 0 < n) low = t;
        }
        k[found++] = (unsigned)low * 2654435761u;
    }
    sha256("abc");
    power(200);
    life(8);
    mandelbrot();
    return 0;
}
