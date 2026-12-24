# 0003 — Qué C entiende, y qué se queda fuera

**Estado:** aceptada (2026-12-24)

## Contexto

La idea es poder escribir en Vitrine los programas con los que se aprende C, y que se vea qué hacen. No compilar programas ajenos.

## Decisión

Se queda fuera:

- **Los decimales.** La máquina no tiene unidad para ellos y habría que hacerlos a mano.
- **`goto`, uniones y campos de bits.** Se usan poco, y casi nunca al aprender.
- **Los punteros a función.** Complican las declaraciones más que ninguna otra cosa.
- **Los structs como argumento o resultado.** Se pueden asignar enteros, que es lo habitual, y pasar por puntero.
- **Las macros con parámetros y los ficheros propios en `#include`.** Un programa es un fichero.
- **Más de ocho argumentos.** Son los que van en registros.

Y es más estricto que C donde C deja pasar un descuido: mezclar números y punteros, o punteros a cosas distintas, es un error y no un aviso. `const` se lee pero no se vigila.

## Consecuencias

- Cada cosa que falta tiene su propio mensaje, en lugar de un «error de sintaxis».
- Lo que acepta lo acepta también gcc, y hace lo mismo: así se prueba. La excepción son las funciones que no están en C, como `getkey`.
