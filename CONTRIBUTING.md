# Contributing to Ocelot

Thank you for your interest in contributing. This document explains how
to submit changes and what we expect of contributors.

## Pull request required

All changes must be submitted through a **pull request** (merge request).
Direct pushes to `main` are not accepted, except from maintainers for
trivial fixes. Each pull request:

- Targets `main` from a feature branch named `feature/<short-description>`.
- Describes what changed and why.
- Receives review and approval from at least one team member before
  merging. Do not merge your own pull request unless you are the
  designated maintainer for that change.

## License and commercial use

By contributing, you agree that your contributions are licensed under the
project's [LICENSE](LICENSE) (PolyForm Noncommercial License 1.0.0), which
permits free personal, non-commercial use.

- You may **not sell** the software or any fork of it, nor offer it as a
  paid or commercial service.
- Forks must remain free of charge and under this license or an equally
  restrictive one.
- If you need a commercial license, contact the project maintainers.

## Code of conduct

Be respectful and constructive. We expect contributors to:

- Assume good intent and focus on the code, not the person.
- Accept feedback gracefully and give feedback specific and actionable.
- Keep discussions technical and on-topic.
- Not harass, demean, or discriminate against anyone.

Unacceptable behavior will result in a pull request being closed or,
repeatedly, removal from the project.

## Running the pre-commit checks

Before submitting a pull request, install and run the pre-commit hooks so
CI does not reject your change:

```sh
# one-time setup
python3 -m pip install pre-commit
pre-commit install

# run all checks (format, lint, tests, security scans) on every file
pre-commit run --all-files
```

Fix any failures and re-run `pre-commit run --all-files` until it passes
cleanly. Hooks also run automatically on `git commit`; a commit will not
complete until every hook succeeds. Never bypass hooks with
`--no-verify` in a pull request.

If the repository does not yet contain a `.pre-commit-config.yaml`,
ask a maintainer before assuming checks are optional.

## Checklist for every pull request

1. Branch from `main` with a descriptive branch name.
2. Make focused commits with clear messages.
3. Run `pre-commit run --all-files` and fix all findings.
4. Open a pull request; describe the change and any follow-ups.
5. Address review comments with new commits (avoid force-pushing during
   review unless requested).
6. Merge only after team approval.
