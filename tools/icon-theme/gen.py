#!/usr/bin/env python3
"""Neri icon theme generator: writes a freedesktop icon theme (index.theme + scalable SVGs) from the drawing below.

    gen.py OUTDIR [--accent #rrggbb]

Own drawing, no shape is taken from another icon set (docs/ICON-THEME.md). Every icon lives on a 16 unit grid,
so at 16 px one unit is one pixel and at 32/48/64 px the edges stay on pixels. Files are a coloured page (fill from
the category hue, darkened until white ink has 3.4:1 on it, so the icon reads on dark and on light backgrounds)
with a lighter folded corner and a white 1.5 unit line glyph; folders use the accent; apps are squircle tiles.
Glyph coordinates sit on half units (+-0.5, 1.5, 2.5) around the glyph centre, so 1.5 strokes are crisp at 16 px.
"""
import colorsys, os, sys

# ---------------------------------------------------------------- colour
def hsl(h, s, l):
    r, g, b = colorsys.hls_to_rgb((h % 360) / 360, l, s)
    return (r, g, b)

def lum(c):
    f = lambda v: v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4
    return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])

def contrast_white(c):
    return 1.05 / (lum(c) + 0.05)

def hexc(c):
    return "#%02x%02x%02x" % tuple(round(max(0, min(1, v)) * 255) for v in c)

def mix(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))

WHITE = (1.0, 1.0, 1.0)
INK_MIN = 3.4

def tone(h, s=0.58, l=0.50):
    """the body colour of a hue: as light as it can be while white ink keeps INK_MIN"""
    while l > 0.15:
        c = hsl(h, s, l)
        if contrast_white(c) >= INK_MIN:
            return c
        l -= 0.01
    return hsl(h, s, 0.15)

def parse_hex(s):
    s = s.lstrip("#")
    return tuple(int(s[i:i + 2], 16) / 255 for i in (0, 2, 4))

def hue_of(c):
    return colorsys.rgb_to_hls(*c)[0] * 360

