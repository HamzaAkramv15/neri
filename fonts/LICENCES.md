# Font licences

Every font in this folder is under the SIL Open Font Licence 1.1; the licence text of each sits next to it (`OFL-*.txt`).

| file | what it is | source | made by |
|---|---|---|---|
| `Tiny5.ttf`, `DotGothic16-Regular.ttf`, `TerminessNerdFont*.ttf`, `NotoSans*.ttf`, `NotoSansArabic.ttf`, `NotoEmoji.ttf` | pixel, Japanese, terminal, reading and emoji faces | as in their `OFL-*.txt` | unchanged |
| `NeriSlab.ttf` | heavy geometric sans (clock "slab") | Outfit, weight 800 | `tools/make-widget-fonts.py` |
| `NeriMedium.ttf`, `NeriThin.ttf` | medium and light cuts (weather, month and weekday of "big date") | Outfit, weights 500 and 300 | same |
| `NeriCondensed.ttf` | tall condensed capitals and digits (day number of "big date", wasteland plate) | Bebas Neue | same |
| `NeriSerifItalic.ttf` | italic serif (date of "slab") | Instrument Serif Italic | same |
| `NeriSpaceMono.ttf` | mono for small captions | Space Mono | same |
| `NeriMono.ttf`, `NeriMonoBold.ttf` | mono for "display board", "terminal", uptime, world clocks | JetBrains Mono, weights 500 and 700 | same |

The "Neri ..." files are modified copies: one weight cut from the variable font and a subset (Latin, Latin-1, Cyrillic, punctuation) to keep them small (25-47 KB each). They are renamed ("Neri Slab" and so on) as the OFL asks of a modified version; none of the sources declares a Reserved Font Name. The fonts are installed files (`~/.local/share/fonts/neri`), not part of the shell binary. A widget picks one in Settings, widget, font; each design has its own default.
