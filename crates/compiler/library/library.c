// La biblioteca. De aquí solo se compila lo que el programa usa, en una pasada: cada función va
// antes que las que ella llama. Lo que necesita memoria propia la lleva dentro, para que no la
// pague quien no la usa.

// Los números de las llamadas al sistema son los de `abi`, en rv64-kernel.
enum { __EXIT = 1, __WRITE = 2, __READ = 3, __SLEEP = 4, __CLOCK = 9 };

void _start(const char *arguments, long length) {
    static char text[136];
    static char *words[70];
    int count = 1;
    char previous = ' ';
    words[0] = "program";
    for (int i = 0; i < length; i++) {
        text[i] = arguments[i] == ' ' ? 0 : arguments[i];
        if (previous == ' ' && arguments[i] != ' ') {
            words[count++] = text + i;
        }
        previous = arguments[i];
    }
    exit(main(count, words));
}

int printf(const char *format, ...) {
    return __format(NULL, -1, format, __rest_arguments());
}

int sprintf(char *to, const char *format, ...) {
    return __format(to, LONG_MAX, format, __rest_arguments());
}

int snprintf(char *to, size_t room, const char *format, ...) {
    return __format(to, (long)room, format, __rest_arguments());
}

int __format(char *to, long room, const char *format, long *next) {
    int count = 0;
    while (*format) {
        if (*format != '%') {
            count = __emit(to, room, count, *format++);
            continue;
        }
        const char *start = format++;
        int is_left = 0, has_zeros = 0, is_other = 0;
        char plus = 0;
        for (;; format++) {
            if (*format == '-') is_left = 1;
            else if (*format == '0') has_zeros = 1;
            else if (*format == '+') plus = '+';
            else if (*format == ' ') plus = plus ? plus : ' ';
            else if (*format == '#') is_other = 1;
            else break;
        }
        int width = 0, precision = -1;
        if (*format == '*') {
            width = (int)*next++;
            format++;
            if (width < 0) {
                is_left = 1;
                width = -width;
            }
        }
        while (isdigit(*format)) width = width * 10 + *format++ - '0';
        if (*format == '.') {
            format++;
            precision = 0;
            if (*format == '*') {
                precision = (int)*next++;
                format++;
            }
            while (isdigit(*format)) precision = precision * 10 + *format++ - '0';
        }
        int longs = 0, shorts = 0;
        for (;; format++) {
            if (*format == 'l' || *format == 'z') longs++;
            else if (*format == 'h') shorts++;
            else break;
        }

        char digits[72], sign[3];
        const char *text = digits;
        int length = 0, zeros = 0;
        char kind = *format;
        sign[0] = 0;
        if (kind == 'd' || kind == 'i' || kind == 'u' || kind == 'x' || kind == 'X' || kind == 'o' ||
            kind == 'p') {
            long value = *next++;
            int base = kind == 'x' || kind == 'X' || kind == 'p' ? 16 : kind == 'o' ? 8 : 10;
            if (kind == 'd' || kind == 'i') {
                if (shorts > 1) value = (signed char)value;
                else if (shorts) value = (short)value;
                if (value < 0) {
                    plus = '-';
                    value = -value;
                }
                sign[0] = plus;
                sign[1] = 0;
            } else if (kind != 'p' && !longs) {
                value = shorts > 1 ? (unsigned char)value
                    : shorts ? (unsigned short)value
                    : (unsigned)value;
            }
            if (base == 16 && (kind == 'p' || (is_other && value))) {
                sign[0] = '0';
                sign[1] = kind == 'X' ? 'X' : 'x';
                sign[2] = 0;
            }
            length = (int)__digits((unsigned long)value, digits, base, kind == 'X');
            if (precision == 0 && value == 0) length = 0;
            text = digits + 72 - length;
            if (is_other && base == 8 && precision <= length && (value || !length)) {
                precision = length + 1;
            }
            if (precision > length) zeros = precision - length;
            if (precision >= 0) has_zeros = 0;
        } else if (kind == 'c') {
            digits[0] = (char)*next++;
            length = 1;
            has_zeros = 0;
        } else if (kind == 's') {
            text = (char *)*next++;
            if (!text) text = "(null)";
            while ((precision < 0 || length < precision) && text[length]) length++;
            has_zeros = 0;
        } else if (kind == '%') {
            text = "%";
            length = 1;
            has_zeros = 0;
            width = 0;
        } else {
            // Lo que no se entiende sale como está.
            while (start < format) count = __emit(to, room, count, *start++);
            continue;
        }
        format++;

        int prefix = sign[0] ? (sign[1] ? 2 : 1) : 0;
        int blanks = width - length - zeros - prefix;
        if (has_zeros && !is_left && blanks > 0) {
            zeros += blanks;
            blanks = 0;
        }
        if (!is_left) {
            while (blanks-- > 0) count = __emit(to, room, count, ' ');
        }
        for (int i = 0; i < prefix; i++) count = __emit(to, room, count, sign[i]);
        while (zeros-- > 0) count = __emit(to, room, count, '0');
        for (int i = 0; i < length; i++) count = __emit(to, room, count, text[i]);
        while (blanks-- > 0) count = __emit(to, room, count, ' ');
    }
    if (room > 0) to[count < room ? count : room - 1] = 0;
    return count;
}

