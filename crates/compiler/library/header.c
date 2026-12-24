// Lo que un programa puede usar sin declararlo. Sustituye a las cabeceras de C.

#define NULL 0
#define EOF (-1)
#define EXIT_SUCCESS 0
#define EXIT_FAILURE 1
#define RAND_MAX 2147483647
#define CLOCKS_PER_SEC 1000
#define CHAR_BIT 8
#define UCHAR_MAX 255
#define SHRT_MIN (-32768)
#define SHRT_MAX 32767
#define USHRT_MAX 65535
#define INT_MIN (-2147483647 - 1)
#define INT_MAX 2147483647
#define UINT_MAX 4294967295u
#define LONG_MIN (-9223372036854775807l - 1)
#define LONG_MAX 9223372036854775807l
#define ULONG_MAX 18446744073709551615ul

typedef unsigned long size_t;
typedef long ssize_t;
typedef long clock_t;
typedef signed char int8_t;
typedef short int16_t;
typedef int int32_t;
typedef long int64_t;
typedef unsigned char uint8_t;
typedef unsigned short uint16_t;
typedef unsigned int uint32_t;
typedef unsigned long uint64_t;
typedef long intptr_t;
typedef unsigned long uintptr_t;

int main(int count, char **arguments);
void exit(int code);

int printf(const char *format, ...);
int sprintf(char *to, const char *format, ...);
int snprintf(char *to, size_t room, const char *format, ...);
int puts(const char *text);
int putchar(int letter);
int getchar(void);
int getkey(int milliseconds);

void *malloc(size_t size);
void *calloc(size_t count, size_t size);
void *realloc(void *old, size_t size);
void free(void *place);

size_t strlen(const char *text);
int strcmp(const char *left, const char *right);
int strncmp(const char *left, const char *right, size_t length);
char *strcpy(char *to, const char *from);
char *strncpy(char *to, const char *from, size_t length);
char *strcat(char *to, const char *from);
char *strchr(const char *text, int letter);
char *strrchr(const char *text, int letter);
char *strstr(const char *text, const char *wanted);
void *memset(void *place, int value, size_t length);
void *memcpy(void *to, const void *from, size_t length);
void *memmove(void *to, const void *from, size_t length);
int memcmp(const void *left, const void *right, size_t length);

int atoi(const char *text);
long atol(const char *text);
int abs(int number);
long labs(long number);
int rand(void);
void srand(unsigned seed);

int isdigit(int letter);
int isxdigit(int letter);
int isalpha(int letter);
int isalnum(int letter);
int isspace(int letter);
int isupper(int letter);
int islower(int letter);
int isprint(int letter);
int ispunct(int letter);
int toupper(int letter);
int tolower(int letter);

unsigned sleep(unsigned seconds);
int usleep(unsigned microseconds);
clock_t clock(void);

int __format(char *to, long room, const char *format, long *next);
int __emit(char *to, long room, int count, int letter);
int __output(int letter);
long __digits(unsigned long value, char *digits, int base, int is_upper);
int __random(int is_seed, unsigned seed);
void __copy(void *to, const void *from, size_t length);
char *__find(const char *text, int letter, int is_last);