# ---------------------------------------------------------------- glyphs (local coordinates, +-2.5)
INK = "#ffffff"
G = {
    "lines": 'M-2.5-2.5H2.5M-2.5-.5H2.5M-2.5 1.5H.5',
    "grid": 'M-2.5-2.5h5v5h-5zM-2.5-.5h5M.5-2.5v5',
    "slides": 'M-2.5-2.5h5v3.5h-5zM.5 1v1.5M-1.5 2.5h4',
    "pdf": 'M-2.5 1.5Q-1.5-2.5 0-.5Q1.5 1.5 2.5-2',
    "image": 'M-2.5 2.5L-1.2-.5L.2 2.5ZM-.3 2.5L1.2 .3L2.5 2.5ZM1.5-2.3a.8.8 0 1 0 .01 0Z',
    "note": 'M.5 1.5V-2.5L2.5-1.5M-2.5 1.5a1.5 1.2 0 1 0 3 0a1.5 1.2 0 1 0-3 0',
    "play": 'M-1.5-2.5L2.5 0L-1.5 2.5Z',
    "zip": 'M-2.5-2.5h5v1.5h-5zM-2 -1V2.5H2V-1M-.5 .5H.5',
    "code": 'M-1-2L-2.5 0L-1 2M1-2L2.5 0L1 2',
    "sliders": 'M-2.5-1.5h5M-2.5 1.5h5',
    "braces": 'M-.5-2.5Q-1.5-2.5-1.5-1.5V-.5Q-1.5 0-2.5 0Q-1.5 0-1.5 .5V1.5Q-1.5 2.5-.5 2.5M.5-2.5Q1.5-2.5 1.5-1.5V-.5Q1.5 0 2.5 0Q1.5 0 1.5 .5V1.5Q1.5 2.5 .5 2.5',
    "term": 'M-2.5-1.5L-.5 0L-2.5 1.5M.5 1.5H2.5',
    "bolt": 'M.5-2.5L-1.5 .5H1.5L-.5 2.5',
    "font": 'M-2 2.5L0-2.5L2 2.5M-1 .5H1',
    "disc": 'M-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0',
    "cube": 'M0-2.5L2.5-1V1L0 2.5L-2.5 1V-1ZM0 0V2.5M0 0L2.5-1M0 0L-2.5-1',
    "tray": 'M.5-2.5V.5M-1.5-1.5L.5 .5L2.5-1.5M-2.5 2.5H2.5',
    "book": 'M0-1.5V2.5M-2.5-2Q-1-2.5 0-1.5Q1-2.5 2.5-2V2Q1 1.5 0 2.5Q-1 1.5-2.5 2Z',
    "cal": 'M-2.5-1.5h5v4h-5zM-2.5 .5h5M-1-2.5v1.5M1-2.5v1.5',
    "user": 'M-1.5-1a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0M-2.5 2.5Q0-.5 2.5 2.5',
    "db": 'M-2.5-1.5a2.5 1 0 1 0 5 0a2.5 1 0 1 0-5 0M-2.5-1.5V1.5Q0 3.5 2.5 1.5V-1.5M-2.5 0Q0 2 2.5 0',
    "q": 'M-1.5-1.5Q-1.5-2.5 0-2.5Q1.5-2.5 1.5-1Q1.5 0 0 .5V1M0 2.5V2.6',
    "globe": 'M-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0M-2.5 0H2.5M0-2.5Q-1.5 0 0 2.5M0-2.5Q1.5 0 0 2.5',
    "mail": 'M-2.5-1.5h5v4h-5zM-2.5-1.5L0 .5L2.5-1.5',
    "key": 'M-2.5 1.5a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0M.5 .5L2.5-1.5M1.5-.5L2.5 .5',
    "chip": 'M-1.5-1.5h3v3h-3zM-.5-2.5v1M1-2.5v1M-.5 1.5v1M1 1.5v1M-2.5-.5h1M-2.5 1h1M1.5-.5h1M1.5 1h1',
    "pen": 'M-2.5 2.5L-2 .5L1-2.5L2.5-1L-.5 2Z',
    "star": 'M0-2.5L.8-.8L2.5-.6L1.3 .6L1.6 2.4L0 1.5L-1.6 2.4L-1.3 .6L-2.5-.6L-.8-.8Z',
    "house": 'M-2.5 0L0-2.5L2.5 0M-1.5-.5V2.5H1.5V-.5',
    "down": 'M0-2.5V1.5M-2 -.5L0 1.5L2-.5M-2.5 2.5H2.5',
    "monitor": 'M-2.5-2.5h5v3.5h-5zM0 1V2.5M-1.5 2.5h3',
    "film": 'M-2.5-2.5h5v5h-5zM-2.5-.5h5M-2.5 1.5h5',
    "wave": 'M-2.5 0V0M-1.5-1V1M-.5-2V2M.5-1V1M1.5-2V2M2.5 0V0',
    "cloud": 'M-2.5 1.5a1.5 1.5 0 0 1 .3-3a2 2 0 0 1 3.7-.3a1.8 1.8 0 0 1 1.5 3.3Z',
    "wifi": 'M-2.5-.5Q0-2.5 2.5-.5M-1.5 1Q0-.2 1.5 1M0 2.5V2.6',
    "usb": 'M0-2.5V2.5M0-1.5L-1.5 0M0 0L1.5-1M-.5 2.5H.5',
    "camera": 'M-2.5-1h5v3.5h-5zM-1-1L-.5-2.5H.5L1-1M-.5 .75a1 1 0 1 0 1 0a1 1 0 1 0-1 0',
    "phone": 'M-1.5-2.5h3v5h-3zM-.5 1.5h1',
    "gamepad": 'M-2.5-1h5v3h-5zM-1.5 .5H-.5M-1 0V1M1 .25V.35',
    "palette": 'M0-2.5Q-2.5-2.5-2.5 0Q-2.5 2.5 0 2.5Q1 2.5 1 1.5Q1 .5 2 .5Q2.5 .5 2.5 0Q2.5-2.5 0-2.5Z',
    "chat": 'M-2.5-2.5h5v3.5h-3L-2.5 2.5V1Z',
    "doc": 'M-1.5-2.5h3v5h-3zM-.5-.5h1M-.5 1h1',
    "mag": 'M-1-1a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0M-.5 .5L-2.5 2.5',
    "cog": 'M-1 0a1 1 0 1 0 2 0a1 1 0 1 0-2 0M0-2.5V-1.5M0 1.5V2.5M-2.5 0H-1.5M1.5 0H2.5M-1.8-1.8L-1.1-1.1M1.1 1.1L1.8 1.8M-1.8 1.8L-1.1 1.1M1.1-1.1L1.8-1.8',
    "calc": 'M-2.5-2.5h5v5h-5zM-1.5-1H1.5M-1.5 .5H-1.4M0 .5H.1M1.5 .5H1.6M-1.5 1.7H-1.4M0 1.7H.1M1.5 1.7H1.6',
    "mic": 'M-1 -2.5h2v3h-2zM-2 0Q-2 1.5 0 1.5Q2 1.5 2 0M0 1.5V2.5',
    "tag": 'M-2.5-.5L.5-2.5H2.5V-.5L-.5 2.5Z',
    "heart": 'M0 2.5L-2.3 0Q-2.5-2.5 -.8-2.2Q0-2 0-1.2Q0-2 .8-2.2Q2.5-2.5 2.3 0Z',
    "fold": 'M-2.5-1.5V2.5H2.5V-.5H.5L-.5-1.5Z',
    "shot": 'M-2.5-1V-2.5H-1M1-2.5H2.5V-1M2.5 1V2.5H1M-1 2.5H-2.5V1M-.5 0a.5.5 0 1 0 1 0a.5.5 0 1 0-1 0',
    "gauge": 'M-2.5 1.5a2.5 2.5 0 1 1 5 0M0 1.5L1.5-.5',
    "lock": 'M-2 0h4v2.5h-4zM-1-0V-1a1 1 0 0 1 2 0V0',
    "arrow": 'M-2.5 2.5L2 -2M-.5-2.5H2V0',
    "trash": 'M-2.5-1.5h5M-.5-2.5h1M-1.5-1.5V2.5H1.5V-1.5',
    "sun": 'M-1 0a1 1 0 1 0 2 0a1 1 0 1 0-2 0M0-2.5V-1.7M0 1.7V2.5M-2.5 0H-1.7M1.7 0H2.5',
    "plus": 'M0-2.5V2.5M-2.5 0H2.5',
    "pkg": 'M-2.5-1.5h5v4h-5zM-2.5-.5h5M-.5-2.5h1',
}

