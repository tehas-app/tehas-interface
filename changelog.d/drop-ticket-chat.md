- The chat with the assistant is gone from the ticket page, with its attached
  files, as 2.3 drops it (tehas-app/tehas-industry#3129). The pane it was in is
  named Activity and keeps the presses, the ticket's history, the question's
  answers and the quick actions. The logbook has a box in its place: "Add to
  logbook" posts what is written there as a comment on the ticket, as the
  person. It sends `{"kind":"log","text":"..."}` to the ticket's `act` route,
  with no `row`, which an older industry refuses. Kept rows of the old chat
  are not drawn. This changes what the crates offer:
  `tehas_interface_pages::ticket_parts` has no `ACCEPT`, `FILE_MAX`,
  `FILES_MAX`, `FILES_TOTAL`, `size` or `SHAPED_NO_LOG`, and has a `LOG_MAX`.
