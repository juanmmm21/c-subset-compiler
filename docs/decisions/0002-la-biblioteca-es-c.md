# 0002 — La biblioteca está en el mismo C y se compila cada vez

**Estado:** aceptada (2026-12-24)

## Contexto

Un programa en C espera tener `printf`, `malloc` o `strlen`. Podrían ir ya compiladas, pero haría falta un enlazador, un formato para ellas y otro paso al construir el sistema.

## Decisión

- La biblioteca es texto en C dentro del compilador, que la lee después del programa.
- Solo se genera lo que se usa. Para saberlo en una pasada, cada función va antes que las que ella llama.
- Las cabeceras no existen: `#include <...>` se acepta y se salta, porque todo está declarado siempre. Un programa puede usar esos mismos nombres para lo suyo, y la biblioteca sigue con los de ella.
- Lo que solo puede hacer la máquina, una llamada al sistema y llegar a los argumentos sin nombre, son dos funciones que el compilador conoce y que solo existen dentro de la biblioteca.
- La salida se junta y se manda al acabar cada línea, antes de leer y antes de dormir.

## Consecuencias

- La biblioteca es la primera prueba del compilador, y de las más duras.
- Leerla cuesta unas décimas de milisegundo en un ordenador de hoy, en cada compilación.
- `malloc` reparte 64 KiB fijos, que solo ocupan sitio si se usa.