# ---------------------------------------------------------------- shapes
def svg(body):
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="64" height="64">\n' + body + '</svg>\n')

def glyph(name, cx=8, cy=10, s=1.0, ink=INK, sw=1.5, fill=False):
    d = G[name]
    f = ink if (fill or name == "image") else "none"
    return (f'<path transform="translate({cx} {cy}) scale({s})" d="{d}" fill="{f}" stroke="{ink}" '
            f'stroke-width="{(0.8 if name == "image" else sw) / s:g}" stroke-linecap="round" stroke-linejoin="round"/>\n')

def page(h, g=None, sat=0.58, extra=""):
    """a file: coloured page, lighter folded corner, white line glyph"""
    c = tone(h, sat)
    fold = mix(c, WHITE, 0.30)
    shade = mix(c, (0, 0, 0), 0.0)
    out = (f'<path d="M4 2H8L12 6V14H4Z" fill="{hexc(c)}" stroke="{hexc(c)}" stroke-width="2" stroke-linejoin="round"/>\n'
           f'<path d="M8 2V6H12Z" fill="{hexc(fold)}" stroke="{hexc(fold)}" stroke-width="2" stroke-linejoin="round"/>\n')
    if g:
        out += glyph(g)
    return out + extra

def folder(accent, g=None, open_=False, badge=None):
    h = hue_of(accent)
    front = accent if contrast_white(accent) >= INK_MIN else tone(h, 0.62, 0.58)
    back = mix(front, (0, 0, 0), 0.32)
    hi = mix(front, WHITE, 0.22)
    out = (f'<path d="M3 3H6.5L8 4.5H13V13H3Z" fill="{hexc(back)}" stroke="{hexc(back)}" stroke-width="2" stroke-linejoin="round"/>\n')
    if open_:
        out += (f'<path d="M3.5 13L5 7H14.5L13 13Z" fill="{hexc(front)}" stroke="{hexc(front)}" stroke-width="2" stroke-linejoin="round"/>\n')
        gcx, gcy = 9, 10
    else:
        out += (f'<path d="M3 6H13V13H3Z" fill="{hexc(front)}" stroke="{hexc(front)}" stroke-width="2" stroke-linejoin="round"/>\n'
                f'<path d="M3.5 5.5H12.5" stroke="{hexc(hi)}" stroke-width="1" stroke-linecap="round"/>\n')
        gcx, gcy = 8, 10
    if g:
        out += glyph(g, gcx, gcy, 0.9, sw=1.4)
    return out

