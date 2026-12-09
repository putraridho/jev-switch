# Design references

Frozen pictures of the screens that drifted before (the 3D usage backdrop): what the screen
must still look like. `reference.spec.ts` compares the built UI with them, more loosely than
the baselines (under 1% of pixels may differ, by a small amount each), and **nothing regenerates them**:
`--update-snapshots` and the screens-baselines workflow only touch `*.spec.ts-snapshots/`.

A baseline taken from a broken screen makes the broken screen pass. These do not move with
the app, so a drift fails here even after the baselines were refreshed.

- They are taken in CI's pinned Playwright image (`FLASHBOARD_SNAPSHOTS=ci`) and the spec
  runs only there.
- The first set is CI's baselines from the commit that matched the 3D to its design
  ("Flashboard: make the 3D match its design").
- To change one, a person compares the new screen with its Lunagraph frame (project
  jev-switch, page "Flashboard · Dashboard", the "Usage" frames), then copies the new CI
  picture here by hand in its own commit that says why.

| File                        | Screen                          | Lunagraph frame        |
| --------------------------- | ------------------------------- | ---------------------- |
| `overview-wide.png`         | Usage overview, 1024×768, light | Usage · wide · light   |
| `overview-compact-dark.png` | Usage overview, 480 wide, dark  | Usage · compact · dark |
| `provider-wide-dark.png`    | Claude detail, 1024×768, dark   | Provider detail · wide |
