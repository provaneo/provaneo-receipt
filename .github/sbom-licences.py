#!/usr/bin/env python3
"""Put each package's declared licence into the parts list.

A parts list walked from a directory has nothing to read a licence from, so every entry
comes out NOASSERTION: the document then answers "what is in here" and says nothing
about "what may you do with it", which is half of why anybody opens one. v0.1.12 shipped
exactly that, 66 packages and not one licence among them.

The locked metadata does carry it, so the two are joined here by name and version. A
package the metadata does not mention is left as it was rather than guessed at, and the
count of those is printed, because a parts list that quietly invents a licence is worse
than one that admits it does not know.

Usage: sbom-licences.py <spdx-document> [<cargo-metadata-json>]
"""
import json
import subprocess
import sys

NOT_STATED = ("NOASSERTION", "NONE", "", None)


def main() -> int:
    document_path = sys.argv[1]
    if len(sys.argv) > 2:
        metadata = json.load(open(sys.argv[2], encoding="utf-8"))
    else:
        metadata = json.loads(
            subprocess.run(
                ["cargo", "metadata", "--format-version", "1", "--locked"],
                capture_output=True,
                text=True,
                check=True,
            ).stdout
        )

    declared = {
        (package["name"], package["version"]): package.get("license")
        for package in metadata["packages"]
    }

    # The document also describes the thing it is a parts list OF, which no dependency
    # entry covers. That is this product, and its licence is the one the binary ships
    # under, taken from the crate that becomes the binary rather than written in here.
    ours = next(
        (p.get("license") for p in metadata["packages"] if p["name"] == "receipt-cli"),
        None,
    )

    document = json.load(open(document_path, encoding="utf-8"))
    filled = unknown = already = 0
    still_unknown = []

    for package in document.get("packages", []):
        licence = declared.get((package.get("name"), package.get("versionInfo")))
        if licence is None and package.get("name") == "provaneo":
            licence = ours
        if package.get("licenseDeclared") not in NOT_STATED:
            already += 1
            continue
        if licence:
            package["licenseDeclared"] = licence
            # licenseConcluded is what a reader is entitled to rely on. We conclude what
            # the package declares, which is the only thing we actually know.
            package["licenseConcluded"] = licence
            filled += 1
        else:
            unknown += 1
            still_unknown.append(f'{package.get("name")} {package.get("versionInfo")}')

    with open(document_path, "w", encoding="utf-8") as out:
        json.dump(document, out, indent=2, sort_keys=True)
        out.write("\n")

    total = filled + unknown + already
    print(f"{total} packages: {filled} given a licence, {already} already had one, "
          f"{unknown} still unknown.")
    for name in sorted(still_unknown):
        print(f"  no licence in the locked metadata: {name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
