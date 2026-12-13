# Parche local de fontdue

Basado en fontdue 0.9.5 (`mooman219/fontdue@1a84e6d`). Sólo cambia
`src/font.rs`: guarda el contorno original y arma la geometría cuando hace
falta, en lugar de aplanar toda la fuente al cargarla. La cobertura, el
rasterizado, el kerning y el tamaño de los glifos son los mismos.

La interfaz usa un atlas propio para los glifos ya rasterizados.