def tile(h, g, s=1.3, sat=0.58, l=None):
    """an app: squircle tile with a soft top light and a bigger white glyph"""
    c = tone(h, sat) if l is None else hsl(h, sat, l)
    top = mix(c, WHITE, 0.14)
    return (f'<rect x="1" y="1" width="14" height="14" rx="4" fill="{hexc(c)}"/>\n'
            f'<path d="M1 5Q1 1 5 1H11Q15 1 15 5V7Q8 9 1 7Z" fill="{hexc(top)}" opacity=".55"/>\n'
            + glyph(g, 8, 8, s, sw=1.5))

# ---------------------------------------------------------------- the lists
# hue per category
H = dict(text=215, doc=214, sheet=142, slides=24, pdf=2, image=292, audio=330, video=262, archive=38, code=174, config=196,
         script=150, exec=225, font=348, disk=205, pkg=28, book=14, cal=8, contact=190, d3=280, db=228, unk=220, tor=120, web=204,
         key=48, mail=210)

# mime icon name -> (hue, glyph, sat)
MIME = {}
def mime(names, h, g, sat=0.58):
    for n in names.split():
        MIME[n] = (H[h] if isinstance(h, str) else h, g, sat)

mime("text-x-generic text-plain text-x-log text-x-readme text-markdown text-x-markdown text-x-changelog text-x-authors text-x-copying text-x-install text-x-tex text-x-makefile", "text", "lines", 0.18)
mime("x-office-document application-vnd.oasis.opendocument.text application-msword application-vnd.openxmlformats-officedocument.wordprocessingml.document application-rtf application-vnd.oasis.opendocument.text-template", "doc", "lines")
mime("x-office-spreadsheet application-vnd.oasis.opendocument.spreadsheet application-vnd.ms-excel application-vnd.openxmlformats-officedocument.spreadsheetml.sheet text-csv text-tab-separated-values", "sheet", "grid")
mime("x-office-presentation application-vnd.oasis.opendocument.presentation application-vnd.ms-powerpoint application-vnd.openxmlformats-officedocument.presentationml.presentation", "slides", "slides")
mime("application-pdf application-postscript application-x-bzpdf application-x-gzpdf image-vnd.djvu application-illustrator", "pdf", "pdf", 0.62)
mime("image-x-generic image-png image-jpeg image-gif image-webp image-bmp image-tiff image-avif image-heif image-heic image-x-icon image-x-xcf image-x-portable-pixmap image-x-psd image-vnd.adobe.photoshop image-x-raw image-x-dcraw", "image", "image")
mime("image-svg+xml image-svg+xml-compressed image-x-eps application-x-krita application-vnd.oasis.opendocument.graphics x-office-drawing", 300, "pen")
mime("audio-x-generic audio-mpeg audio-ogg audio-flac audio-x-wav audio-x-vorbis+ogg audio-x-opus+ogg audio-aac audio-mp4 audio-x-ms-wma audio-x-matroska audio-midi audio-x-mp3 audio-x-flac application-ogg audio-x-m4a audio-x-aiff audio-webm audio-vnd.wave audio-x-mpegurl audio-x-scpls", "audio", "note")
mime("video-x-generic video-mp4 video-x-matroska video-webm video-quicktime video-x-msvideo video-mpeg video-ogg video-x-flv video-x-ms-wmv video-vnd.mpegurl video-3gpp application-x-matroska", "video", "play")
mime("package-x-generic application-zip application-x-tar application-x-compressed-tar application-x-7z-compressed application-x-rar application-x-xz-compressed-tar application-x-bzip-compressed-tar application-x-zstd-compressed-tar application-gzip application-x-bzip2 application-x-xz application-zstd application-x-archive application-x-cpio application-x-lzma application-vnd.rar application-x-lha application-x-zip application-x-zip-compressed application-x-gtar application-x-compress application-x-cd-image-archive application-x-stuffit application-x-compressed-xz", "archive", "zip")
mime("application-x-rpm application-x-deb application-vnd.debian.binary-package application-vnd.flatpak application-vnd.flatpak.ref application-vnd.snap application-x-appimage application-vnd.appimage application-x-java-archive application-java-archive application-x-msi application-x-ms-dos-executable-installer application-x-apk application-vnd.android.package-archive application-x-source-rpm application-x-archlinux-package application-x-xz-pkg", "pkg", "pkg")
mime("text-x-script text-x-python text-x-python3 application-x-python-bytecode text-x-java text-x-csrc text-x-chdr text-x-c++src text-x-c++hdr text-x-c++ text-x-csharp text-x-go text-x-rust text-rust text-x-javascript application-javascript application-x-javascript text-javascript text-x-typescript application-typescript text-x-php application-x-php text-x-ruby application-x-ruby text-x-lua text-x-perl application-x-perl text-x-haskell text-x-kotlin text-x-swift text-x-scala text-x-sql text-x-diff text-x-patch text-x-dart text-x-zig text-x-nim text-x-vala text-x-objcsrc text-x-ocaml text-x-r text-css text-x-scss text-x-sass text-x-less text-html application-xhtml+xml text-xml application-xml application-x-sh application-x-php text-x-cmake text-x-meson text-x-java-source text-x-elixir text-x-erlang text-x-clojure", "code", "code")
mime("text-html application-xhtml+xml", "web", "globe")
mime("text-x-shellscript application-x-shellscript text-x-sh application-x-shell application-x-csh text-x-batch application-x-bat application-x-powershell text-x-fish", "script", "term")
mime("application-json application-x-yaml text-yaml text-x-yaml application-toml text-x-toml application-x-desktop text-x-ini text-x-properties text-x-conf application-x-conf application-x-config text-x-systemd-unit application-x-wine-extension-ini application-x-theme application-x-kdelnk application-vnd.kde.kcfg", "config", "braces")
mime("application-x-executable application-x-sharedlib application-x-pie-executable application-x-object application-x-core application-vnd.microsoft.portable-executable application-x-ms-dos-executable application-x-ms-shortcut application-x-elf application-x-mach-binary application-x-wasm application-wasm application-x-shared-library-la application-x-sharedlib", "exec", "bolt")
mime("font-x-generic application-x-font-ttf application-x-font-otf application-x-font-woff font-ttf font-otf font-woff font-woff2 application-font-woff application-x-font-type1 application-x-font-pcf application-x-font-bdf application-vnd.ms-fontobject application-x-font-ttc font-sfnt font-collection", "font", "font")
mime("application-x-cd-image application-x-iso9660-image application-x-raw-disk-image application-x-raw-disk-image-xz-compressed application-x-qcow2-image application-vnd.efi.iso application-x-virtualbox-vdi application-x-vmdk application-x-virtualbox-vhd application-x-ms-vhd application-x-apple-diskimage application-x-floppy-image application-x-img application-x-extension-img application-x-wii-rom application-x-cue application-x-toc application-x-nrg", "disk", "disc")
mime("application-x-bittorrent application-x-torrent", "tor", "tray")
mime("application-epub+zip application-x-mobipocket-ebook application-vnd.amazon.ebook application-x-fictionbook+xml application-x-cbz application-x-cbr application-vnd.comicbook+zip application-vnd.comicbook-rar application-x-azw3 application-x-ibooks+zip application-x-kindle-ebook text-x-ebook", "book", "book")
mime("text-calendar application-ics text-x-vcalendar application-vnd.ms-outlook-calendar", "cal", "cal")
mime("text-vcard text-x-vcard x-office-address-book application-vnd.oasis.opendocument.vcard text-directory application-pgp-keys", "contact", "user")
mime("application-x-pgp-keys application-pgp-signature application-pkcs7-signature application-pkcs12 application-x-x509-ca-cert application-x-pem-file application-pkix-cert application-x-cert application-pgp-encrypted application-x-pkcs12 application-x-ssh-key application-x-gnupg-keyring application-x-x509-user-cert application-vnd.shana.informed.formdata", "key", "key")
mime("model-gltf-binary model-gltf+json model-stl model-obj model-x-blender application-x-blender model-vnd.collada+xml application-x-3ds model-3mf application-sla application-x-freecad application-x-fbx model-x-fbx application-x-openscad application-x-gcode model-iges model-step application-x-stl application-vnd.ms-3mfdocument", "d3", "cube")
mime("application-x-sqlite3 application-vnd.sqlite3 application-x-sqlite2 application-vnd.oasis.opendocument.database application-x-kexiproject-sqlite3 application-x-mdb application-x-dbf application-x-hdf application-x-parquet application-x-feather application-x-leveldb application-x-lmdb application-vnd.oasis.opendocument.base text-x-sql", "db", "db")
mime("application-x-mailbox message-rfc822 application-vnd.ms-outlook message-news application-x-mbox application-x-eml application-x-emlx application-mbox text-x-mail", "mail", "mail")
mime("application-octet-stream application-x-zerosize unknown application-x-generic application-x-trash application-x-backup text-x-backup application-x-temporary application-x-partial-download application-x-cache application-vnd.fdsn.seed application-x-java application-x-bytecode", "unk", "q", 0.12)
mime("text-vtt application-x-subrip text-x-srt application-x-subtitle application-x-sami text-x-ssa application-x-ass text-x-lyrics application-x-lrc application-x-ms-sub", "text", "lines", 0.2)
mime("application-x-gnumeric application-x-kspread application-x-quattropro application-x-lotus", "sheet", "grid")
mime("application-vnd.oasis.opendocument.chart application-vnd.oasis.opendocument.formula application-x-mathematica", "doc", "sliders")
mime("application-x-shared-lib application-x-pak application-x-dosexec application-x-wine application-vnd.microsoft.portable-executable-lib", "exec", "chip")