// Con sitio negativo, a la terminal.
int __emit(char *to, long room, int count, int letter) {
    if (room < 0) __output(letter);
    else if (count < room - 1) to[count] = (char)letter;
    return count + 1;
}

// Las cifras, pegadas al final de los 72 bytes. Devuelve cuántas son.
long __digits(unsigned long value, char *digits, int base, int is_upper) {
    const char *all = is_upper ? "0123456789ABCDEF" : "0123456789abcdef";
    int at = 72;
    do {
        digits[--at] = all[value % base];
        value /= base;
    } while (value);
    return 72 - at;
}

int puts(const char *text) {
    while (*text) __output(*text++);
    __output('\n');
    return 1;
}

int putchar(int letter) {
    return __output((unsigned char)letter);
}

int getchar(void) {
    static char line[256];
    static int length, at;
    if (at < length) return line[at++];
    __output(-1);
    length = at = 0;
    int is_order = 0;
    for (;;) {
        char key;
        if (__system_call(__READ, (long)&key, 1, -1l) != 1) return EOF;
        if (is_order) {
            // Las flechas y otras teclas llegan como Escape, un corchete y algo más.
            is_order = key == '[' || isdigit(key) || key == ';';
        } else if (key == 27) {
            is_order = 1;
        } else if (key == '\r' || key == '\n') {
            line[length++] = '\n';
            __system_call(__WRITE, (long)"\n", 1);
            return line[at++];
        } else if (key == 4) {
            if (length == 0) return EOF;
        } else if (key == 127 || key == 8) {
            if (length > 0) {
                // Una letra puede ser de varios bytes.
                while (length > 1 && (line[length - 1] & 0xc0) == 0x80) length--;
                length--;
                __system_call(__WRITE, (long)"\b\x1b[K", 4);
            }
        } else if (key >= 32 && length < 254) {
            line[length++] = key;
            __system_call(__WRITE, (long)&key, 1);
        }
    }
}

int getkey(int milliseconds) {
    char key;
    __output(-1);
    long found = __system_call(__READ, (long)&key, 1, (long)milliseconds);
    return found == 1 ? key : -1;
}

void exit(int code) {
    __output(-1);
    for (;;) __system_call(__EXIT, (long)code);
}

unsigned sleep(unsigned seconds) {
    __output(-1);
    __system_call(__SLEEP, seconds * 1000l);
    return 0;
}

int usleep(unsigned microseconds) {
    __output(-1);
    __system_call(__SLEEP, (microseconds + 999l) / 1000);
    return 0;
}

clock_t clock(void) {
    return __system_call(__CLOCK);
}

// Junta lo que se escribe hasta que acaba la línea. Con un número negativo, lo manda ya.
int __output(int letter) {
    static char line[256];
    static int length;
    if (letter >= 0) line[length++] = (char)letter;
    if (length && (letter < 0 || letter == '\n' || length == 256)) {
        long result = __system_call(__WRITE, (long)line, (long)length);
        length = 0;
        // No hay dónde contarlo: el código es el mismo que usan los demás programas.
        if (result < 0) {
            for (;;) __system_call(__EXIT, 102l);
        }
    }
    return letter;
}

void *calloc(size_t count, size_t size) {
    if (size && count > ULONG_MAX / size) return NULL;
    void *place = malloc(count * size);
    if (place) memset(place, 0, count * size);
    return place;
}

void *realloc(void *old, size_t size) {
    void *place = malloc(size);
    if (!old || !place) return place;
    size_t length = (size_t)((long *)old)[-1] / 2 * 8;
    memcpy(place, old, length < size ? length : size);
    free(old);
    return place;
}

// Cada trozo lleva delante cuántos `long` mide, por dos, y uno más si está ocupado.
void *malloc(size_t size) {
    static long heap[8192];
    if (heap[0] == 0) heap[0] = 8191 * 2;
    if (size == 0) size = 1;
    if (size > 65528) return NULL;
    long wanted = (long)(size + 7) / 8;
    for (long at = 0; at < 8192; at += heap[at] / 2 + 1) {
        if (heap[at] & 1) continue;
        long length = heap[at] / 2;
        // Se une con los libres que tenga detrás.
        while (at + length + 1 < 8192 && !(heap[at + length + 1] & 1)) {
            length += heap[at + length + 1] / 2 + 1;
        }
        heap[at] = length * 2;
        if (length < wanted) continue;
        if (length > wanted + 1) {
            heap[at + wanted + 1] = (length - wanted - 1) * 2;
            length = wanted;
        }
        heap[at] = length * 2 + 1;
        return heap + at + 1;
    }
    return NULL;
}

