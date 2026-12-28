"""Makes the website in build/site from site/ and docs/: python3 site/build.py (needs markdown and pillow)"""
import html, pathlib, re, shutil
import markdown
from PIL import Image

root = pathlib.Path(__file__).resolve().parent.parent
out = root / "build/site"
repo = "https://github.com/cloudyonthemic/lapbar"
home = "https://cloudyonthemic.github.io/lapbar/"
version = re.search(r'^version = "(.+)"', (root / "Cargo.toml").read_text(), re.M)[1]
download = f"{repo}/releases/latest/download/Lapbar.dmg"

using = ["README", "install", "use", "connect", "limits", "privacy", "troubleshooting"]
working = ["architecture", "build"]
pages = using + working
text = {p: (root / f"docs/{p}.md").read_text() for p in pages}
name = {p: text[p].splitlines()[0].removeprefix("# ") for p in pages} | {"README": "Start here"}
path = lambda p: "docs/" if p == "README" else f"docs/{p}/"
mark = '<svg viewBox="0 0 64 64" aria-hidden="true"><path d="M12 62V36a14 14 0 0 1 14-14h12a14 14 0 0 1 14 14v26" fill="none" stroke="currentColor" stroke-width="8"/><rect x="17" y="12" width="30" height="20" rx="7" fill="#e5484d"/></svg>'

def header(up, docs=False):
    here = ' aria-current="true"' if docs else ""
    return f'''<header class="top"><nav class="wrap" aria-label="Main"><a class="brand" href="{up or "./"}">{mark}Lapbar</a>
<a href="{up}docs/"{here}>Docs</a><a class="code-link" href="{repo}">GitHub</a><a class="button" href="{download}">Download</a></nav></header>'''

def footer(up):
    return f'''<footer class="foot"><div class="wrap"><p>Lapbar is free software under the MIT licence.</p>
<a href="{up}docs/">Docs</a><a href="{up}docs/limits/">What it can’t stop</a><a href="{up}docs/privacy/">Privacy</a><a href="{repo}/releases">Releases</a><a href="{repo}">GitHub</a></div></footer>'''

def side(up, now):
    def part(title, ps):
        links = "".join(f'<li><a href="{up}{path(p)}"{" aria-current=page" if p == now else ""}>{name[p]}</a></li>' for p in ps)
        return f"<h2>{title}</h2><ul>{links}</ul>"
    return f'<nav class="side" aria-label="Docs">{part("Using Lapbar", using)}{part("Working on it", working)}</nav>'

def link(m, up):
    to, tail = m[1], m[2] or ""
    if to in pages: return f'href="{up}{path(to)}{tail}"'
    if not (root / f"docs/{to}.md").exists(): raise SystemExit(f"No page called {to}")
    return f'href="{repo}/blob/main/docs/{to}.md{tail}"'

def picture(m, up):
    w, h = Image.open(root / f"docs/images/{m[1]}.png").size
    return f'src="{up}images/{m[1]}.webp" loading="lazy" width="{w}" height="{h}" class="{m[1]}"'

def doc(p):
    up = "../" if p == "README" else "../../"
    md = markdown.Markdown(extensions=["tables", "fenced_code", "toc", "sane_lists"])
    body = md.convert(text[p])
    body = re.sub(r'href="([\w/-]+)\.md(#[\w-]+)?"', lambda m: link(m, up), body)
    body = re.sub(r'src="images/([\w-]+)\.png"', lambda m: picture(m, up), body)
    body = body.replace("<table>", '<div class="table"><table>').replace("</table>", "</table></div>")
    heads = md.toc_tokens[0]["children"] if md.toc_tokens else []
    toc = f'<nav class="toc" aria-label="On this page"><h2>On this page</h2><ul>{"".join(f"""<li><a href="#{t["id"]}">{t["name"]}</a></li>""" for t in heads)}</ul></nav>' if len(heads) > 1 else "<div></div>"
    i = pages.index(p); turn = ""
    if i: turn += f'<a href="{up}{path(pages[i - 1])}"><small>Before</small>{name[pages[i - 1]]}</a>'
    if i + 1 < len(pages): turn += f'<a class="next" href="{up}{path(pages[i + 1])}"><small>Next</small>{name[pages[i + 1]]}</a>'
    title = "Lapbar docs" if p == "README" else f"{name[p]} · Lapbar docs"
    about = html.escape(re.sub(r"[*`\[]|\]\([^)]*\)", "", next(l for l in text[p].splitlines()[1:] if l and l[0] not in "#|!-1")))
    return f'''<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{title}</title>
<meta name="description" content="{about}"><meta name="theme-color" content="#17191c"><link rel="canonical" href="{home}{path(p)}">
<meta property="og:title" content="{title}"><meta property="og:description" content="{about}"><meta property="og:image" content="{home}media/card.png">
<link rel="icon" href="{up}media/favicon.png"><link rel="apple-touch-icon" href="{up}media/touch.png"><link rel="stylesheet" href="{up}style.css"></head>
<body><a class="skip" href="#main">Skip to the page</a>{header(up, True)}
<div class="wrap docs-page">{side(up, p)}<main id="main"><details class="menu"><summary>All docs</summary>{side(up, p)}</details>
<article class="prose">{body}</article><div class="turn">{turn}</div><p class="fix"><a href="{repo}/edit/main/docs/{p}.md">Improve this page on GitHub</a></p></main>{toc}</div>{footer(up)}</body></html>'''

shutil.rmtree(out, ignore_errors=True)
shutil.copytree(root / "site", out, ignore=shutil.ignore_patterns("build.py", "requirements.txt", "card.html", ".*"))
(out / "images").mkdir()
for f in (root / "docs/images").glob("*.png"): Image.open(f).save(out / f"images/{f.stem}.webp", quality=90)
w, h = Image.open(root / "docs/images/timeline.png").size
page = (root / "site/index.html").read_text()
for k, v in {"header": header(""), "footer": footer(""), "download": download, "repo": repo, "version": version, "size": f'width="{w}" height="{h}"'}.items():
    page = page.replace("{{" + k + "}}", v)
(out / "index.html").write_text(page)
for p in pages:
    f = out / path(p) / "index.html"; f.parent.mkdir(parents=True, exist_ok=True); f.write_text(doc(p))
(out / "404.html").write_text(f'''<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Not here · Lapbar</title><link rel="icon" href="/lapbar/media/favicon.png"><link rel="stylesheet" href="/lapbar/style.css"><body>{header("/lapbar/")}<main class="wrap lost"><h1>There’s nothing here</h1><p>The page may have moved. Try the <a href="/lapbar/docs/">docs</a> or the <a href="/lapbar/">front page</a>.</p></main></body></html>''')
(out / "sitemap.xml").write_text('<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">' + "".join(f"<url><loc>{home}{u}</loc></url>" for u in [""] + [path(p) for p in pages]) + "</urlset>")
print(f"Made {out} with {len(pages) + 1} pages")
