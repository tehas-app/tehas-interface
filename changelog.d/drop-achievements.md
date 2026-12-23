- The achievements panel is gone from the landing page and from a factory's
  page, as 2.3 drops it (tehas-app/tehas-industry#3128). A factory's
  `usage.json` answers its `panel` alone, and the page's poll reads past an
  `achievements` key that an older industry still sends. This changes what the
  crates offer: tehas-interface-model has no `achievements` module,
  tehas-interface-pages has no `achievements_panel`, `pages::Landing` has no
  `achievements` field and `pages::factory` no such argument, and
  tehas-interface-inside does not ask endpoint 7, whose number stays unused.
  The token fields of the usage model stay as they are.