void free(void *place) {
    if (place) ((long *)place)[-1] &= -2;
}

int atoi(const char *text) {
    return (int)atol(text);
}

long atol(const char *text) {
    long value = 0;
    while (isspace(*text)) text++;
    int is_negative = *text == '-';
    if (*text == '-' || *text == '+') text++;
    while (isdigit(*text)) value = value * 10 + (*text++ - '0');
    return is_negative ? -value : value;
}

int abs(int number) {
    return number < 0 ? -number : number;
}

long labs(long number) {
    return number < 0 ? -number : number;
}

int rand(void) {
    return __random(0, 0);
}

void srand(unsigned seed) {
    __random(1, seed);
}

int __random(int is_seed, unsigned seed) {
    static unsigned long state = 1;
    if (is_seed) {
        state = seed;
        return 0;
    }
    state = state * 6364136223846793005ul + 1442695040888963407ul;
    return (int)(state >> 33);
}

size_t strlen(const char *text) {
    size_t length = 0;
    while (text[length]) length++;
    return length;
}

int strcmp(const char *left, const char *right) {
    while (*left && *left == *right) {
        left++;
        right++;
    }
    return *left - *right;
}

int strncmp(const char *left, const char *right, size_t length) {
    for (; length; length--) {
        if (*left != *right) return *left - *right;
        if (!*left) return 0;
        left++;
        right++;
    }
    return 0;
}

char *strcpy(char *to, const char *from) {
    char *at = to;
    while ((*at++ = *from++)) ;
    return to;
}

char *strncpy(char *to, const char *from, size_t length) {
    size_t at = 0;
    for (; at < length && from[at]; at++) to[at] = from[at];
    for (; at < length; at++) to[at] = 0;
    return to;
}

char *strcat(char *to, const char *from) {
    char *at = to;
    while (*at) at++;
    while ((*at++ = *from++)) ;
    return to;
}

char *strstr(const char *text, const char *wanted) {
    for (;; text++) {
        size_t length = 0;
        while (wanted[length] && text[length] == wanted[length]) length++;
        if (!wanted[length]) return (char *)text;
        if (!*text) return NULL;
    }
}

char *strchr(const char *text, int letter) {
    return __find(text, letter, 0);
}

char *strrchr(const char *text, int letter) {
    return __find(text, letter, 1);
}

char *__find(const char *text, int letter, int is_last) {
    const char *found = NULL;
    for (;; text++) {
        if (*text == (char)letter) {
            found = text;
            if (!is_last) break;
        }
        if (!*text) break;
    }
    return (char *)found;
}

void *memset(void *place, int value, size_t length) {
    char *at = place;
    while (length--) *at++ = (char)value;
    return place;
}

void *memmove(void *to, const void *from, size_t length) {
    if (to <= from) return memcpy(to, from, length);
    while (length--) ((char *)to)[length] = ((const char *)from)[length];
    return to;
}

void *memcpy(void *to, const void *from, size_t length) {
    __copy(to, from, length);
    return to;
}

// Va hacia delante: `memmove` cuenta con ello.
void __copy(void *to, const void *from, size_t length) {
    char *at = to;
    const char *source = from;
    if ((((long)to | (long)from) & 7) == 0) {
        for (; length >= 8; length -= 8, at += 8, source += 8) *(long *)at = *(long *)source;
    }
    while (length--) *at++ = *source++;
}

int memcmp(const void *left, const void *right, size_t length) {
    const char *a = left, *b = right;
    for (; length--; a++, b++) {
        if (*a != *b) return *a - *b;
    }
    return 0;
}

int ispunct(int letter) {
    return isprint(letter) && letter != ' ' && !isalnum(letter);
}

int isprint(int letter) {
    return letter >= 32 && letter < 127;
}

int isalnum(int letter) {
    return isalpha(letter) || isdigit(letter);
}

int isxdigit(int letter) {
    return isdigit(letter) || (tolower(letter) >= 'a' && tolower(letter) <= 'f');
}

int isalpha(int letter) {
    return isupper(letter) || islower(letter);
}

int isspace(int letter) {
    return letter == ' ' || (letter >= 9 && letter <= 13);
}

int toupper(int letter) {
    return islower(letter) ? letter - 32 : letter;
}

int tolower(int letter) {
    return isupper(letter) ? letter + 32 : letter;
}

int isdigit(int letter) {
    return letter >= '0' && letter <= '9';
}

int isupper(int letter) {
    return letter >= 'A' && letter <= 'Z';
}

int islower(int letter) {
    return letter >= 'a' && letter <= 'z';
}
