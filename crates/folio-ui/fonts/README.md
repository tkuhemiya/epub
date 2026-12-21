# Bundled faces

Variable fonts from [google/fonts](https://github.com/google/fonts), each under the SIL Open Font License (the `*-OFL.txt` next to it). They are subset to Latin, Greek and common punctuation and symbols (English books; DoD T11), with every OpenType feature and variation axis kept:

```sh
pyftsubset IN.ttf --unicodes=U+0000-024F,U+0259,U+02B0-02FF,U+0300-036F,U+0370-03FF,U+1E00-1EFF,U+2000-206F,U+20A0-20CF,U+2100-215F,U+2190-21FF,U+2200-22FF,U+2460-24FF,U+25A0-25FF,U+2600-26FF,U+FB00-FB06,U+FEFF,U+FFFD \
  --layout-features='*' --name-IDs='*' --name-languages='*' --notdef-outline --no-hinting --output-file=OUT.ttf
```

| File | Family | Role |
|---|---|---|
| Literata | Literata | low-contrast screen serif (default) |
| SourceSerif4 | Source Serif 4 | transitional serif |
| EBGaramond | EB Garamond | high-contrast old-style serif |
| SourceSans3 | Source Sans 3 | humanist sans |
| Inter | Inter | neo-grotesque, close to phone system faces |
| AtkinsonHyperlegibleNext | Atkinson Hyperlegible Next | low-vision legibility sans |
