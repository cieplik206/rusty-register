"""The Blade-era admin views the converter reads.

They were removed from the package once every screen was ported, and the repository's published
history doesn't carry them. The converter reads them from a git ref that still has
`resources/views/admin` (the port's base), named by ADMIN_PORT_SOURCE_REF and extracted once into
`storage/admin-port/<ref>`.
"""
import os
import subprocess
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))

SOURCE_REF = os.environ.get("ADMIN_PORT_SOURCE_REF", "")
if not SOURCE_REF:
    sys.exit("ADMIN_PORT_SOURCE_REF must name a git ref that has the MiniJinja admin views (resources/views/admin)")


def views_root() -> str:
    """The `resources/views` directory holding the admin views at SOURCE_REF."""
    cache = os.path.join(ROOT, "storage", "admin-port", SOURCE_REF[:12])
    views = os.path.join(cache, "resources", "views")
    if not os.path.isdir(os.path.join(views, "admin", "catalog")):
        os.makedirs(cache, exist_ok=True)
        archive = subprocess.run(
            ["git", "-C", ROOT, "archive", SOURCE_REF, "resources/views/admin"],
            check=True,
            capture_output=True,
        ).stdout
        subprocess.run(["tar", "-x", "-C", cache], input=archive, check=True)
    return views


VIEWS = views_root()
