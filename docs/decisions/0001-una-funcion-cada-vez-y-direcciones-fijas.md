# 0001 — Una función cada vez, y cada zona siempre en el mismo sitio

**Estado:** aceptada (2026-12-24)

## Contexto

El compilador corre dentro de Vitrine: sin montón, con una pila de 64 KiB y en una máquina de unos pocos millones de instrucciones por segundo. No cabe un árbol del programa entero, ni conviene dar varias vueltas a todo.

## Decisión

- Se lee una función, se generan sus instrucciones y se olvida su árbol. Las listas tienen un tope, y pasarse es un error que se explica.
- El código, las constantes, los datos, la tabla de líneas y lo que empieza a cero van siempre en las mismas direcciones. Así se conocen al generar, sin enlazador. Las llamadas a funciones que aún no se han visto se rellenan al final.
- Las variables más usadas (cuenta más lo que está dentro de bucles) viven en los registros que se conservan entre llamadas. Lo que se está calculando va en los temporales, por profundidad; lo que no cabe espera en la pila.
- Los saltos se suponen cortos y las funciones sin huecos en la pila. Si al acabar una función no es así, se vuelve a generar sabiéndolo.
- El anidamiento tiene un tope al leer y otro al generar, para no pasarse de la pila.
- Un compilador sin usar es todo ceros. Así sus 550 KiB no van en el ejecutable que lo lleva.

## Consecuencias

- Compilar cuesta lo que mide el programa, y un programa pequeño es cosa de un instante también dentro de la máquina.
- El código no puede pasar de 128 KiB, ni las constantes o los datos con valor de 32 KiB cada uno.
- No hay optimizaciones entre sentencias. Va más rápido que sin registros y más lento que gcc.
