# Emojis

Los PNG salen de [Noto Emoji v2.038](https://github.com/googlefonts/noto-emoji/tree/v2.038/png/128),
bajo licencia Apache 2.0. `flags/` contiene los pares de indicadores regionales.

El binario usa las hojas de 32 px de `pages/`, generadas con:

```bash
python3 tools/pack_emoji.py
```

Si un emoji no tiene sprite, se usa `NotoEmoji.ttf`. Los símbolos de dibujo,
braille y letras matemáticas se dibujan con `Segoe UI Symbol` o con
`NotoSansMono-Regular.ttf`.
