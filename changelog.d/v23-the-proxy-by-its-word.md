- The program knows the people's proxy by its address and by its word, which `hello`
  gives as `proxy` in place of `proxies`. The proxy names a visitor's address in
  `x-industry-caller` with the word beside it, in `x-industry-caller-word`, and a
  visitor's share of the limits is counted by that. `X-Forwarded-For` is not read, and
  is not passed on to industry. Both headers are taken off every request.
- Whoever connects without the word counts by the address of the connection. Without a
  proxy in `hello` all visitors count together. The log says so at the start, also
  when what `hello` has there is no address with a word. It also says when requests
  come past the proxy from another address, and when a request from the program's own
  machine has the header for the word though `hello` names another address for the proxy.
- A site answers under every name the proxy serves it by, also under another suffix
  than its own, and a sign-in that is begun under one, or a page that needs one, goes
  on at once on the site's own name. Past the proxy a site answers by its own name
  alone. Of the other names whose first label is a site's, the log says 16 in an hour.
- The body of a press has ten seconds to arrive whole, and that of a press on a ticket
  30. The body of a framed view's call may rest for 30 seconds and take ten minutes in
  all, as before.