# places: name -> (glyph, hue or None=accent)
PLACES = {
    "folder": None, "inode-directory": None, "folder-visiting": None, "folder-drag-accept": None, "folder-new": "plus",
    "folder-open": "OPEN", "folder-documents": "lines", "folder-download": "down", "folder-music": "note", "folder-pictures": "image",
    "folder-videos": "film", "folder-publicshare": "wifi", "folder-templates": "doc", "folder-recent": "cog", "folder-favorites": "star",
    "folder-remote": "cloud", "folder-cloud": "cloud", "folder-network": "globe", "folder-saved-search": "mag", "folder-projects": "code",
    "folder-code": "code", "folder-games": "gamepad", "folder-locked": "lock", "folder-encrypted": "key", "folder-symbolic-link": "arrow", "folder-git": "fold",
    "user-home": "house", "user-desktop": "monitor", "user-bookmarks": "star", "folder-bookmarks": "star", "folder-link": "arrow",
    "network-workgroup": "globe", "network-server": "chip", "network-server-symbolic": "chip", "folder-cloud-sync": "cloud", "folder-camera": "camera", "folder-phone": "phone",
}

# devices: name -> drawer
def trash(accent, full):
    c = mix(tone(hue_of(accent), 0.12), (0, 0, 0), 0.0)
    lid = mix(c, WHITE, 0.25)
    out = (f'<path d="M5 5H11V13H5Z" fill="{hexc(c)}" stroke="{hexc(c)}" stroke-width="2" stroke-linejoin="round"/>\n'
           f'<path d="M3 4H13" stroke="{hexc(lid)}" stroke-width="2" stroke-linecap="round"/>\n'
           f'<path d="M7 2.5H9" stroke="{hexc(lid)}" stroke-width="1.5" stroke-linecap="round"/>\n'
           f'<path d="M6.5 7V11M8 7V11M9.5 7V11" stroke="#ffffff" stroke-width="1" stroke-linecap="round"/>\n')
    if full:
        out += f'<path d="M5.5 3.2L7 1.5M10.5 3.2L9 1.5" stroke="{hexc(mix(lid, WHITE, .3))}" stroke-width="1" stroke-linecap="round"/>\n'
    return out

