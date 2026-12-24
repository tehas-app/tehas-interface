- The files copied from industry are compared with industry v2.2.1, the last
  release they are copied from (tehas-app/tehas-interface#139). What it changed
  in them came with the earlier 2.3 alphas; `sync.toml` now names it, and no page
  changes. The table of the pages' routes is held against that release too.
- The vendored files of tehas are recorded as those of its v2.2.1. They are the
  same bytes.
- A view site answers the senders' messages and what is under `/host/` with its
  own 404, as it answers every other address that is no file of a view
  (tehas-app/tehas-interface#133), and nothing of the request is passed on to
  industry.
