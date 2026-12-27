# Changelog

Dates are UTC. One line per release, what changed and why, so a reader of the diff has the
sentence beside it.

## 0.1.0-pre.2

- `master_boot_record` moves from a commit pin to its release tag `v0.1.0-pre.1`. A caller that
  pins it by `rev` must name the same `tag`, because Cargo reads the two as different sources and
  builds two copies of the crate.

## 0.1.0-pre.1

- First version.

## BUGS

- The template's lag check guards the CI pin, not this file; a change that matters to a user of
  the crate belongs in a release line here.