def drive(h, kind):
    c = tone(h, 0.12)
    dark = mix(c, (0, 0, 0), 0.30)
    if kind == "usb":
        return (f'<path d="M5 5H11V13H5Z" fill="{hexc(c)}" stroke="{hexc(c)}" stroke-width="2" stroke-linejoin="round"/>\n'
                f'<path d="M6 1.5H10V4H6Z" fill="{hexc(dark)}" stroke="{hexc(dark)}" stroke-width="1" stroke-linejoin="round"/>\n'
                + '<path d="M7 8.5V10M9 8.5V10" stroke="#ffffff" stroke-width="1.5" stroke-linecap="round"/>\n')
    if kind == "optical":
        return (f'<circle cx="8" cy="8" r="6" fill="{hexc(tone(h, .45))}"/>\n<circle cx="8" cy="8" r="2" fill="{hexc(dark)}"/>\n'
                f'<path d="M3.5 6.5A5 5 0 0 1 6.5 3.5" stroke="#ffffff" stroke-width="1" stroke-linecap="round" fill="none" opacity=".7"/>\n')
    if kind == "phone":
        return (f'<path d="M5 3H11V13H5Z" fill="{hexc(c)}" stroke="{hexc(c)}" stroke-width="2" stroke-linejoin="round"/>\n'
                f'<path d="M7 11.5H9" stroke="#ffffff" stroke-width="1.5" stroke-linecap="round"/>\n')
    if kind == "camera":
        return (f'<path d="M2 6H14V12H2Z" fill="{hexc(c)}" stroke="{hexc(c)}" stroke-width="2" stroke-linejoin="round"/>\n'
                f'<path d="M5.5 5.5L6.5 3.5H9.5L10.5 5.5" fill="{hexc(c)}" stroke="{hexc(c)}" stroke-width="1.5" stroke-linejoin="round"/>\n'
                f'<circle cx="8" cy="9" r="1.8" fill="none" stroke="#ffffff" stroke-width="1.5"/>\n')
    # hard disk / ssd / root
    return (f'<path d="M2 4H14V13H2Z" fill="{hexc(c)}" stroke="{hexc(c)}" stroke-width="2" stroke-linejoin="round"/>\n'
            f'<path d="M3 9H13" stroke="{hexc(dark)}" stroke-width="1" stroke-linecap="round"/>\n'
            f'<path d="M4.5 11.5H7" stroke="#ffffff" stroke-width="1.5" stroke-linecap="round"/>\n'
            f'<circle cx="11.5" cy="11.5" r=".8" fill="#ffffff"/>\n')

