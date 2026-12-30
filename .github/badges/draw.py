import json, os, sys, time, urllib.request
from pathlib import Path

SHAPES = json.loads(Path(__file__).with_name("shapes.json").read_text(encoding="utf-8"))
REPO, HEIGHT, TEXT, SIDE = os.environ.get("GITHUB_REPOSITORY", "Flybrow/rust-desktop-icons"), 28, 18.5, 3


def api(path):
    head = {"Accept": "application/vnd.github+json", "User-Agent": "readme-badges"}
    if token := os.environ.get("GH_TOKEN"):
        head["Authorization"] = f"Bearer {token}"
    for pause in (5, 30, 0):
        try:
            with urllib.request.urlopen(urllib.request.Request(f"https://api.github.com/repos/{REPO}/{path}".rstrip("/"), headers=head), timeout=30) as answer:
                return json.load(answer)
        except OSError:
            if not pause:
                raise
            time.sleep(pause)


def installers(release):
    return [a for a in release["assets"] if a["name"].endswith(".msi")]


def facts():
    latest, count, page = api("releases/latest"), 0, 1
    while found := api(f"releases?per_page=100&page={page}"):
        count, page = count + sum(a["download_count"] for r in found for a in installers(r)), page + 1
    version, size = latest["tag_name"].removeprefix("v"), f"{installers(latest)[0]['size'] / 2**20:.1f}"
    stars = api("")["stargazers_count"]
    return {
        "en": {"version": version, "downloads": f"{count:,}", "stars": f"{stars:,}", "size": size},
        "fr": {"version": version, "downloads": f"{count:,}".replace(",", " "), "stars": f"{stars:,}".replace(",", " "), "size": size.replace(".", ",")},
    }


def draw(name, facts):
    lang, icon = name.split("/")
    x, body = 31.0, ""
    for i, (kind, *word) in enumerate(SHAPES["badges"][name]):
        x += SHAPES["gap"] if i else 0
        for width, path in [word] if len(word) == 2 else [SHAPES["glyphs"][c] for c in facts[lang][word[0]]]:
            body += f'<path class="{kind}" transform="translate({x:.2f} {TEXT})scale(.05)" d="{path}"/>' if path else ""
            x += width
    w = x + 13
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w + 2 * SIDE:.2f}" height="{HEIGHT}" viewBox="{-SIDE} 0 {w + 2 * SIDE:.2f} {HEIGHT}">{SHAPES["css"]}'
        f'<rect class="b" x=".5" y=".5" width="{w - 1:.2f}" height="{HEIGHT - 1}" rx="13.5" stroke-opacity=".32"/>'
        f'<g class="i" transform="translate(10.5 6)scale(.6667)" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">{SHAPES["icons"][icon]}</g>{body}</svg>\n'
    )


if __name__ == "__main__":
    out, known = Path(sys.argv[1]), facts()
    for name in SHAPES["badges"]:
        path = out / f"{name}.svg"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(draw(name, known), encoding="utf-8", newline="\n")
    print(known)
