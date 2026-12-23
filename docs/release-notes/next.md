# Pendiente para la próxima versión · Pending for the next release

## Español

### Novedades

- **Iconos propios.** La barra lateral, las conversaciones y las integraciones usan dibujos hechos por Nodalia: piezas sólidas y redondeadas, siempre con la misma separación entre ellas, y una de sus piezas lleva el color de la app.
- **Un mismo lenguaje.** Todas las apps de Enterprise dibujan sus iconos con el mismo juego, así que una misma orden se ve igual en todas.
- **Nítidos en claro y en oscuro.** Los bordes se ajustan a los píxeles de la pantalla, y una orden desactivada se ve en un solo tono.
- **Icono de la aplicación nuevo.** Alexander Graham Bell sigue siendo la cara de Ágora, ahora dibujado por Nodalia, entre dos globos de conversación, todo en verde azulado. Las apps de Enterprise usan un solo color profundo, para reconocerlas juntas de un vistazo.

### Correcciones

- **Aclaración sobre la versión anterior de seguridad.** Los avisos RUSTSEC-2026-0330 y 0331 no afectan a Ágora: la biblioteca señalada (`libcrux-kem`) figura en la lista de dependencias pero nunca se ha compilado dentro de la aplicación. El cifrado poscuántico usa otra implementación, que rechaza con un error las claves de longitud incorrecta, y ahora hay una prueba que lo comprueba. La protección contra fallos de la biblioteca MLS se mantiene. No hace falta hacer nada.

## English

### What's new

- **Our own icons.** The sidebar, the conversations and the integrations use drawings made by Nodalia: solid, rounded pieces with the same gap between them, and one of its pieces carries the colour of the app.
- **One language.** All the Enterprise apps draw their icons from the same set, so the same command looks the same in every one.
- **Sharp in light and dark.** Edges are fitted to the pixels of the screen, and a disabled command is drawn in a single tone.
- **A new app icon.** Alexander Graham Bell is still the face of Ágora, now drawn by Nodalia, between two speech bubbles, all in teal. The Enterprise apps use one deep colour, so they are recognised together at a glance.

### Fixes

- **A correction about an earlier security release.** RUSTSEC-2026-0330 and 0331 do not affect Ágora: the library they name (`libcrux-kem`) is listed among the dependencies but has never been compiled into the app. The post-quantum encryption uses a different implementation, which refuses keys of the wrong length with an error, and a test now checks that. The protection against failures of the MLS library stays. There is nothing to do.
