- **The shell frames an annex's view and relays its calls**, as industry's
  workshop does from v2.1.1 (Obeya's room, tehas-app/tehas-industry#2586
  and tehas-app/tehas-industry#2587). `PluginFrame` gains `annex` and
  `view`; the bar tells each framed `<tehas-plugin-view>` its annex
  (`data-annex`), its view, the theme (`VIEW_THEME`) and the locale
  (`VIEW_LOCALE`), and loads `shell-relay.wire.js`
  (`assets::SHELL_RELAY_WIRE_JS`), which sends a view's calls to the
  landing site's `/relay/<annex>/` route as the person. `pages::view_page`
  draws a view an annex opens as a page, one frame the size of the page,
  with the theme's new `plugin-page` rules. The program's bar fills the
  two new fields from the view it frames. The relay, `view.html` and the
  relay's Node test are new files that the recorded industry commit does
  not hold yet.
