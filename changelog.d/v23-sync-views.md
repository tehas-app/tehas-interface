- The program draws the page of a view that an annex's plugin opens as a page,
  `/v/<annex>/<view>`, as industry 2.2 does (tehas-app/tehas-interface#139). It
  asks for a sign-in, nobody may frame it, and it frames that plugin's files
  alone. The bar no longer frames such a view: it links to its page, once for
  each factory the annex is on for. For that the internal API's list of annexes
  (endpoint 30) says which factories those are, in a field that must be there.
  An answer without it does not read, and then no view is shown.
- No file of an annex's view over 16 MiB is read or served, and a view list
  that leaves out many views, or others each time, is reported in a few lines
  at most every ten minutes, both as in industry 2.2.
- A site of tehas-interface-server can be told whose factory it is
  (`Site::of_factory`), so that it serves the table of a factory's own ticket
  site, whose paths name no factory. `build` of tehas-interface-routes refuses
  a route that follows its repository on anything but `GET`, and its error is
  now `BadCore`. The views crate's `PluginView` has a new field, `page`.
