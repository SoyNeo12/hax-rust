# Parche local de maudio 0.1.15

Código de [maudio 0.1.15](https://github.com/someotherself/maudio/tree/efe8b46801468445900ea3ee8b99d6355e119847/crates/maudio),
licencia MIT. Sólo se incluyen `src/`, `LICENSE` y el manifiesto de la librería.

En `src/sound/sound_flags.rs` se implementa `From<SoundFlags>` para
`SoundFlagsRaw` en lugar de `i32`. El tipo generado es `c_uint` en Windows GNU
y `c_int` en MSVC, y la versión original no compila en GNU. Los bits, las firmas
FFI y la reproducción no cambian. Se puede quitar cuando upstream soporte las
dos ABI.
