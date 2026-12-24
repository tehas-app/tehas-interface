- The menu has the views the annexes name in their own lists
  (tehas-app/tehas-interface#116).
  - They stand among the program's own items by their number, and none before
    Industry: one with a lower number comes right after it, a plugin's view too.
    Each entry of an annex, such a view as well, has the annex's name under its
    title.
  - An entry called Industry, Chat, Sign in, Sign out or Releases, or as a
    factory, is left out, whatever its case, its spaces and its characters that
    are not seen. An annex may use its own name. A letter that only looks the same
    passes, and the name under it says whose it is.
  - A list puts at most eight entries in the menu, the first by their numbers. A
    title longer than 24 characters is cut and ends in "…", and a run of white
    space in it is one space.
  - An annex's own title for a factory's Releases is drawn only where the annex is
    on for that factory.
  - One entry at the most is marked as the page one is on, the program's own first.
  - A plugin's view in the bar has a place of 160 by 40 pixels, also while it loads
    and where it does not, so the bar keeps its height.
  - tehas-interface-pages: `MenuEntry` has a new field, `annex`.
