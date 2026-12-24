- The people's address is for people. The calls of annexes, under `/annex/`, and of
  senders, `/api/<factory>/messages` and what is under it, are answered 404 there.
  On the landing, chat and host sites the answer says that the proxy in front has
  to send them to industry itself. The body is not read and industry is not asked.
- What is under `/host/` is passed on for a factory's own site alone, only a `GET`,
  and with no body.
- tehas-interface-inside: `is_signed_out`, `PublicRequest::body` and
  `PublicRequest::bytes_body` are gone.
