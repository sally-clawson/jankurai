# Developer Environment Notes

This document captures sandbox and host environment expectations that are not
obvious from `docs/install.md` or `docs/ci-local.md` alone. It is the canonical
place to record gaps between what an agent's sandbox can do and what a maintainer
host or CI runner can do.

## TeX toolchain for `just paper`

The paper lane (`just paper`) shells out to `latexmk`:

```bash
latexmk -pdf -interaction=nonstopmode -halt-on-error -outdir=paper paper/jankurai.tex
```

It requires a working TeX distribution on `PATH`:

- `latexmk`
- `texlive-base`
- `texlive-latex-extra`

On Linux maintainer hosts install via:

```bash
sudo apt-get update
sudo apt-get install --no-install-recommends texlive-base texlive-latex-extra latexmk
```

On macOS the recommended install is `brew install --cask mactex`
(see `docs/ci-local.md`).

### Builder-agent sandbox gap

The builder-agent sandbox used for bead-driven epic dispatch does **not** have
`latexmk` or any TeX distribution available, and `sudo` / `apt-get` are
unavailable inside the sandbox. This means an agent assigned to a bead cannot
run `just paper` end-to-end to verify the paper acceptance criterion. The TeX
source itself is correct; this is purely an environment-provisioning gap. See
bead `jk-iv0` for history.

### Resolution paths

Any one of the following satisfies a Phase A gate that lists `just paper` as an
acceptance criterion. They are listed in order of decreasing preference:

1. **CI rebuilds the PDF.** The `paper-build` job in
   `.github/workflows/jankurai.yml` installs `texlive-base`,
   `texlive-latex-extra`, and `latexmk` on the Ubuntu runner, runs `just paper`,
   and uploads `paper/jankurai.pdf` as the `paper-pdf` workflow artifact. The
   maintainer can link to that artifact as Phase A evidence #6 without
   running anything locally.
2. **Maintainer builds locally.** Maintainer runs `just paper` on a host with
   TeX installed and attaches `paper/jankurai.pdf` (or a copy) to the PR
   description as Phase A evidence #6.
3. **Provision TeX into the builder sandbox.** A one-time sandbox-image rebuild
   that bakes in `texlive-base texlive-latex-extra latexmk` would close the
   gap for agents directly. This is the durable fix but requires
   infrastructure changes outside the repository.

The first two paths are sufficient to close gate verification today; path 3
removes the gap for future epics.

### Failure mode in the sandbox

If `just paper` is invoked in an environment without `latexmk` on `PATH`, the
recipe now prints an explicit pointer back to this document before exiting
non-zero, so an agent failing the lane gets an immediately actionable message
rather than a raw "command not found" error.
