"""The templates `vz prep` patches for the book name's home link (THEME-1) are the pinned Zensical's own."""

from pathlib import Path

import zensical_ui

COPIES = Path(__file__).resolve().parents[2] / "vz_cli" / "templates"
PINNED = Path(zensical_ui.__file__).resolve().parent / "templates" / "partials"


def test_the_copies_the_patch_starts_from_are_the_pinned_templates():
    for name in ("header.html", "nav.html"):
        assert (COPIES / name).read_text() == (PINNED / name).read_text(), (
            f"zensical_ui changed partials/{name}: copy it to vz_cli/templates and "
            "follow it in vz_cli/src/home_link.rs"
        )
