# The stranger cadence

The release's whole claim is that a stranger, given this repository and nothing else, can build
the crate and run its proofs from the README alone. An agent with no prior knowledge of the project runs that check on a
cadence, and the weekly `stranger cadence` job fails when the
last run is past 28 days.

What a run is:

1. Start from nothing: a fresh agent with no memory, instructions or other context about the project,
   on a clean stock Ubuntu host, cloning the repository from GitHub. It reads only what a stranger
   finds: this repository, the pages it links to, its public issues, crates.io and docs.rs.
2. Follow the README and nothing else: build, test, and run the proofs.
   The README must name the build and test commands (with any feature a test target needs), the
   bare-metal build with `rustup target add`, the Kani install before the first `cargo kani`, how
   long the proofs take and how to run one harness, what a passing run prints that looks alarming,
   how to run and revert one falsification patch, and how to check the minimum Rust version.
   Each one it lacks is a finding.
3. Note every place the README lied, omitted, or assumed. Those are findings against the README,
   not against the stranger.
4. Commit the agent's report unchanged as `docs/stranger-test-runs/YYYY-MM-DD.md`, record its date
   on the line below, and add a paragraph after that line that begins `Result of that run:`, states
   the outcome in a sentence and links the report. Each finding becomes an issue only when it
   gives a wrong result, is a security matter or blocks other work, and otherwise goes on the
   repository's cleanup issue, the one open issue titled `Cleanup: small findings` (open it if
   there is none). Report a vulnerability privately, as `SECURITY.md` says, never in a public
   issue; when the report describes one, record the date now, and commit and link the report only
   after the release that fixes it. Link each public issue from that paragraph. The report sits in
   its own folder because the prose gates read `docs/*.md` only, and the standalone vocabulary and
   spelling checks skip `docs/stranger-test-runs/`; a report kept unchanged is not written to pass
   them.

Last run: 2026-12-23

Result of that run: the stranger built the crate, passed its tests, ran all 17 Kani proofs and
turned all 17 falsification patches red, after installing a Rust toolchain and a C toolchain that
the README does not name. It reported 18 findings: statements the README or its linked
documents get wrong or overstate, and gaps in the instructions on a clean Ubuntu host. The report is
[docs/stranger-test-runs/2026-12-23.md](stranger-test-runs/2026-12-23.md). Findings with their own
issues are [#12](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/12)
(finding 1, the fixture recipe's `bs=1m`),
[#13](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/13) (finding 2, the
`parse` totality claim),
[#14](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/14) (finding 3, the
512-byte block statement in `docs/design.md` and `src/span.rs`),
[#15](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/15) (finding 4, the
release test comment and ignored sweep),
[#16](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/16) (finding 5, no
Rust install step),
[#17](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/17) (finding 6, no C
toolchain prerequisite),
[#18](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/18) (finding 7, no
dependency line or unpublished note),
[#19](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/19) (finding 8, the
failing `cargo add`),
[#20](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/20) (finding 11, the
revert command),
[#21](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/21) (finding 13, the
example use on a disk),
[#22](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/22) (finding 14, the
hidden doc-test line) and
[#23](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/23) (finding 17, the
unbounded fuzz run and nightly install). Pull request #10 fixes the README or `fuzz/README.md` part of
findings 1, 2 and 4 to 17; findings 9, 10 and 16 have no other record. The parts
of small findings not fixed here sit on
[Cleanup: small findings](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/24):
finding 12's `docs/design.md` link
([comment](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/24#issuecomment-8003307844)),
finding 15's source references
([comment](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/24#issuecomment-8003308474))
and finding 18's Miri command
([comment](https://github.com/partsfoundry/globally_unique_id_partition_table/issues/24#issuecomment-8003309208)).
