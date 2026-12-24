# 0004 — Cada instrucción sabe de qué línea sale

**Estado:** aceptada (2026-12-24)

## Contexto

Vitrine enseña qué hace el ordenador por dentro. Con un programa en C, lo que se entiende no es la instrucción: es la línea. Y los rayos X miran la memoria de la máquina, sin preguntar al núcleo.

## Decisión

El ejecutable lleva, en una zona de solo lectura y en una dirección fija, el texto del programa y una tabla que dice a partir de qué instrucción empieza cada línea. `LineTable` la lee. Lo que es de la biblioteca figura sin línea.

## Consecuencias

- Basta la memoria de un proceso y su contador de programa para saber qué línea ejecuta, aunque el fichero ya no esté en el disco o haya cambiado.
- Cada programa ocupa lo que mida su texto, y 8 bytes por cada cambio de línea.
- Quien tenga el ejecutable tiene el fuente.
