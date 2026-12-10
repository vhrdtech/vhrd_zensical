"""Link previews (SOCIAL-1): a built test book carries the Open Graph and Twitter card tags."""

import subprocess
import sys
from html.parser import HTMLParser
from pathlib import Path

import pytest

BIN = Path(sys.executable).parent
SITE = "https://books.example/demo/"


class Head(HTMLParser):
    """The `<meta>` tags of a page, `property` or `name` to `content`; the title"""

    def __init__(self):
        super().__init__()
        self.meta = {}
        self.title = ""
        self._in_title = False

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "meta" and "content" in a:
            self.meta[a.get("property") or a.get("name")] = a["content"]
        self._in_title = tag == "title"

    def handle_data(self, data):
        if self._in_title:
            self.title += data

    def handle_endtag(self, tag):
        self._in_title = False


def png(width, height):
    return b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR" + width.to_bytes(4, "big") + height.to_bytes(4, "big")


def jpeg(width, height):
    frame = b"\xff\xc0\0\x0b\x08" + height.to_bytes(2, "big") + width.to_bytes(2, "big")
    return b"\xff\xd8\xff\xfe\0\x04hi" + frame


def write_book(root, *, site_url=True, size=(1200, 627)):
    docs = root / "docs"
    (docs / "assets/images").mkdir(parents=True)
    (docs / "assets/images/social.jpg").write_bytes(jpeg(*size))
    (docs / "assets/images/social.png").write_bytes(png(*size))
    (docs / "index.md").write_text("---\nlevel: basic\n---\n\n# Demo\n\nHome.\n")
    (docs / "page.md").write_text("---\nlevel: basic\ndescription: What the page says\n---\n\n# A page\n\nText.\n")
    (docs / "plain.md").write_text("---\nlevel: basic\n---\n\n# Plain\n\nNo description.\n")
    url = f'site_url = "{SITE}"\n' if site_url else ""
    (root / "zensical.toml").write_text(
        f'''[project]
site_name = "Demo book"
site_description = "The demo book."
{url}nav = [{{ "Basic" = ["index.md", "page.md", "plain.md"] }}]

[project.theme]
custom_dir = "overrides"

[project.extra]
vz_social = {{ image = "assets/images/social.jpg", twitter_image = "assets/images/social.png", alt = "The demo \\"book\\"" }}
'''
    )
    (root / "book_checks.toml").write_text(
        'outside = []\n[[part]]\ntitle = "Basic"\nlevel = "basic"\n'
    )
    (root / "src").mkdir()
    (root / "src/lib.rs").write_text("")
    (root / "Cargo.toml").write_text(
        '[package]\nname = "demo"\nversion = "0.1.0"\nedition = "2024"\n[workspace]\n'
    )


def vz(root, *args):
    return subprocess.run([BIN / "vz", *args, "--root", root], capture_output=True, text=True)


def head(path):
    parser = Head()
    parser.feed(path.read_text())
    return parser


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    root = tmp_path_factory.mktemp("book")
    write_book(root)
    prep = vz(root, "prep")
    assert prep.returncode == 0, prep.stderr
    build = subprocess.run(
        [BIN / "zensical", "build", "--clean"], cwd=root, capture_output=True, text=True
    )
    assert build.returncode == 0, build.stdout + build.stderr
    return root / "site"


def test_a_page_with_a_description_carries_every_tag(built):
    h = head(built / "page/index.html")
    m = h.meta
    assert m["og:title"] == "A page - Demo book"
    assert m["og:description"] == "What the page says"
    assert m["og:url"] == f"{SITE}page/"
    assert m["og:type"] == "website"
    assert m["og:site_name"] == "Demo book"
    assert m["og:locale"] == "en_US"
    assert m["og:image"] == m["og:image:secure_url"]
    assert m["og:image"].startswith(f"{SITE}assets/images/social.jpg?v=")
    assert m["og:image:type"] == "image/jpeg"
    assert (m["og:image:width"], m["og:image:height"]) == ("1200", "627")
    assert m["og:image:alt"] == 'The demo "book"'
    assert m["twitter:card"] == "summary_large_image"
    assert m["twitter:image"].startswith(f"{SITE}assets/images/social.png?v=")


def test_a_page_without_a_description_falls_back_to_the_site_description(built):
    assert head(built / "plain/index.html").meta["og:description"] == "The demo book."


def test_one_tag_each(built):
    html = (built / "page/index.html").read_text()
    assert html.count('property="og:image"') == 1
    assert html.count('name="twitter:image"') == 1


def test_check_fails_without_site_url_or_with_a_wrong_size(tmp_path):
    write_book(tmp_path, site_url=False)
    out = vz(tmp_path, "check")
    assert out.returncode != 0
    assert "needs site_url" in out.stdout
    wrong = tmp_path / "wrong"
    wrong.mkdir()
    write_book(wrong, size=(1200, 630))
    out = vz(wrong, "check")
    assert out.returncode != 0
    assert "1200 × 630 px, not 1200 × 627" in out.stdout