DEVICES = {
    "drive-harddisk": "hdd", "drive-harddisk-root": "hdd", "drive-harddisk-system": "hdd", "drive-harddisk-solidstate": "hdd", "drive-multidisk": "hdd",
    "drive-removable-media": "usb", "drive-removable-media-usb": "usb", "media-removable": "usb", "media-flash": "usb", "media-flash-sd-mmc": "usb",
    "drive-optical": "optical", "media-optical": "optical", "media-optical-cd": "optical", "media-optical-dvd": "optical", "media-optical-blu-ray": "optical",
    "media-optical-audio": "optical", "media-optical-video": "optical", "media-optical-data": "optical",
    "phone": "phone", "multimedia-player": "phone", "camera-photo": "camera", "camera-video": "camera", "camera": "camera",
}

# apps: id -> (hue, glyph, scale)
APPS = {
    "neri-files": (212, "fold", 1.3), "neri-view": (292, "image", 1.35), "neri-play": (350, "play", 1.2), "neri-calc": (160, "calc", 1.2),
    "neri-shot": (265, "shot", 1.3), "neri-monitor": (150, "gauge", 1.35), "neri-settings": (222, "sliders", 1.3), "neri-shell": (222, "star", 1.2),
    "system-file-manager": (212, "fold", 1.3), "utilities-terminal": (225, "term", 1.3), "web-browser": (204, "globe", 1.3),
    "internet-web-browser": (204, "globe", 1.3), "accessories-text-editor": (38, "pen", 1.3), "text-editor": (38, "pen", 1.3),
    "multimedia-audio-player": (330, "note", 1.3), "multimedia-video-player": (350, "play", 1.2), "audio-player": (330, "note", 1.3),
    "video-player": (350, "play", 1.2), "preferences-system": (222, "sliders", 1.3), "preferences-desktop": (222, "sliders", 1.3),
    "preferences-desktop-theme": (292, "palette", 1.3), "preferences-system-network": (204, "wifi", 1.3),
    "applications-games": (270, "gamepad", 1.3), "applications-office": (214, "doc", 1.3), "applications-internet": (204, "globe", 1.3),
    "applications-development": (174, "code", 1.3), "applications-graphics": (292, "palette", 1.3), "applications-system": (222, "cog", 1.3),
    "applications-multimedia": (330, "play", 1.2), "applications-utilities": (38, "cog", 1.3), "applications-science": (160, "gauge", 1.3),
    "applications-education": (14, "book", 1.3), "applications-accessories": (38, "pen", 1.3), "applications-other": (220, "cube", 1.3),
    "applications-communication": (190, "chat", 1.3), "applications-engineering": (174, "chip", 1.3),
    "utilities-system-monitor": (150, "gauge", 1.35), "utilities-calculator": (160, "calc", 1.2), "accessories-calculator": (160, "calc", 1.2),
    "accessories-screenshot-tool": (265, "shot", 1.3), "accessories-dictionary": (14, "book", 1.3), "accessories-character-map": (348, "font", 1.3),
    "accessories-archiver": (38, "zip", 1.3), "mail-client": (210, "mail", 1.3), "internet-mail": (210, "mail", 1.3), "internet-chat": (190, "chat", 1.3),
    "office-calendar": (8, "cal", 1.3), "x-office-calendar": (8, "cal", 1.3), "office-address-book": (190, "user", 1.3), "system-software-install": (28, "pkg", 1.3),
    "system-software-update": (28, "tray", 1.3), "system-users": (190, "user", 1.3), "system-run": (225, "term", 1.3), "system-search": (204, "mag", 1.3),
    "image-viewer": (292, "image", 1.35), "document-viewer": (214, "lines", 1.3), "camera-web": (190, "camera", 1.3), "audio-input-microphone": (350, "mic", 1.3),
    "preferences-desktop-keyboard": (220, "sliders", 1.3), "preferences-desktop-display": (204, "monitor", 1.3), "preferences-desktop-sound": (330, "note", 1.3),
    "preferences-desktop-wallpaper": (292, "image", 1.35), "preferences-desktop-locale": (174, "globe", 1.3), "preferences-system-power": (150, "bolt", 1.3),
    "help-about": (222, "q", 1.2), "help-browser": (222, "q", 1.2), "system-help": (222, "q", 1.2), "dialog-information": (204, "q", 1.2),
    "weather-clear": (38, "sun", 1.3), "weather-few-clouds": (204, "cloud", 1.3), "emblem-favorite": (350, "heart", 1.3),
}
# a few well known app ids Neri has no own picture for are NOT drawn on purpose: they keep the icon of the program itself

def apps_svg(h, g, s):
    return tile(h, g, s)

# ---------------------------------------------------------------- the theme
CONTEXTS = [("places", "Places"), ("mimetypes", "MimeTypes"), ("devices", "Devices"), ("apps", "Applications"), ("emblems", "Emblems")]

def emblem(kind):
    if kind == "link":
        return ('<circle cx="11.5" cy="11.5" r="4" fill="#1b1e29"/>\n<path d="M9.5 13.5L13.5 9.5M11 9.5H13.5V12" fill="none" stroke="#ffffff" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>\n')
    if kind == "lock":
        return ('<circle cx="11.5" cy="11.5" r="4" fill="#1b1e29"/>\n' + glyph("lock", 11.5, 11.5, .55, sw=1.2))
    return ('<circle cx="11.5" cy="11.5" r="4" fill="#1b1e29"/>\n<path d="M9.5 11.5L11 13L13.5 10" fill="none" stroke="#ffffff" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>\n')

def build(accent):
    files = {}
    def put(ctx, name, body):
        files[f"scalable/{ctx}/{name}.svg"] = svg(body)
    for name, (h, g, sat) in MIME.items():
        put("mimetypes", name, page(h, g, sat))
    for name, g in PLACES.items():
        if g == "OPEN":
            put("places", name, folder(accent, None, True))
        elif g is None:
            put("places", name, folder(accent))
        else:
            put("places", name, folder(accent, g))
    put("places", "user-trash", trash(accent, False))
    put("places", "user-trash-full", trash(accent, True))
    put("places", "trash-empty", trash(accent, False))
    put("places", "trash-full", trash(accent, True))
    for name, kind in DEVICES.items():
        put("devices", name, drive(205 if kind != "optical" else 262, kind))
    for name, (h, g, s) in APPS.items():
        put("apps", name, apps_svg(h, g, s))
    for name, k in (("emblem-symbolic-link", "link"), ("emblem-readonly", "lock"), ("emblem-locked", "lock"), ("emblem-default", "ok")):
        put("emblems", name, emblem(k))
    return files

def index(names):
    dirs = ",".join(f"scalable/{c}" for c, _ in CONTEXTS)
    out = ["[Icon Theme]", "Name=Neri", "Comment=Neri icons: rounded two-tone tiles with a line glyph (own drawing)", "Inherits=Adwaita,hicolor",
           f"Directories={dirs}", "Example=folder", ""]
    for c, ctx in CONTEXTS:
        out += [f"[scalable/{c}]", "Size=64", "MinSize=8", "MaxSize=512", "Type=Scalable", f"Context={ctx}", ""]
    return "\n".join(out)

def write(outdir, accent):
    import shutil
    if os.path.isdir(outdir):
        shutil.rmtree(outdir)
    files = build(accent)
    files["index.theme"] = index(files)
    for p, t in sorted(files.items()):
        f = os.path.join(outdir, p)
        os.makedirs(os.path.dirname(f), exist_ok=True)
        open(f, "w").write(t)
    return len(files)

DEFAULT_ACCENT = "#6184ce"

if __name__ == "__main__":
    a = sys.argv[1:]
    if not a:
        sys.exit(__doc__)
    acc = DEFAULT_ACCENT
    if "--accent" in a:
        i = a.index("--accent"); acc = a[i + 1]; del a[i:i + 2]
    n = write(a[0], parse_hex(acc))
    print(f"{n} files in {a[0]}")
